//! Contains all of the parsing logic for the `bl` project.

use std::cell::Cell;

use bl_arena::Arena;
use bl_ast::{AstNode, AstNodeRef, AstVisitor, Dialect, Document, SourceId, Span, TempSourceMap};
use bl_ast_utils::{AstTreePrinter, Template, TreeWriter, TreeWriterConfig};
use bl_lexer::{Lexer, LexerMetadata, token::Token};
use bl_lints::{RulePolicy, settings::RuleLevels, suppression::Suppressions};
use bl_reporting::{
    DiagnosticsMut, Report, Reports,
    inline::{InlineSnippet, note_on_span},
};
use bl_workspace::{Member, config::DialectConfig};
use diagnostics::{ParserDiagnostics, note_dialect};
use parser::Parser;

mod diagnostics;
mod parser;

/// The options for the parsing operation.
#[derive(Debug, Clone, Copy)]
pub struct ParseOptions<'a> {
    /// Whether to recover from a parsing error, or terminate immediately
    /// upon encountering an error.
    pub recovery: bool,

    /// The dialect to parse the module in.
    pub dialect: Dialect,

    /// The settings that the project gives the templates of the dialect, such
    /// as the tags and filters that they have besides the dialect's own, with
    /// their names sorted, see [DialectConfig::sorted].
    pub dialect_config: &'a DialectConfig,

    /// The level of each rule, which decides whether, and as what, the
    /// parser's warnings and what the rules find are reported.
    pub rules: &'a RuleLevels,

    /// Whether to check the template with the rules that are checked on its
    /// tree, once it is parsed without errors, as `bracketlint check` does.
    pub lint: bool,
}

/// The settings of a dialect's templates when the project gives them none.
static NO_DIALECT_CONFIG: DialectConfig = DialectConfig { tags: Vec::new(), filters: Vec::new() };

impl ParseOptions<'_> {
    /// Create a new set of parse options with the given recovery setting.
    pub fn new(recovery: bool, dialect: Dialect) -> Self {
        Self {
            recovery,
            dialect,
            dialect_config: &NO_DIALECT_CONFIG,
            rules: &RuleLevels::DEFAULT,
            lint: false,
        }
    }
}

impl Default for ParseOptions<'_> {
    fn default() -> Self {
        Self::new(true, Dialect::default())
    }
}

/// A query structure that represents the input to the parsing operation.
pub struct ParseQuery<'a> {
    /// The source ID of the module that was parsed.
    id: SourceId,

    /// The contents of the module to parse.
    member: &'a Member,

    /// The options for the parsing operation.
    options: ParseOptions<'a>,
}

impl<'a> ParseQuery<'a> {
    /// Create a new parse query with the given source ID and source, parsed in
    /// the member's dialect.
    pub fn new(id: SourceId, member: &'a Member) -> Self {
        Self { id, member, options: ParseOptions::new(true, member.dialect) }
    }

    /// Create a new parse query with the given source ID, source, and options.
    /// This is useful for when you want to customise the parsing operation.
    /// For example, you may want to disable error recovery.
    pub fn with_options(id: SourceId, member: &'a Member, options: ParseOptions<'a>) -> Self {
        Self { id, member, options }
    }

    /// The ID of the source to parse.
    pub fn id(&self) -> SourceId {
        self.id
    }

    /// The member to parse.
    pub fn member(&self) -> &'a Member {
        self.member
    }

    /// The query, parsed with the settings that the project gives the
    /// member's dialect, see [ParseOptions::dialect_config].
    pub fn with_dialect_config(mut self, config: &'a DialectConfig) -> Self {
        debug_assert!(
            config.tags.is_sorted() && config.filters.is_sorted(),
            "the names are found by a binary search"
        );
        self.options.dialect_config = config;
        self
    }

    /// The query, which reports the parser's warnings, and what the rules
    /// find, at the `rules`' levels, see [ParseOptions::rules].
    pub fn with_rules(mut self, rules: &'a RuleLevels) -> Self {
        self.options.rules = rules;
        self
    }

    /// The query, which also checks the template with the rules that are
    /// checked on its tree, see [ParseOptions::lint].
    pub fn linted(mut self) -> Self {
        self.options.lint = true;
        self
    }
}

