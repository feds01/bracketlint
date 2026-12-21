//! The [FOREIGN_COMMENT] rule, which the parser checks as it reads a template:
//! `bl_parse` reports its `ParseWarningKind::HashComment` warnings as this
//! rule, so it has no `check` here.

use crate::registry::declare_rule;

declare_rule! {
    /// ## What it does
    /// Checks for `{# #}` in Liquid templates, which have no such comments.
    ///
    /// ## Why is this bad?
    /// Liquid outputs a `{# #}` as it is written, so the comment shows on the
    /// page. Liquid writes a comment as an inline `{% # %}` tag, or a
    /// `{% comment %}` block.
    ///
    /// ## Example
    /// ```liquid
    /// {# the product's title #}
    /// {{ product.title }}
    /// ```
    ///
    /// Use instead:
    /// ```liquid
    /// {% # the product's title %}
    /// {{ product.title }}
    /// ```
    ///
    /// ## References
    /// - [Liquid: inline comments](https://shopify.github.io/liquid/tags/template/#inline-comments)
    pub FOREIGN_COMMENT: "foreign-comment",
    suspicious,
    warn,
    "a `{# #}` in a dialect without such comments"
}
