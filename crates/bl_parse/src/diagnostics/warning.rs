//! Any warning that the parser can emit and report.

use bl_ast::{Dialect, ForeignSyntax, Keyword, Span};
use bl_lints::Rule;
use bl_reporting::{
    Report, ReportBuilder, ReportCodeBlock, ReportElement, ReportKind, ReportNote, ReportNoteKind,
    Reports,
};

use super::error::ParseError;

#[derive(Debug, Clone)]
pub struct ParseWarning {
    kind: ParseWarningKind,
    span: Span,
}

#[derive(Debug, Clone)]
pub enum ParseWarningKind {
    /// A block label is a string literal instead of being an identifier.
    ///
    /// Whilst this is valid in some dialects, it is not valid in others.
    BlockLabelIsStringLiteral,

    /// A tag that is named as another dialect names one of its tags, e.g.
    /// Liquid's `elsif` in Jinja, which spells it `elif`. It is parsed as the
    /// dialect reads it: as a tag that bracketlint doesn't know, or as a raw
    /// block for `raw` in Django and Twig.
    ForeignTag(ForeignSyntax),

    /// A tag that the template doesn't have, which is likely a typo, unless
    /// the project registers it, see [Dialect::tags].
    UnknownTag(UnknownName),

    /// A filter that the template doesn't have, which is likely a typo, unless
    /// the project registers it, see [Dialect::filters].
    UnknownFilter(UnknownName),

    /// A `{# #}` in a dialect without such comments, where it is text, see
    /// [Syntax::HashComments](bl_ast::Syntax::HashComments).
    HashComment(ForeignSyntax),

    /// A read in a `for` loop of another dialect's loop variable, e.g. Jinja's
    /// `loop.index` in Liquid, which reads `forloop.index`, or of an attribute
    /// that only another dialect has, e.g. Django's `forloop.counter` in
    /// Liquid, see [Syntax::LoopRead](bl_ast::Syntax::LoopRead).
    ForeignLoopVariable(ForeignSyntax),

    /// The markup of a tag or a `{{ }}` that doesn't parse, which is kept as it
    /// is written, see
    /// [Dialect::markup_can_be_lax](bl_ast::Dialect::markup_can_be_lax). It
    /// holds the error that parsing the markup reported, whose title, span
    /// and help the warning has.
    LaxMarkup(ParseError),

    /// Text after the name of an `{% else %}` or end tag, which `dialect`
    /// ignores, e.g. the `if b` in Liquid's `{% else if b %}`, see
    /// [Dialect::else_and_end_tags_ignore_markup].
    IgnoredMarkup {
        dialect: Dialect,

        /// The name of the tag, e.g. `else`.
        tag: Keyword,

        /// The text, as it is written.
        markup: Box<str>,

        /// Whether the tag is the `{% else %}` of an `if` block, which could
        /// be an `elif` clause instead.
        in_if: bool,
    },

    /// A clause after the `{% else %}` of an `if`, `unless` or `case` block,
    /// which `dialect` takes, but likely doesn't render as it is meant to be,
    /// see [Dialect::clauses_can_follow_else].
    LateClause {
        dialect: Dialect,

        /// The name of the clause's tag, e.g. [Keyword::Elif].
        name: Keyword,

        /// Whether the block is a `case`, which can render the clause.
        in_case: bool,
    },
}

/// The name of a tag or a filter that a template doesn't have.
#[derive(Debug, Clone)]
pub struct UnknownName {
    /// The dialect that the template is parsed in.
    pub dialect: Dialect,

    /// The name, as it is written, e.g. `upcse`.
    pub name: Box<str>,

    /// The filter that the template has whose name is closest to it, if it is
    /// close enough to be what was meant, e.g. `upcase`. A tag has none.
    pub suggestion: Option<Box<str>>,

    /// The library that has the name, which the template doesn't load, see
    /// [Dialect::libraries].
    pub library: Option<&'static str>,
}

impl UnknownName {
    /// The report of the warning about the name at `span`, which its title
    /// shows between `quotes`, and which is a `kind` of name, e.g. `tag`, that
    /// a project declares as one of its `names`, e.g. `tags`. Its help says
    /// which library to load, or else the name that was likely meant, and then
    /// how the project declares the name. A template can have many of these
    /// warnings, so the report is built by joining its strings, which is
    /// quicker than formatting them, with room for its note, see
    /// [note_dialect](crate::diagnostics::note_dialect).
    fn report(&self, span: Span, quotes: [&str; 2], kind: &str, names: &str) -> Report {
        let UnknownName { dialect, name, suggestion, library } = self;
        let [open, close] = quotes;
        let help =
            |message| ReportElement::Note(ReportNote { label: ReportNoteKind::Help, message });

        let mut contents = Vec::with_capacity(4);
        contents.push(ReportElement::CodeBlock(ReportCodeBlock::new(span, "")));
        if let Some(library) = library {
            let title = dialect.title();
            let load = "` library, load it with `{% load ";
            contents.push(help(
                [open, name, close, " is in ", title, "'s `", library, load, library, " %}`"]
                    .concat(),
            ));
        } else if let Some(suggestion) = suggestion {
            let similar = ["a ", kind, " with a similar name exists: `", suggestion, "`"];
            contents.push(help(similar.concat()));
        }
        contents.push(help(
            [
                "if the project or its engine registers it, add `",
                name,
                "` to `",
                names,
                "` under `[",
                dialect.name(),
                "]` in `bracketlint.toml`",
            ]
            .concat(),
        ));

        let title = [open, name, close, " isn't a ", kind, " in ", dialect.title()].concat();
        Report { kind: ReportKind::Warning, title, error_code: None, contents }
    }
}

