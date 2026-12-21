//! The docs of the rules, from their declarations: the pages of the user guide
//! on them, `docs/src/rules.md` and those in `docs/src/rules`, and what
//! `bracketlint rule` prints.

use std::fmt::{self, Display, Formatter};

use crate::registry::{Category, Rule, RuleInfo};

/// The comment on each page that is generated.
const GENERATED: &str = "<!-- This page is generated from the rules' declarations, in \
                         `crates/bl_lints/src/rules`. Re-generate it with `just \
                         update-snapshots`. -->";

/// The start of the page of the user guide that lists the rules.
const INTRO: &str = "\
`bracketlint check` checks templates with these rules. Each report names the
rule that it is of, e.g. `warning[unknown-filter]`. A rule reports at its
default level, unless the project sets another in the
[`[rules]`](configuration.md#rules) of its `bracketlint.toml`, or a
[suppression comment](checking.md#suppression-comments) in the template turns
it off where it is. `bracketlint rule <name>` prints the docs of a rule.

The rules are in categories, by how sure they are that what they find is
wrong. Those that restrict what a template can do are off by default.
";

/// The page of the user guide that lists the rules, `docs/src/rules.md`, with a
/// table of those of each category, which link to their pages.
pub fn index() -> String {
    Index.to_string()
}

/// The page of the user guide on `rule`, `docs/src/rules/<name>.md`.
pub fn page(rule: Rule) -> String {
    format!("{GENERATED}\n\n{}", explain(rule))
}

/// The docs of `rule`, as `bracketlint rule` prints them.
pub fn explain(rule: Rule) -> String {
    RuleDocs(rule).to_string()
}

struct Index;

impl Display for Index {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "# Rules\n\n{GENERATED}\n\n{INTRO}")?;

        for &category in Category::ALL {
            write!(f, "\n## {}\n\n{}\n", category.title(), category.description())?;
            writeln!(f, "\n| Rule | Default level | What it finds |")?;
            writeln!(f, "| --- | --- | --- |")?;
            for rule in category.rules() {
                let RuleInfo { name, default_level, summary, .. } = rule.info();
                writeln!(
                    f,
                    "| [`{name}`](rules/{name}.md) | {} | {summary} |",
                    default_level.name()
                )?;
            }
        }

        Ok(())
    }
}

/// The docs of a rule: its name, what it finds, its category and default level,
/// and then the docs that it is declared with.
struct RuleDocs(Rule);

impl Display for RuleDocs {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        let RuleInfo { name, category, default_level, summary, docs } = self.0.info();
        writeln!(f, "# {name}\n\n{}.\n", capitalised(summary))?;
        writeln!(f, "Category: {}. Default level: `{}`.\n", category.name(), default_level.name())?;

        // Each line of the docs is a `///` comment, after its space.
        docs.lines().try_for_each(|line| writeln!(f, "{}", line.strip_prefix(' ').unwrap_or(line)))
    }
}

/// `text` with its first letter in upper case.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_explained_with_their_docs() {
        let explained = explain(Rule::DuplicateBlock);
        assert!(explained.starts_with(
            "# duplicate-block\n\nTwo blocks with the same name in one template.\n\n\
             Category: correctness. Default level: `error`.\n\n## What it does\n"
        ));
        assert!(explained.contains("\n{% block content %}{% endblock %}\n"));
    }

    #[test]
    fn the_index_lists_each_rule_under_its_category() {
        let index = index();
        let at = |text: &str| index.find(text).unwrap();
        assert!(at("\n## Correctness\n") < at("](rules/duplicate-block.md)"));
        assert!(at("](rules/duplicate-block.md)") < at("\n## Suspicious\n"));
        assert!(at("\n## Suspicious\n") < at("](rules/unknown-filter.md)"));
    }
}
