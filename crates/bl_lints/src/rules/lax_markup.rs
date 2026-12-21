//! The [LAX_MARKUP] rule, which the parser checks as it reads a template:
//! `bl_parse` reports its `ParseWarningKind::LaxMarkup` warnings as this rule,
//! so it has no `check` here.

use crate::registry::declare_rule;

declare_rule! {
    /// ## What it does
    /// Checks for the markup of Liquid tags and `{{ }}` that only Liquid's lax
    /// parser reads, such as parentheses in a condition.
    ///
    /// ## Why is this bad?
    /// Liquid's strict parser, which Shopify uses, rejects it. Jekyll reads
    /// templates with the lax parser, which skips what it can't read, so the
    /// template may not do what it says.
    ///
    /// ## Example
    /// ```liquid
    /// {% if (user == empty) %}Sign in{% endif %}
    /// ```
    ///
    /// Use instead:
    /// ```liquid
    /// {% if user == empty %}Sign in{% endif %}
    /// ```
    pub LAX_MARKUP: "lax-markup",
    suspicious,
    warn,
    "the markup of a Liquid tag or `{{ }}` that only Liquid's lax parser reads"
}
