//! The [UNUSED_VARIABLE] rule.

use bl_ast_utils::Template;

use crate::{
    Findings, Rule,
    bindings::{Binding, BindingKind, unread_bindings},
    registry::declare_rule,
};

declare_rule! {
    /// ## What it does
    /// Checks for a variable that a template sets and never reads.
    ///
    /// ## Why is this bad?
    /// A variable that nothing reads is likely left over, or its name is
    /// misspelt where it is set or read.
    ///
    /// Other templates can read a variable that is set at the top of a Jinja,
    /// Nunjucks or Twig template, such as the one that it extends, so this rule
    /// only checks those set in a block, a loop or a macro. It doesn't check a
    /// variable where an `{% include %}`, or a block inside, may read it, nor
    /// one whose name starts with `_`, which says that it isn't read.
    ///
    /// A Liquid snippet can set a variable for the template that renders it
    /// with `{% include %}`. Suppress the rule there.
    ///
    /// ## Example
    /// ```jinja
    /// {% block content %}
    /// {% set heading = page.title %}
    /// <h1>{{ page.title }}</h1>
    /// {% endblock %}
    /// ```
    ///
    /// Use instead:
    /// ```jinja
    /// {% block content %}
    /// {% set heading = page.title %}
    /// <h1>{{ heading }}</h1>
    /// {% endblock %}
    /// ```
    ///
    /// ## References
    /// - [Jinja: assignments](https://jinja.palletsprojects.com/en/stable/templates/#assignments)
    /// - [Liquid: `assign`](https://shopify.github.io/liquid/tags/variable/#assign)
    pub UNUSED_VARIABLE: "unused-variable",
    suspicious,
    warn,
    "a variable that is set and never read"
}

/// Report each variable of `template` that nothing reads, unless another
/// template may read it.
pub(crate) fn check(template: Template, findings: &mut Findings) {
    let source = template.source.source;
    if !["set", "assign", "capture"].iter().any(|tag| source.contains(tag)) {
        return;
    }

    for Binding { kind, name, scope } in unread_bindings(template) {
        // A template that a [Liquid] one renders with `{% render %}` has
        // variables of its own, so only an `{% include %}` shares them.
        //
        // [Liquid]: https://shopify.github.io/liquid/tags/template/#render
        let is_shared = !template.dialect.is_liquid() && (scope.is_template || scope.has_blocks);
        let label = template.hunk(name);
        if kind != BindingKind::Variable || is_shared || scope.reads_all || label.starts_with('_') {
            continue;
        }

        let span = template.span(name);
        findings.add(Rule::UnusedVariable, span, |report| {
            report
                .title(format!("the variable `{label}` is never read"))
                .add_labelled_span(span, "set here")
                .add_help("remove it, or check that its name is spelt the same where it is read");
        });
    }
}
