//! The [STRING_BLOCK_LABEL] rule, which the parser checks as it reads a
//! template: `bl_parse` reports its
//! `ParseWarningKind::BlockLabelIsStringLiteral` warnings as this rule, so it
//! has no `check` here.

use crate::registry::declare_rule;

declare_rule! {
    /// ## What it does
    /// Checks for blocks whose name is written as a string, in quotes.
    ///
    /// ## Why is this bad?
    /// Jinja, Nunjucks and Twig reject it. Django takes the quotes as part of
    /// the name, so the block doesn't override the block of the template that
    /// it extends whose name has no quotes.
    ///
    /// ## Example
    /// ```django
    /// {% block "content" %}{% endblock %}
    /// ```
    ///
    /// Use instead:
    /// ```django
    /// {% block content %}{% endblock %}
    /// ```
    pub STRING_BLOCK_LABEL: "string-block-label",
    suspicious,
    warn,
    "a block whose name is a string"
}
