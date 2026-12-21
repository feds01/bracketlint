//! The [UNKNOWN_FILTER] rule, which the parser checks as it reads a template:
//! `bl_parse` reports its `ParseWarningKind::UnknownFilter` warnings as this
//! rule, so it has no `check` here.

use crate::registry::declare_rule;

declare_rule! {
    /// ## What it does
    /// Checks for filters that the template's dialect doesn't have, such as a
    /// misspelled one, and names the filter that was likely meant.
    ///
    /// ## Why is this bad?
    /// An engine rejects a filter that it doesn't have, so the template doesn't
    /// render. A filter that the project or its engine registers is fine: list
    /// it under `filters` in the dialect's table of `bracketlint.toml`, and it
    /// isn't reported. A Django template also has the filters of the libraries
    /// that it loads from Django, such as `{% load humanize %}`, and its
    /// filters aren't checked once it loads any other library, whose filters
    /// bracketlint doesn't know.
    ///
    /// ## Example
    /// ```django
    /// {{ value|lenght }}
    /// ```
    ///
    /// Use instead:
    /// ```django
    /// {{ value|length }}
    /// ```
    ///
    /// ## References
    /// - [Configuration: the tags and filters of a dialect](https://feds01.github.io/bracketlint/configuration.html#django-jinja-liquid-nunjucks-and-twig)
    pub UNKNOWN_FILTER: "unknown-filter",
    suspicious,
    warn,
    "a filter that the template's dialect doesn't have"
}
