//! The [EXTENDS_NOT_FIRST] rule.

use bl_ast::Statement;
use bl_ast_utils::Template;

use crate::{Findings, Rule, registry::declare_rule};

declare_rule! {
    /// ## What it does
    /// Checks for an `{% extends %}` after another tag in a Django template.
    ///
    /// ## Why is this bad?
    /// Django rejects a template whose `{% extends %}` comes after a tag, a
    /// `{{ }}` or a `{% comment %}` block, though it takes text and `{# #}`
    /// comments before it. A `{% load %}` can come after it.
    ///
    /// ## Example
    /// ```django
    /// {% load static %}
    /// {% extends "base.html" %}
    /// ```
    ///
    /// Use instead:
    /// ```django
    /// {% extends "base.html" %}
    /// {% load static %}
    /// ```
    ///
    /// ## References
    /// - [Django: template inheritance](https://docs.djangoproject.com/en/stable/ref/templates/language/#template-inheritance)
    pub EXTENDS_NOT_FIRST: "extends-not-first",
    correctness,
    error,
    "an `{% extends %}` after another tag in a Django template"
}

/// Report the `{% extends %}` of a [Django] template after a tag, a `{{ }}` or
/// a `{% comment %}` block, which Django rejects, see
/// [bl_ast::Dialect::extends_must_be_first_tag].
///
/// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/language/#template-inheritance
pub(crate) fn check(template: Template, findings: &mut Findings) {
    if !template.dialect.extends_must_be_first_tag() {
        return;
    }
    let Some(extends) = template.extends() else {
        return;
    };
    let statements = template.statements();

    let first = statements[..extends].iter().find(|statement| match statement.body() {
        Statement::Text(_) => false,
        Statement::Comment(comment) => comment.block.is_some(),
        Statement::Tag(_) | Statement::Inline(_) => true,
    });
    let Some(first) = first else {
        return;
    };

    let extends = template.span(statements[extends].range());
    findings.add(Rule::ExtendsNotFirst, extends, |report| {
        report
            .title("`{% extends %}` isn't the first tag in the template")
            .add_labelled_span(extends, "Django requires it to be the first tag")
            .add_labelled_span(template.span(first.range()), "this tag comes before it")
            .add_help("move `{% extends %}` above the other tags");
    });
}
