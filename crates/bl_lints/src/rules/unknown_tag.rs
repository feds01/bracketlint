//! The [UNKNOWN_TAG] rule, which the parser checks as it reads a template:
//! `bl_parse` reports its `ParseWarningKind::UnknownTag` warnings as this rule,
//! so it has no `check` here.

use crate::registry::declare_rule;

declare_rule! {
    /// ## What it does
    /// Checks for tags that the template's dialect doesn't have, such as a
    /// misspelled one.
    ///
    /// ## Why is this bad?
    /// An engine rejects a tag that it doesn't have, so the template doesn't
    /// render. A tag that the project or its engine registers is fine: list it
    /// under `tags` in the dialect's table of `bracketlint.toml`, and neither
    /// it nor its end tag is reported. A Django template also has the tags of
    /// the libraries that it loads from Django, such as `{% load i18n %}`, and
    /// its tags aren't checked once it loads any other library, whose tags
    /// bracketlint doesn't know.
    ///
    /// ## Example
    /// ```liquid
    /// {% section 'header' %}
    /// ```
    ///
    /// Use instead, when the engine registers the tag, as Shopify's does:
    /// ```toml
    /// [liquid]
    /// tags = ["section"]
    /// ```
    ///
    /// ## References
    /// - [Configuration: the tags and filters of a dialect](https://feds01.github.io/bracketlint/configuration.html#django-jinja-liquid-nunjucks-and-twig)
    pub UNKNOWN_TAG: "unknown-tag",
    suspicious,
    warn,
    "a tag that the template's dialect doesn't have"
}
