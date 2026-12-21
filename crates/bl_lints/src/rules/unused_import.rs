//! The [UNUSED_IMPORT] rule.

use bl_ast_utils::Template;

use crate::{
    Findings, Rule,
    bindings::{Binding, BindingKind, unread_bindings},
    registry::declare_rule,
};

declare_rule! {
    /// ## What it does
    /// Checks for a name that an `{% import %}` or a `{% from %}` imports, and
    /// that the template never uses.
    ///
    /// ## Why is this bad?
    /// The engine loads and runs the template that it imports for nothing, and
    /// a reader looks for where it is used.
    ///
    /// An `{% include %}` can use the names that are imported around it, so
    /// this rule doesn't check them.
    ///
    /// ## Example
    /// ```jinja
    /// {% from "forms.html" import field, label %}
    /// {{ field("email") }}
    /// ```
    ///
    /// Use instead:
    /// ```jinja
    /// {% from "forms.html" import field %}
    /// {{ field("email") }}
    /// ```
    ///
    /// ## References
    /// - [Jinja: import](https://jinja.palletsprojects.com/en/stable/templates/#import)
    /// - [Nunjucks: `import`](https://mozilla.github.io/nunjucks/templating.html#import)
    /// - [Twig: `import`](https://twig.symfony.com/doc/3.x/tags/import.html)
    pub UNUSED_IMPORT: "unused-import",
    suspicious,
    warn,
    "a name that is imported and never used"
}

/// Report each name that `template` imports, and that nothing uses.
pub(crate) fn check(template: Template, findings: &mut Findings) {
    if !template.source.source.contains("import") {
        return;
    }

    for Binding { kind, name, scope } in unread_bindings(template) {
        if kind != BindingKind::Import || scope.reads_all {
            continue;
        }

        let (label, span) = (template.hunk(name), template.span(name));
        findings.add(Rule::UnusedImport, span, |report| {
            report
                .title(format!("the import `{label}` is never used"))
                .add_labelled_span(span, "imported here")
                .add_help("remove it from the import");
        });
    }
}
