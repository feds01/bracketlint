//! The [INVALID_SUPPRESSION] rule, which is checked as the suppression
//! comments of a template are read, see [crate::suppression].

use crate::registry::declare_rule;

declare_rule! {
    /// ## What it does
    /// Checks for comments that start with `bracketlint:`, as a suppression
    /// comment does, but can't be read as one, such as one that names a rule
    /// that doesn't exist.
    ///
    /// ## Why is this bad?
    /// The comment suppresses nothing, so what it was meant to suppress is
    /// still reported, and the comment looks like it does something.
    ///
    /// ## Example
    /// ```jinja
    /// {# bracketlint: ignore[unknown-filters] the engine registers it #}
    /// {{ post.body|markdown }}
    /// ```
    ///
    /// Use instead:
    /// ```jinja
    /// {# bracketlint: ignore[unknown-filter] the engine registers it #}
    /// {{ post.body|markdown }}
    /// ```
    ///
    /// ## References
    /// - [Checking: suppression comments](https://feds01.github.io/bracketlint/checking.html#suppression-comments)
    pub INVALID_SUPPRESSION: "invalid-suppression",
    suspicious,
    warn,
    "a suppression comment that can't be read"
}
