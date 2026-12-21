//! The [CONTENT_OUTSIDE_BLOCKS] rule.

use bl_ast::{AstNode, ByteRange, Statement, Tag};

use crate::{Findings, Rule, Template, registry::declare_rule};

declare_rule! {
    /// ## What it does
    /// Checks for output outside blocks in a template that extends another,
    /// such as text, or a `{{ }}`, between its blocks.
    ///
    /// ## Why is this bad?
    /// A template that extends another renders the other, with its own blocks
    /// in place of the other's blocks of the same names, so it only renders
    /// what is in its blocks. Django, Jinja and Nunjucks don't render its
    /// output outside them, and Twig rejects the template. Django and Jinja
    /// render the output before its `{% extends %}`, before the template that
    /// it extends, so this rule leaves it to them.
    ///
    /// ## Example
    /// ```jinja
    /// {% extends "base.html" %}
    /// <h1>{{ title }}</h1>
    /// {% block content %}{{ body }}{% endblock %}
    /// ```
    ///
    /// Use instead:
    /// ```jinja
    /// {% extends "base.html" %}
    /// {% block content %}<h1>{{ title }}</h1>{{ body }}{% endblock %}
    /// ```
    ///
    /// ## References
    /// - [Jinja: child template](https://jinja.palletsprojects.com/en/stable/templates/#child-template)
    /// - [Twig: `extends`](https://twig.symfony.com/doc/3.x/tags/extends.html#child-template)
    pub CONTENT_OUTSIDE_BLOCKS: "content-outside-blocks",
    correctness,
    error,
    "output outside blocks in a template that extends another"
}

/// Report the output outside blocks in a template that extends another, which
/// [Django], [Jinja] and [Nunjucks] don't render, and [Twig] rejects, see
/// [bl_ast::Dialect::rejects_output_outside_blocks]. Django and Jinja render
/// the output before the `{% extends %}`, see
/// [bl_ast::Dialect::renders_output_before_extends].
///
/// [Django]: https://github.com/django/django/blob/6.1.4/django/template/loader_tags.py#L134-L160
/// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/compiler.py#L1503-L1508
/// [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/compiler.js#L1127-L1133
/// [Twig]: https://github.com/twigphp/Twig/blob/v3.32.0/src/NodeVisitor/CorrectnessNodeVisitor.php#L102-L105
pub(crate) fn check(template: Template, findings: &mut Findings) {
    let Some((statements, extends)) = super::extends(template) else {
        return;
    };
    let dialect = template.dialect;
    let start = if dialect.renders_output_before_extends() { extends + 1 } else { 0 };

    // A run of output between the tags at the top of the template, such as
    // `<h1>{{ title }}</h1>`, is reported once.
    let statements = &statements[start..];
    let in_bodies = in_bodies(template, statements);
    let mut run: Option<ByteRange> = None;
    for (statement, in_body) in statements.iter().zip(in_bodies) {
        let output = if in_body { Output::None } else { output(template, statement) };
        match output {
            Output::Some(range) => run = Some(run.map_or(range, |run| run.join(range))),
            Output::Blank => {}
            Output::None => {
                if let Some(run) = run.take() {
                    report(template, findings, run);
                }
            }
        }
    }
    if let Some(run) = run {
        report(template, findings, run);
    }
}

/// Whether a statement at the top of a template outputs anything.
enum Output {
    /// It outputs what is at the range.
    Some(ByteRange),

    /// It outputs only whitespace, or nothing, like a comment, which doesn't
    /// end a run of output.
    Blank,

    /// It doesn't output anything, like a tag, which ends a run of output.
    None,
}

fn output(template: Template, statement: &AstNode<Statement>) -> Output {
    let range = statement.range();
    match statement.body() {
        Statement::Text(_) => match trimmed(template.hunk(range), range) {
            Some(range) => Output::Some(range),
            None => Output::Blank,
        },
        Statement::Inline(_) | Statement::Tag(Tag::Raw(_)) => Output::Some(range),
        Statement::Comment(_) => Output::Blank,
        Statement::Tag(_) => Output::None,
    }
}

/// Whether each of `statements` is in the body of a tag that the parser reads
/// as a tag of its own, such as a `{% macro %}`, or a `{% set %}` with a body,
/// whose body is then between it and its end tag, rather than in the tag. Its
/// body is where it is defined, rather than at the top of the template, so it
/// isn't output there.
fn in_bodies(template: Template, statements: &[AstNode<Statement>]) -> Vec<bool> {
    let mut in_bodies = vec![false; statements.len()];
    let mut open: Vec<(&str, usize)> = Vec::new();

    for (index, statement) in statements.iter().enumerate() {
        let Statement::Tag(Tag::Generic(tag)) = statement.body() else {
            continue;
        };
        let name = template.hunk(tag.name.range());
        let Some(ended) = name.strip_prefix("end").filter(|ended| !ended.is_empty()) else {
            open.push((name, index));
            continue;
        };

        // An end tag ends the closest tag of its name, and the tags opened
        // after that one, which have no end tags. An end tag without one
        // ends a tag that the parser couldn't read, whose body may start
        // anywhere before it.
        let start = match open.iter().rposition(|&(name, _)| name == ended) {
            Some(at) => {
                let (_, start) = open[at];
                open.truncate(at);
                start
            }
            None => 0,
        };
        in_bodies[start..index].fill(true);
    }

    in_bodies
}

fn report(template: Template, findings: &mut Findings, output: ByteRange) {
    let dialect = template.dialect;
    let label = if dialect.rejects_output_outside_blocks() {
        format!("{} rejects this", dialect.title())
    } else {
        "this isn't rendered".to_string()
    };

    let span = template.span(output);
    findings.add(Rule::ContentOutsideBlocks, span, |report| {
        report
            .title("output outside a block in a template that extends another")
            .add_labelled_span(span, label)
            .add_help(
                "a template that extends another only renders its blocks, so move this into a \
                 `{% block %}`, or remove it",
            );
    });
}

/// The range of the text `text`, at `range`, without the whitespace around it,
/// unless it is only whitespace.
fn trimmed(text: &str, range: ByteRange) -> Option<ByteRange> {
    let start = range.start() + text.len() - text.trim_start().len();
    let end = range.start() + text.trim_end().len();
    (start < end).then(|| ByteRange::new(start, end - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_trimmed() {
        assert_eq!(trimmed("  ab \n", ByteRange::new(10, 15)), Some(ByteRange::new(12, 13)));
        assert_eq!(trimmed(" \n\t", ByteRange::new(0, 2)), None);
    }
}
