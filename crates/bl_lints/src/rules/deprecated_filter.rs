//! The [DEPRECATED_FILTER] rule.

use bl_ast_utils::Template;

use crate::{Findings, Rule, filters::applied_filters, registry::declare_rule};

declare_rule! {
    /// ## What it does
    /// Checks for a filter that the template's dialect has deprecated: Twig's
    /// `spaceless`.
    ///
    /// ## Why is this bad?
    /// A later version of the engine can remove the filter. Twig 4.0 removes
    /// `spaceless`.
    ///
    /// ## Example
    /// ```twig
    /// {% apply spaceless %}
    ///     <b>{{ name }}</b>
    /// {% endapply %}
    /// ```
    ///
    /// Use instead:
    /// ```twig
    /// <b>
    ///     {{- name -}}
    /// </b>
    /// ```
    ///
    /// ## References
    /// - [Twig: `spaceless`](https://twig.symfony.com/doc/3.x/filters/spaceless.html)
    /// - [Twig: whitespace control](https://twig.symfony.com/doc/3.x/templates.html#whitespace-control)
    pub DEPRECATED_FILTER: "deprecated-filter",
    suspicious,
    warn,
    "a filter that the template's dialect has deprecated"
}

/// Report each filter in `template` that its dialect has deprecated, see
/// [bl_ast::Dialect::deprecated_filter].
pub(crate) fn check(template: Template, findings: &mut Findings) {
    // Only Twig has any, so the others' templates aren't walked.
    if !template.dialect.filters().iter().any(|name| {
        template.dialect.deprecated_filter(name).is_some() && template.source.source.contains(name)
    }) {
        return;
    }

    for filter in applied_filters(template) {
        let name = template.hunk(filter.name);
        let Some(instead) = template.dialect.deprecated_filter(name) else {
            continue;
        };

        let span = template.span(filter.name);
        findings.add(Rule::DeprecatedFilter, span, |report| {
            report
                .title(format!("{} has deprecated the filter `{name}`", template.dialect.title()))
                .add_labelled_span(span, "deprecated filter")
                .add_help(instead);
        });
    }
}
