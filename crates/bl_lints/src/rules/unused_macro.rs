//! The [UNUSED_MACRO] rule.

use bl_ast::Dialect;
use bl_ast_utils::Template;

use crate::{
    Findings, Rule,
    bindings::{Binding, BindingKind, unread_bindings},
    registry::declare_rule,
};

declare_rule! {
    /// ## What it does
    /// Checks for a macro that only its own template can call, and doesn't.
    ///
    /// ## Why is this bad?
    /// A macro that nothing calls is likely left over, or its name is misspelt
    /// where it is called.
    ///
    /// Other templates can import a macro, so this rule only checks those that
    /// Jinja and Nunjucks don't export: one in a block, and one whose name
    /// starts with `_` in a template without blocks. It doesn't check a macro
    /// where an `{% include %}` may call it.
    ///
    /// ## Example
    /// ```jinja
    /// {% block content %}
    /// {% macro field(name) %}<input name="{{ name }}">{% endmacro %}
    /// <input name="email">
    /// {% endblock %}
    /// ```
    ///
    /// Use instead:
    /// ```jinja
    /// {% block content %}
    /// {% macro field(name) %}<input name="{{ name }}">{% endmacro %}
    /// {{ field("email") }}
    /// {% endblock %}
    /// ```
    ///
    /// ## References
    /// - [Jinja: macros](https://jinja.palletsprojects.com/en/stable/templates/#macros)
    /// - [Nunjucks: `macro`](https://mozilla.github.io/nunjucks/templating.html#macro)
    pub UNUSED_MACRO: "unused-macro",
    suspicious,
    warn,
    "a macro that only its own template can call, and doesn't"
}

/// Report each macro of `template` that nothing calls, unless another template
/// may call it. [Jinja] and Nunjucks don't export a macro in a block, or one
/// whose name starts with `_`, while any template can import a [Twig] macro.
///
/// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#import
/// [Twig]: https://twig.symfony.com/doc/3.x/tags/macro.html
pub(crate) fn check(template: Template, findings: &mut Findings) {
    let is_checked = matches!(template.dialect, Dialect::Jinja | Dialect::Nunjucks);
    if !is_checked || !template.source.source.contains("macro") {
        return;
    }

    for Binding { kind, name, scope } in unread_bindings(template) {
        let label = template.hunk(name);
        let is_exported = scope.is_template && !label.starts_with('_');
        if kind != BindingKind::Macro || is_exported || scope.has_blocks || scope.reads_all {
            continue;
        }

        let span = template.span(name);
        findings.add(Rule::UnusedMacro, span, |report| {
            report
                .title(format!("the macro `{label}` is never called"))
                .add_labelled_span(span, "defined here, where no other template can import it")
                .add_help("remove it, or check that its name is spelt the same where it is called");
        });
    }
}
