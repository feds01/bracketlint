//! Any parser errors that the parser can emit and report.

use bl_ast::{ByteRange, ForeignSyntax, Keyword, SourceId};
use bl_lexer::token::TokenKind;
use bl_reporting::{ReportBuilder, Reports, help};
use derive_more::Constructor;

use super::expected::ExpectedItem;

/// A [ParseError] represents possible errors that occur when transforming the
/// token stream into the AST.
#[derive(Clone, Copy, Debug, Constructor)]
pub struct ParseError {
    /// The kind of error that was encountered.
    kind: ParseErrorKind,

    /// Where the error is, in the source that the parser parses. It isn't a
    /// [bl_ast::Span], since the parser knows the source, so that the error,
    /// which each [super::ParseResult] can hold, is smaller.
    range: ByteRange,

    /// An optional vector of tokens that are expected to circumvent the error.
    expected: ExpectedItem,

    /// An optional token in question that was received byt shouldn't of been
    received: Option<TokenKind>,

    /// The syntax of another dialect that the error is at, if any, e.g. a `,`
    /// between a tag's arguments in Jinja, which the error names.
    foreign: Option<ForeignSyntax>,
}

impl ParseError {
    /// The [ByteRange] that the error is at.
    pub fn range(&self) -> ByteRange {
        self.range
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ParseErrorKind {
    /// Generic error specifying an expected token atom.
    UnExpected,

    /// Expected a top level statement, either being some block or
    /// just text. This is effectively an invariant as tokens at the
    /// top level can only be [TokenKind::Text] or delimited [TokenKind::Tree]s.
    Statement,

    /// Expected a statement to be a tag, or the block has tokens that begin
    /// a tag, e.g.
    ///
    /// ```django
    /// {% if user.is_active %}
    /// ```
    Tag,

    /// For tags that expect a termination, e.g. `{% endif %}`, this error
    /// represents the case where the termination is missing, e.g.
    /// ```ignore
    /// {% if user.is_active %}
    ///   ...
    ///
    /// <EOF>
    /// ```
    ///
    /// It is at the tag that opens the block, and holds its keyword and that of
    /// the tag that closes it, e.g. `if` and `endif`, and whether the tag is a
    /// line of a `{% liquid %}` tag.
    UnclosedTag { opening: Keyword, end: Keyword, line: bool },

    /// A named block that is never closed by the end tag that names it too,
    /// e.g. a Django `{% verbatim a %}` without `{% endverbatim a %}`, see
    /// [bl_ast::Dialect::has_named_verbatim_blocks]. It is at the tag that
    /// opens the block, whose contents follow `end` in the end tag, so the
    /// report reads them from the source rather than the error holding them.
    UnclosedNamedTag,

    /// An end tag that closes no open block, e.g. the second `{% endif %}` in
    /// ```django
    /// {% if a %}1{% endif %}{% endif %}
    /// ```
    ///
    /// It holds the keyword of the end tag and that of the tag that opens the
    /// block that it would close, e.g. `endif` and `if`, and whether the end
    /// tag is a line of a `{% liquid %}` tag.
    UnopenedTag { end: Keyword, opening: Keyword, line: bool },

    /// An `{% endblock %}` that names another block than the one that it
    /// closes, whose name is at `label`, e.g.
    /// ```django
    /// {% block title %}{% endblock content %}
    /// ```
    EndBlockName { label: ByteRange },

    /// A `=` after a condition, which is likely meant as `==`, e.g.
    /// ```django
    /// {% if x = 1 %}
    /// ```
    AssignmentInCondition,

    /// The kind of callable that a Twig `guard` checks for is missing, or
    /// isn't one of `function`, `filter` and `test`, e.g.
    /// ```twig
    /// {% guard macro forms %}
    /// ```
    GuardKind,
}

impl ParseError {
    /// The reports of the error, which is in the source `id`, whose contents
    /// are `source`.
    pub fn into_reports(self, id: SourceId, source: &str) -> Reports {
        let expected = self.expected;

        // Default label used when marking where the error occurred
        let mut span_label = "".to_string();

        // The other places that the error is about, and their labels.
        let mut related = vec![];

        // We can have multiple notes describing what could be done about the error.
        let mut help_notes = vec![];

        let mut base_message = match &self.kind {
            ParseErrorKind::UnExpected => match &self.received {
                Some(kind) => format!("unexpectedly encountered {}", kind.as_error_string()),
                None => "unexpectedly reached the end of input".to_string(),
            },
            ParseErrorKind::Statement => "expected a statement".to_string(),
            ParseErrorKind::Tag => "expected a tag".to_string(),
            ParseErrorKind::UnclosedTag { opening, end, line } => {
                span_label = "opened here".to_string();
                help_notes.push(help!("add {}", tag(*end, *line)));
                format!("{} is never closed", tag(*opening, *line))
            }
            // A named [Django] block ends at the tag whose contents are `end`
            // and those of the tag that opens it, which are all that is between
            // its delimiters, as Django has no whitespace control markers.
            //
            // [Django]: https://github.com/django/django/blob/6.1.2/django/template/base.py#L445-L456
            ParseErrorKind::UnclosedNamedTag => {
                let opening = &source[self.range.start()..=self.range.end()];
                let contents = opening.get(2..opening.len().saturating_sub(2)).unwrap_or_default();
                let contents = contents.trim();
                span_label = "opened here".to_string();
                help_notes.push(help!("add `{{% end{contents} %}}`"));
                format!("`{{% {contents} %}}` is never closed")
            }
            ParseErrorKind::UnopenedTag { end, opening, line } => {
                format!("{} has no {} to close", tag(*end, *line), tag(*opening, *line))
            }
            ParseErrorKind::EndBlockName { label: label_range } => {
                let label = &source[label_range.start()..=label_range.end()];
                let end_label = &source[self.range.start()..=self.range.end()];
                span_label = "this names another block".to_string();
                related.push((*label_range, "opened here"));
                help_notes.push(help!("write `{{% endblock {label} %}}`, or `{{% endblock %}}`"));
                format!("`{{% endblock {end_label} %}}` closes the block `{label}`")
            }
            ParseErrorKind::AssignmentInCondition => {
                help_notes.push(help!("use `==` to compare"));
                "`=` in a condition".to_string()
            }
            ParseErrorKind::GuardKind => {
                "expected `function`, `filter` or `test` after `guard`".to_string()
            }
        };

        // `ParseErrorKind::Expected` format the error message in their own way,
        // whereas all the other error types follow a conformed order to
        // formatting expected tokens.
        if !matches!(&self.kind, ParseErrorKind::UnExpected)
            && let Some(kind) = self.received
        {
            let atom_msg = format!(", however received {}", kind.as_error_string());
            base_message.push_str(&atom_msg);
        }

        // If the generated error has suggested tokens that aren't empty.
        if !expected.is_empty() {
            help_notes.push(help!("expected {expected}"));
        }

        if let Some(foreign) = self.foreign {
            help_notes.push(help!("{}", foreign.help()));
        }

        // Now actually build the report
        let mut reporter = ReportBuilder::default();
        let report = reporter.error();
        report.title(base_message).add_labelled_span(self.range.into_span(id), span_label);
        for (range, label) in related {
            report.add_labelled_span(range.into_span(id), label);
        }

        // Add the `help` messages to the report
        for note in help_notes {
            report.add_element(note);
        }

        reporter.into_reports()
    }
}

/// The tag whose keyword is `kwd`, as in `{% if %}`, or as in `if` on a `line`
/// of a `{% liquid %}` tag, which has no `{% %}`.
fn tag(kwd: Keyword, line: bool) -> String {
    if line { format!("`{kwd}`") } else { format!("`{{% {kwd} %}}`") }
}
