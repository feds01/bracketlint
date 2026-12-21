//! Implementation of the `rule` command, which prints the docs of a rule, or
//! lists the rules.

use bl_lints::{Rule, docs};

/// Print the docs of `rule`, or list the rules if there is none.
pub fn rule(rule: Option<Rule>) {
    if let Some(rule) = rule {
        print!("{}", docs::explain(rule));
        return;
    }

    // A line for each rule, with its category, its default level, and what it
    // finds, in columns.
    let width = Rule::names().map(str::len).max().unwrap_or_default();
    for &rule in Rule::ALL {
        let (category, level) = (rule.category().name(), rule.default_level().name());
        let summary = rule.info().summary;
        println!("{:width$}  {category:11}  {level:5}  {summary}", rule.name());
    }
}
