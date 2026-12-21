//! The [IGNORED_MARKUP] rule, which the parser checks as it reads a template:
//! `bl_parse` reports its `ParseWarningKind::IgnoredMarkup` warnings as this
//! rule, so it has no `check` here.

use crate::registry::declare_rule;

declare_rule! {
    /// ## What it does
    /// Checks for text after the name of an `{% else %}` or an end tag in
    /// Liquid, which ignores it.
    ///
    /// ## Why is this bad?
    /// The text looks like it does something, but Liquid ignores it: the
    /// `if b` of `{% else if b %}` is never checked, so the `else` renders
    /// whenever the `if` before it doesn't.
    ///
    /// ## Example
    /// ```liquid
    /// {% if user %}Hello{% else if guest %}Welcome{% endif %}
    /// ```
    ///
    /// Use instead:
    /// ```liquid
    /// {% if user %}Hello{% elsif guest %}Welcome{% endif %}
    /// ```
    ///
    /// ## References
    /// - [Liquid: `if`](https://shopify.github.io/liquid/tags/control-flow/#if)
    pub IGNORED_MARKUP: "ignored-markup",
    suspicious,
    warn,
    "text after the name of an `{% else %}` or end tag, which the dialect ignores"
}
