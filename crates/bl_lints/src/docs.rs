//! The docs of the rules, from their declarations: the page of the user guide
//! on them, `docs/src/rules.md`, and what `bracketlint rule` prints.

use std::fmt::Write;

use crate::registry::{Category, Rule};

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
    let mut page = String::from(INTRO);

    page.push_str("\n| Rule | Category | Default level | What it finds |\n");
    page.push_str("| --- | --- | --- | --- |\n");
    for &category in Category::ALL {
        for rule in rules_of(category) {
            let (name, level) = (rule.name(), rule.default_level().name());
            let summary = rule.info().summary;
            let category = category.name();
            writeln!(page, "| [`{name}`](#{name}) | {category} | {level} | {summary} |").unwrap();
        }
    }

    for &category in Category::ALL {
        let title = capitalised(category.name());
        write!(page, "\n## {title}\n\n{}\n", category.description()).unwrap();

        for rule in rules_of(category) {
            write!(page, "\n### `{}`\n\n{}\n\n", rule.name(), about(rule)).unwrap();
            page.push_str(&docs(rule, 2));
        }
    }

    page
}

/// The docs of `rule`, as `bracketlint rule` prints them.
pub fn explain(rule: Rule) -> String {
    format!("# {}\n\n{}\n\n{}", rule.name(), about(rule), docs(rule, 0))
}

/// The rules of `category`, in the order that they are declared in.
fn rules_of(category: Category) -> impl Iterator<Item = Rule> {
    Rule::ALL.iter().copied().filter(move |rule| rule.category() == category)
}

/// What `rule` finds, its category, and its default level, e.g. `Two blocks
/// with the same name in one template. Correctness, an error by default.`
fn about(rule: Rule) -> String {
    let level = match rule.default_level().name() {
        "error" => "an error",
        "warn" => "a warning",
        _ => "off",
    };
    let category = capitalised(rule.category().name());
    format!("{}.\n\n{category}, {level} by default.", capitalised(rule.info().summary))
}

/// The docs of `rule`, without the space after each `///`, and with each of
/// their headings `levels` levels deeper, so that they fit under the heading
/// of the rule.
fn docs(rule: Rule, levels: usize) -> String {
    let deeper = "#".repeat(levels);
    let mut in_code = false;
    let mut docs = String::new();

    for line in rule.info().docs.lines() {
        let line = line.strip_prefix(' ').unwrap_or(line);
        if line.starts_with("```") {
            in_code = !in_code;
        }
        if !in_code && line.starts_with('#') {
            docs.push_str(&deeper);
        }
        docs.push_str(line);
        docs.push('\n');
    }

    docs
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
             Correctness, an error by default.\n\n## What it does\n"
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
