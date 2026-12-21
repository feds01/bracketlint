//! The docs of the rules, from their declarations: the page of the user guide
//! on them, `docs/src/rules.md`, and what `bracketlint rule` prints.

use std::fmt::{self, Display, Formatter};

use crate::registry::{Category, Rule, RuleInfo};

/// The start of the page of the user guide on the rules.
const INTRO: &str = "\
# Rules

<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

`bracketlint check` checks templates with these rules. Each report names the
rule that it is of, e.g. `warning[unknown-filter]`. A rule reports at its
default level, unless the project sets another in the
[`[rules]`](configuration.md#rules) of its `bracketlint.toml`, or a
[suppression comment](checking.md#suppression-comments) in the template turns
it off where it is. `bracketlint rule <name>` prints the docs of a rule.

The rules are in categories, by how sure they are that what they find is
wrong.
";

/// The page of the user guide on the rules, `docs/src/rules.md`: a table of
/// the rules, and then the docs of each, by category.
pub fn guide() -> String {
    Guide.to_string()
}

/// The docs of `rule`, as `bracketlint rule` prints them.
pub fn explain(rule: Rule) -> String {
    format!("# {}\n\n{}", rule.name(), RuleDocs { rule, depth: 0 })
}

/// The page of the user guide on the rules.
struct Guide;

impl Display for Guide {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        f.write_str(INTRO)?;

        // The rules are registered by category, so the table lists them in the
        // order of the sections below it.
        writeln!(f, "\n| Rule | Category | Default level | What it finds |")?;
        writeln!(f, "| --- | --- | --- | --- |")?;
        for rule in Rule::ALL {
            let RuleInfo { name, category, default_level, summary, .. } = rule.info();
            let (category, level) = (category.name(), default_level.name());
            writeln!(f, "| [`{name}`](#{name}) | {category} | {level} | {summary} |")?;
        }

        for &category in Category::ALL {
            write!(f, "\n## {}\n\n{}\n", category.title(), category.description())?;
            for rule in category.rules() {
                write!(f, "\n### `{}`\n\n{}", rule.name(), RuleDocs { rule, depth: 2 })?;
            }
        }

        Ok(())
    }
}

/// What a rule finds, its category and default level, and then its docs, with
/// their headings `depth` levels deeper, so that they fit under the heading of
/// the rule.
struct RuleDocs {
    rule: Rule,
    depth: usize,
}

impl Display for RuleDocs {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        let RuleInfo { category, default_level, summary, docs, .. } = self.rule.info();
        writeln!(f, "{}.\n", capitalised(summary))?;
        writeln!(f, "Category: {}. Default level: `{}`.\n", category.name(), default_level.name())?;

        let deeper = "#".repeat(self.depth);
        let mut in_code = false;
        for line in docs.lines() {
            // Each line of the docs is a `///` comment, after its space.
            let line = line.strip_prefix(' ').unwrap_or(line);
            in_code ^= line.starts_with("```");
            let deeper = if !in_code && line.starts_with('#') { deeper.as_str() } else { "" };
            writeln!(f, "{deeper}{line}")?;
        }

        Ok(())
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
    }

    #[test]
    fn the_guide_has_each_rule_under_its_category() {
        let guide = guide();
        let correctness = guide.find("\n## Correctness\n").unwrap();
        let suspicious = guide.find("\n## Suspicious\n").unwrap();
        let duplicate = guide.find("\n### `duplicate-block`\n").unwrap();
        let unknown = guide.find("\n### `unknown-filter`\n").unwrap();
        assert!(correctness < duplicate && duplicate < suspicious && suspicious < unknown);

        // The sections of a rule's docs are under its heading, and the lines
        // of its examples are kept as they are written.
        assert!(guide.contains("\n#### What it does\n"));
        assert!(guide.contains("\n{% block content %}{% endblock %}\n"));
    }
}
