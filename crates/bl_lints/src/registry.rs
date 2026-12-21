//! The registry of the rules that bracketlint checks templates with.
//!
//! Each rule is declared in a module of its own under [crate::rules], with
//! [declare_rule], as clippy declares its lints: its docs, which the user guide
//! and `bracketlint rule` show, its name, its category, the level that it
//! reports at unless the project sets another, and a summary of what it finds.
//! [Rule] lists them all.

use enumset::EnumSetType;

use crate::{rules, settings::Level};

/// How sure a rule is that what it finds is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    /// The template is wrong: its engine rejects it, or doesn't render it as
    /// it is written.
    Correctness,

    /// The template is likely wrong, though it can be right, e.g. a filter
    /// that the engine registers.
    Suspicious,

    /// The template is right, but a project may not want it to do this, e.g.
    /// output a value without escaping it.
    Restriction,
}

impl Category {
    /// Every category, in the order that the user guide lists them in.
    pub const ALL: &[Category] =
        &[Category::Correctness, Category::Suspicious, Category::Restriction];

    /// The name of the category, e.g. `correctness`.
    pub const fn name(self) -> &'static str {
        match self {
            Category::Correctness => "correctness",
            Category::Suspicious => "suspicious",
            Category::Restriction => "restriction",
        }
    }

    /// The title of the category, e.g. `Correctness`.
    pub const fn title(self) -> &'static str {
        match self {
            Category::Correctness => "Correctness",
            Category::Suspicious => "Suspicious",
            Category::Restriction => "Restriction",
        }
    }

    /// The rules of the category, in the order that they are registered in.
    pub fn rules(self) -> impl Iterator<Item = Rule> {
        Rule::ALL.iter().copied().filter(move |rule| rule.category() == self)
    }

    /// What the rules of the category find.
    pub const fn description(self) -> &'static str {
        match self {
            Category::Correctness => {
                "The rules that find what is wrong for certain: what the engine rejects, or \
                 doesn't render as it is written. They report errors, unless the project sets \
                 another level."
            }
            Category::Suspicious => {
                "The rules that find what is likely wrong, though the template can be right, \
                 e.g. a filter that the engine registers. They report warnings, unless the \
                 project sets another level."
            }
            Category::Restriction => {
                "The rules that find what can be right, but that a project may not want in its \
                 templates. They are off, unless the project sets another level."
            }
        }
    }
}

/// A rule, as [declare_rule] declares it.
#[derive(Debug)]
pub struct RuleInfo {
    /// The name of the rule, e.g. `unknown-filter`, which `bracketlint.toml`
    /// and suppression comments use, and which names its reports.
    pub name: &'static str,

    /// How sure the rule is that what it finds is wrong.
    pub category: Category,

    /// The level that the rule reports at, unless the project sets another.
    pub default_level: Level,

    /// What the rule finds, in a few words, e.g. `a filter that the template's
    /// dialect doesn't have`.
    pub summary: &'static str,

    /// The docs of the rule, in Markdown: what it does, why what it finds is
    /// wrong, an example, and what to write instead.
    pub docs: &'static str,
}