/// A structure that represents the result of the parsing operation.
pub struct ParseQueryResult<'a> {
    /// The resultant parsed module, in the arena that it was parsed into.
    ///
    /// If the node is `None`, then an unrecoverable error occurred during the
    /// parsing or lexing of a module.
    pub node: Option<AstNode<'a, Document<'a>>>,

    /// The parser may still produce diagnostics for this module, and so we
    /// want to propagate this
    pub diagnostics: Vec<Report>,

    /// Whether the template has syntax errors, which the lexer or the parser
    /// reported. A rule that the project makes an error doesn't count, as the
    /// template can still be formatted.
    pub has_errors: bool,
}

thread_local! {
    /// The buffer that the last parse on this thread lexed its tokens into,
    /// which the next one lexes into again, so that the memory for the tokens
    /// is allocated once per thread rather than once per source, like the
    /// arena that `bracketlint check` parses each source into.
    static TOKENS: Cell<Vec<Token>> = const { Cell::new(Vec::new()) };
}

/// An entry point for the general framework to parse a module, into a tree in
/// `arena`.
pub fn parse_source<'a>(query: ParseQuery, arena: &'a Arena) -> ParseQueryResult<'a> {
    // let mut timings = StageMetrics::default();
    let ParseQuery { id, member, options } = query;

    let spanned = member.spanned();

    // Lex the contents of the module or interactive block
    let LexerMetadata { tokens, mut diagnostics } =
        Lexer::with_buffer(spanned, id, member.dialect, TOKENS.take()).tokenise();
    let has_lexer_errors = diagnostics.has_errors();
    let mut reports = diagnostics.into_reports(Reports::from, Reports::from);

    // @@Todo: Make this a query instead so that we can call it as a debugging
    // tool.
    //
    // Print the tokens that we produce.
    //
    // emit_tokens(id, member, &tokens);

    // Check if the lexer has errors...
    if has_lexer_errors {
        TOKENS.set(tokens);
        note_dialect(&mut reports, member);
        return ParseQueryResult { node: None, diagnostics: reports, has_errors: true };
    }

    // Create a new import resolver in the event of more modules that
    // are encountered whilst parsing this module.
    let mut diagnostics = ParserDiagnostics::new();
    let mut parser = Parser::new(id, arena, spanned, &tokens, &mut diagnostics, options);

    // Perform the parsing operation now... and send the result through the
    // message queue, regardless of it being an error or not.
    let node = parser.parse_document();
    TOKENS.set(tokens);

    // A warning is a report of a rule, which the project can turn off, and a
    // comment in the template can suppress, so the suppression comments are
    // read before the warnings are reported.
    let dialect = member.dialect;
    let (suppressions, invalid) = Suppressions::of(node, spanned, dialect);
    let policy = RulePolicy::new(options.rules, suppressions);

    let source = spanned.source;
    let has_errors = diagnostics.has_errors();
    reports.extend(diagnostics.into_reports(
        |error| error.into_reports(id, source),
        |warning| {
            let (rule, at) = (warning.rule(), warning.span().range.start());
            policy.apply(rule, at, || warning.into_reports(source))
        },
    ));
    reports.extend(policy.report_invalid(id, invalid));

    // A tree with errors is only as much of the template as the parser could
    // read, which the rules would misjudge.
    if options.lint && !has_errors {
        let template = Template { document: node, source: spanned, id, dialect };
        reports.extend(bl_lints::check(template, &policy));
    }

    note_dialect(&mut reports, member);
    ParseQueryResult { node: Some(node), diagnostics: reports, has_errors }
}

/// The tree of `member` as `--dump-ast` logs it, which names the member's file
/// and dialect, and draws the tree under them.
pub fn format_source_tree(member: &Member, document: AstNodeRef<Document>) -> String {
    let spanned = member.spanned();
    let tree = AstTreePrinter::new(spanned).visit_document(document).unwrap();
    let config = TreeWriterConfig::unicode();
    format!(
        "parsed module '{}' as {}:\n{}",
        spanned.path.display(),
        member.dialect,
        TreeWriter::new_with_config(&tree, config)
    )
}

pub fn emit_tokens(id: SourceId, member: &Member, tokens: &[Token]) {
    let temp_map = TempSourceMap::from(member.with_id(id));
    for token in tokens {
        let snippet = InlineSnippet::new(&temp_map, Span::new(token.span, id));
        note_on_span(snippet, format!("token: {}", token.kind));
    }
}
