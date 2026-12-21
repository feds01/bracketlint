//! The [UNESCAPED_OUTPUT] rule.

use bl_ast_utils::Template;

use crate::{Findings, Rule, filters::applied_filters, registry::declare_rule};

declare_rule! {
    /// ## What it does
    /// Checks for a filter that outputs a value without escaping it: `safe`,
    /// Django's `safeseq`, or Twig's `raw`.
    ///
    /// ## Why restrict this?
    /// If any of the value comes from a user, they can put a script in the
    /// page. A value that is HTML is safer marked as such in the code that
    /// makes it, e.g. with Django's `format_html`, or `Markup` in Jinja, where
    /// it can be checked.
    ///
    /// Many templates output trusted HTML this way, so this rule is off by
    /// default. Turn it on to have each use of the filters looked at, and
    /// suppress it where the value is trusted. It doesn't check a filter on a
    /// literal, e.g. `"<br>"|safe`.
    ///
    /// ## Example
    /// ```django
    /// {{ comment.body|safe }}
    /// ```
    ///
    /// Use instead:
    /// ```django
    /// {{ comment.body }}
    /// ```
    ///
    /// ## References
    /// - [Django: automatic HTML escaping](https://docs.djangoproject.com/en/stable/ref/templates/language/#automatic-html-escaping)
    /// - [Jinja: HTML escaping](https://jinja.palletsprojects.com/en/stable/templates/#html-escaping)
    /// - [Twig: `raw`](https://twig.symfony.com/doc/3.x/filters/raw.html)
    pub UNESCAPED_OUTPUT: "unescaped-output",
    restriction,
    off,
    "a filter that outputs a value without escaping it"
}

/// Report each filter in `template` that marks a value as safe, see
/// [bl_ast::Dialect::unescaping_filters].
pub(crate) fn check(template: Template, findings: &mut Findings) {
    let unescaping = template.dialect.unescaping_filters();

    for filter in applied_filters(template) {
        let name = template.hunk(filter.name);
        if filter.to_literal || !unescaping.contains(&name) {
            continue;
        }

        let span = template.span(filter.name);
        findings.add(Rule::UnescapedOutput, span, |report| {
            report
                .title(format!("`{name}` outputs a value without escaping it"))
                .add_labelled_span(span, "not escaped from here")
                .add_help("remove the filter, or suppress this rule here if the value is trusted");
        });
    }
}
