//! The [FOREIGN_TAG] rule, which the parser checks as it reads a template:
//! `bl_parse` reports its `ParseWarningKind::ForeignTag` warnings as this rule,
//! so it has no `check` here.

use crate::registry::declare_rule;

declare_rule! {
    /// ## What it does
    /// Checks for tags that are spelled as another dialect spells one of its
    /// tags, such as Liquid's `elsif` in Jinja, which spells it `elif`, or
    /// Django's `{% empty %}` in Jinja, whose loops take an `{% else %}`
    /// instead.
    ///
    /// ## Why is this bad?
    /// The template is likely written for the other dialect, and its engine
    /// rejects the tag, or reads it as a tag of its own.
    ///
    /// ## Example
    /// ```jinja
    /// {% if user %}Hello{% elsif guest %}Welcome{% endif %}
    /// ```
    ///
    /// Use instead:
    /// ```jinja
    /// {% if user %}Hello{% elif guest %}Welcome{% endif %}
    /// ```
    pub FOREIGN_TAG: "foreign-tag",
    suspicious,
    warn,
    "a tag that is spelled as another dialect spells it"
}
