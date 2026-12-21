//! The [CLAUSE_AFTER_ELSE] rule, which the parser checks as it reads a
//! template: `bl_parse` reports its `ParseWarningKind::LateClause` warnings as
//! this rule, so it has no `check` here.

use crate::registry::declare_rule;

declare_rule! {
    /// ## What it does
    /// Checks for clauses after the `{% else %}` of an `if`, `unless` or
    /// `case` block in Liquid, which takes them.
    ///
    /// ## Why is this bad?
    /// The clauses after the `else` of an `if` or `unless` never render, since
    /// the `else` renders before them whenever the conditions before it are
    /// false. A `case` renders each `when` that matches, and each `else` that
    /// no match comes before, so a `when` after an `else` renders along with
    /// it.
    ///
    /// ## Example
    /// ```liquid
    /// {% if user %}Hello{% else %}Sign in{% elsif guest %}Welcome{% endif %}
    /// ```
    ///
    /// Use instead:
    /// ```liquid
    /// {% if user %}Hello{% elsif guest %}Welcome{% else %}Sign in{% endif %}
    /// ```
    pub CLAUSE_AFTER_ELSE: "clause-after-else",
    suspicious,
    warn,
    "a clause after the `{% else %}` of an `if`, `unless` or `case` block"
}