/// Declare a rule, with its docs, which take the sections that ruff's and
/// clippy's do, its name, its category, the level that it reports at unless
/// the project sets another, and a summary of what it finds, e.g.
///
/// ```ignore
/// declare_rule! {
///     /// ## What it does
///     /// Checks for ...
///     ///
///     /// ## Why is this bad?
///     /// ...
///     ///
///     /// ## Example
///     /// ```jinja
///     /// ...
///     /// ```
///     ///
///     /// Use instead:
///     /// ```jinja
///     /// ...
///     /// ```
///     pub DUPLICATE_BLOCK: "duplicate-block",
///     correctness,
///     error,
///     "two blocks with the same name in one template"
/// }
/// ```
///
/// A `restriction` rule has "Why restrict this?" rather than "Why is this
/// bad?". "Use instead" and a last "References" section can be left out.
///
/// The example is in a code block named after its dialect, which a test checks
/// the rule on: the rule reports the example, and not what to write instead,
/// which is a template, or a `toml` block with the `bracketlint.toml` to use.
macro_rules! declare_rule {
    (
        $(#[doc = $doc:literal])+
        $vis:vis $rule:ident: $name:literal,
        $category:ident,
        $level:ident,
        $summary:literal $(,)?
    ) => {
        $(#[doc = $doc])+
        $vis const $rule: $crate::registry::RuleInfo = $crate::registry::RuleInfo {
            name: $name,
            category: $crate::registry::declare_rule!(@category $category),
            default_level: $crate::registry::declare_rule!(@level $level),
            summary: $summary,
            docs: concat!($($doc, "\n"),+),
        };
    };
    (@category correctness) => { $crate::registry::Category::Correctness };
    (@category suspicious) => { $crate::registry::Category::Suspicious };
    (@category restriction) => { $crate::registry::Category::Restriction };
    (@level off) => { $crate::settings::Level::Off };
    (@level warn) => { $crate::settings::Level::Warn };
    (@level error) => { $crate::settings::Level::Error };
}

pub(crate) use declare_rule;

/// Define [Rule], with a variant for each rule that a module of
/// [crate::rules] declares.
macro_rules! register_rules {
    ($($rule:ident => $info:path),* $(,)?) => {
        /// A rule that bracketlint checks templates with. A report of what a
        /// rule finds is named after it, e.g. `warning[unknown-filter]`.
        ///
        /// A set of rules is an [enumset::EnumSet], whose `EnumSetType` also
        /// derives `Clone`, `Copy`, `PartialEq` and `Eq`.
        #[derive(Debug, Hash, PartialOrd, Ord, EnumSetType)]
        pub enum Rule {
            $(
                #[doc = concat!("The rule that [`", stringify!($info), "`] declares.")]
                $rule,
            )*
        }

        impl Rule {
            /// Every rule, in the order that the user guide lists them in,
            /// within their categories.
            pub const ALL: &[Rule] = &[$(Rule::$rule),*];

            /// The rule's declaration.
            pub const fn info(self) -> &'static RuleInfo {
                match self {
                    $(Rule::$rule => &$info,)*
                }
            }
        }
    };
}

// The rules of each category are together, in the order that the user guide
// and `bracketlint rule` list them in, which a test checks.
register_rules! {
    DuplicateBlock => rules::duplicate_block::DUPLICATE_BLOCK,
    ExtendsNotFirst => rules::extends_not_first::EXTENDS_NOT_FIRST,
    ContentOutsideBlocks => rules::content_outside_blocks::CONTENT_OUTSIDE_BLOCKS,
    UnknownTag => rules::unknown_tag::UNKNOWN_TAG,
    UnknownFilter => rules::unknown_filter::UNKNOWN_FILTER,
    ForeignTag => rules::foreign_tag::FOREIGN_TAG,
    ForeignComment => rules::foreign_comment::FOREIGN_COMMENT,
    ForeignLoopVariable => rules::foreign_loop_variable::FOREIGN_LOOP_VARIABLE,
    LaxMarkup => rules::lax_markup::LAX_MARKUP,
    IgnoredMarkup => rules::ignored_markup::IGNORED_MARKUP,
    ClauseAfterElse => rules::clause_after_else::CLAUSE_AFTER_ELSE,
    StringBlockLabel => rules::string_block_label::STRING_BLOCK_LABEL,
    UnusedVariable => rules::unused_variable::UNUSED_VARIABLE,
    UnusedMacro => rules::unused_macro::UNUSED_MACRO,
    UnusedImport => rules::unused_import::UNUSED_IMPORT,
    UnusedLoad => rules::unused_load::UNUSED_LOAD,
    DeprecatedTag => rules::deprecated_tag::DEPRECATED_TAG,
    DeprecatedFilter => rules::deprecated_filter::DEPRECATED_FILTER,
    InvalidSuppression => rules::invalid_suppression::INVALID_SUPPRESSION,
    UnescapedOutput => rules::unescaped_output::UNESCAPED_OUTPUT,
    AutoescapeOff => rules::autoescape_off::AUTOESCAPE_OFF,
}

impl Rule {
    /// The number of rules.
    pub const COUNT: usize = Rule::ALL.len();

    /// The name of the rule, e.g. `unknown-filter`.
    pub const fn name(self) -> &'static str {
        self.info().name
    }

    /// How sure the rule is that what it finds is wrong.
    pub const fn category(self) -> Category {
        self.info().category
    }

    /// The level that the rule reports at, unless the project sets another.
    pub const fn default_level(self) -> Level {
        self.info().default_level
    }

    /// The rule named `name`, if there is one.
    pub fn from_name(name: &str) -> Option<Rule> {
        Rule::ALL.iter().copied().find(|rule| rule.name() == name)
    }

    /// The index of the rule in [Rule::ALL].
    pub(crate) const fn index(self) -> usize {
        self as usize
    }

    /// The names of all the rules.
    pub fn names() -> impl Iterator<Item = &'static str> {
        Rule::ALL.iter().map(|rule| rule.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_registered_by_category() {
        let categories: Vec<_> = Rule::ALL.iter().map(|rule| rule.category()).collect();
        assert!(categories.is_sorted(), "{categories:?}");
    }

    #[test]
    fn names_are_kebab_case_and_unique() {
        let mut names: Vec<_> = Rule::names().collect();
        for name in &names {
            assert!(
                name.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'-'),
                "`{name}` isn't kebab-case"
            );
        }

        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Rule::COUNT);
    }

    #[test]
    fn rules_are_found_by_name() {
        for &rule in Rule::ALL {
            assert_eq!(Rule::from_name(rule.name()), Some(rule));
            assert_eq!(Rule::ALL[rule.index()], rule);
        }
        assert_eq!(Rule::from_name("unknown"), None);
    }

    /// A rule's declaration is a constant named after it, e.g. `UNKNOWN_TAG`
    /// for `unknown-tag`, in a module of the same name, as clippy's are.
    #[test]
    fn rules_are_declared_in_modules_of_their_names() {
        for &rule in Rule::ALL {
            let name = rule.name().replace('-', "_");
            let variant = format!("{rule:?}");
            let snake = variant.chars().fold(String::new(), |mut snake, c| {
                if c.is_uppercase() && !snake.is_empty() {
                    snake.push('_');
                }
                snake.push(c.to_ascii_lowercase());
                snake
            });
            assert_eq!(snake, name, "`{variant}` isn't named after `{}`", rule.name());
        }
    }

    /// Each rule's docs have the sections that ruff's and clippy's do, and its
    /// summary is a phrase, as clippy's are, e.g. `a filter that ...`.
    #[test]
    fn rules_have_docs() {
        for &rule in Rule::ALL {
            let RuleInfo { name, docs, summary, .. } = rule.info();
            // What a restriction finds isn't bad in itself, as in clippy.
            let why = match rule.category() {
                Category::Restriction => "## Why restrict this?",
                _ => "## Why is this bad?",
            };
            for section in ["## What it does", why, "## Example"] {
                assert!(docs.contains(section), "`{name}` has no `{section}` section");
            }
            assert!(
                summary.starts_with(char::is_lowercase) && !summary.ends_with('.'),
                "the summary of `{name}` isn't a phrase"
            );
        }
    }
}