impl ParseWarning {
    pub fn new(kind: ParseWarningKind, span: Span) -> Self {
        Self { kind, span }
    }

    /// The rule that the warning is a report of, which decides whether, and
    /// as what, it is reported.
    pub fn rule(&self) -> Rule {
        match self.kind {
            ParseWarningKind::BlockLabelIsStringLiteral => Rule::StringBlockLabel,
            ParseWarningKind::ForeignTag(_) => Rule::ForeignTag,
            ParseWarningKind::UnknownTag(_) => Rule::UnknownTag,
            ParseWarningKind::UnknownFilter(_) => Rule::UnknownFilter,
            ParseWarningKind::HashComment(_) => Rule::ForeignComment,
            ParseWarningKind::ForeignLoopVariable(_) => Rule::ForeignLoopVariable,
            ParseWarningKind::LaxMarkup(_) => Rule::LaxMarkup,
            ParseWarningKind::IgnoredMarkup { .. } => Rule::IgnoredMarkup,
            ParseWarningKind::LateClause { .. } => Rule::ClauseAfterElse,
        }
    }

    /// Where the warning is.
    pub fn span(&self) -> Span {
        self.span
    }

    /// The reports of the warning, which is in a source whose contents are
    /// `source`.
    pub fn into_reports(self, source: &str) -> Reports {
        let ParseWarning { kind, span } = self;

        // A template can have many names that it doesn't have, so the reports
        // about them are built on their own, see [UnknownName::report].
        let kind = match kind {
            ParseWarningKind::UnknownTag(unknown) => {
                return vec![unknown.report(span, ["`{% ", " %}`"], "tag", "tags")];
            }
            ParseWarningKind::UnknownFilter(unknown) => {
                return vec![unknown.report(span, ["`", "`"], "filter", "filters")];
            }
            kind => kind,
        };

        let mut reporter = ReportBuilder::default();
        let report = reporter.warning();

        match kind {
            ParseWarningKind::BlockLabelIsStringLiteral => {
                report
                    .title("block label is a string literal")
                    .add_labelled_span(span, "block label is a string literal");
            }
            ParseWarningKind::ForeignTag(foreign) => {
                let tag = foreign.syntax.tag_name().unwrap_or_default();
                report
                    .title(format!("`{{% {tag} %}}` isn't a tag in {}", foreign.dialect.title()))
                    .add_span(span)
                    .add_help(foreign.help());
            }
            ParseWarningKind::UnknownTag(_) | ParseWarningKind::UnknownFilter(_) => {
                unreachable!("an unknown name is reported above")
            }
            ParseWarningKind::HashComment(foreign) => {
                report
                    .title(format!("`{{# #}}` isn't a comment in {}", foreign.dialect.title()))
                    .add_span(span)
                    .add_help(foreign.help());
            }
            ParseWarningKind::ForeignLoopVariable(foreign) => {
                let (variable, attribute) = foreign.syntax.loop_read_name().unwrap_or_default();
                let dialect = foreign.dialect;
                let title = if variable == dialect.loop_variable() {
                    format!(
                        "`{attribute}` isn't an attribute of `{variable}` in {}",
                        dialect.title()
                    )
                } else {
                    format!("`{variable}` isn't the loop variable in {}", dialect.title())
                };

                report.title(title).add_span(span).add_help(foreign.help());
            }
            // The warning reads as the error would, with a note on why it
            // isn't one.
            ParseWarningKind::LaxMarkup(error) => {
                let mut reports = error.into_reports(span.id, source);
                for report in &mut reports {
                    report.kind(ReportKind::Warning).add_note(
                        "Liquid's strict parser rejects this, and Jekyll reads it with the lax \
                         parser instead, so it is kept as it is written",
                    );
                }

                return reports;
            }
            ParseWarningKind::IgnoredMarkup { dialect, tag, markup, in_if } => {
                report
                    .title(format!("{} ignores `{markup}` after `{tag}`", dialect.title()))
                    .add_span(span);

                // An `if` after the `else` of an `if` block likely means a
                // branch with a condition, e.g. `{% else if b %}`.
                if in_if
                    && let Some(condition) = markup.strip_prefix("if")
                    && condition.starts_with(char::is_whitespace)
                {
                    let (elif, condition) = (dialect.elif_tag(), condition.trim_start());
                    report.add_help(format!(
                        "`{{% {elif} {condition} %}}` starts a branch with a condition"
                    ));
                }
            }
            ParseWarningKind::LateClause { dialect, name, in_case } => {
                let tag = if name == Keyword::Elif { dialect.elif_tag() } else { name.as_ref() };
                let title = match (name, in_case) {
                    (_, false) => format!("`{tag}` after `else` never renders"),
                    (Keyword::Else, true) => "`else` after another `else`".to_string(),
                    (_, true) => format!("`{tag}` after `else`"),
                };
                let help = match (name, in_case) {
                    (Keyword::Else, false) => "only the first `else` of a block renders",
                    (Keyword::Else, true) => "each `else` renders when no `when` before it matches",
                    (_, false) => "move it before the `else`",
                    (_, true) => {
                        "the `else` renders too when it matches, so move it before the `else`"
                    }
                };

                report.title(title).add_span(span).add_help(help);
            }
        }

        reporter.into_reports()
    }
}
