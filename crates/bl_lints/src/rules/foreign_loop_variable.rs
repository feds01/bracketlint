//! The [FOREIGN_LOOP_VARIABLE] rule, which the parser checks as it reads a
//! template: `bl_parse` reports its `ParseWarningKind::ForeignLoopVariable`
//! warnings as this rule, so it has no `check` here.

use crate::registry::declare_rule;

declare_rule! {
    /// ## What it does
    /// Checks for reads, in a `for` loop, of another dialect's loop variable,
    /// such as Jinja's `loop.index` in Liquid, or of an attribute that only
    /// another dialect's has, such as Django's `forloop.counter` in Liquid.
    ///
    /// ## Why is this bad?
    /// Each dialect names the variable that tells a loop's iteration, and its
    /// attributes, its own way: `forloop` in Django and Liquid, and `loop` in
    /// Jinja, Nunjucks and Twig. Another dialect's is likely undefined, so it
    /// renders as nothing.
    ///
    /// ## Example
    /// ```liquid
    /// {% for item in items %}{{ loop.index }}. {{ item }}{% endfor %}
    /// ```
    ///
    /// Use instead:
    /// ```liquid
    /// {% for item in items %}{{ forloop.index }}. {{ item }}{% endfor %}
    /// ```
    ///
    /// ## References
    /// - [Liquid: `forloop`](https://shopify.github.io/liquid/tags/iteration/#forloop-object)
    pub FOREIGN_LOOP_VARIABLE: "foreign-loop-variable",
    suspicious,
    warn,
    "a read of another dialect's loop variable in a `for` loop"
}
