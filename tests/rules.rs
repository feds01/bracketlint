//! The docs of the rules: the pages of the user guide on them are up to date,
//! and each rule reports its example, and not what its docs say to write
//! instead.
#![cfg(test)]

use std::{
    fs,
    path::{Path, PathBuf},
};

use bl_arena::Arena;
use bl_ast::Dialect;
use bl_lints::{Rule, docs, settings::Level};
use bl_parse::{ParseQuery, ParseQueryResult, parse_source};
use bl_workspace::{
    WorkspaceMembers,
    config::ProjectConfig,
    settings::{DialectSource, Settings},
};

use crate::assert_snapshot;

/// The user guide has a page that lists the rules, a page for each, which
/// `SUMMARY.md` puts in the sidebar, in order, and none for a rule that no
/// longer exists.
#[test]
fn rules_guide_is_up_to_date() {
    let guide = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/src");
    assert_snapshot(&guide.join("rules.md"), &docs::index()).unwrap();

    let pages = guide.join("rules");
    fs::create_dir_all(&pages).unwrap();
    for &rule in Rule::ALL {
        let path = pages.join(format!("{}.md", rule.name()));
        assert_snapshot(&path, &docs::page(rule)).unwrap();
    }
    for page in fs::read_dir(&pages).unwrap() {
        let path = page.unwrap().path();
        let name = path.file_stem().unwrap().to_str().unwrap();
        assert!(Rule::from_name(name).is_some(), "`{}` has no rule, remove it", path.display());
    }

    let summary = fs::read_to_string(guide.join("SUMMARY.md")).unwrap();
    let listed: Vec<_> = summary.lines().filter(|line| line.contains("](rules/")).collect();
    let expected: Vec<_> =
        Rule::names().map(|name| format!("  - [{name}](rules/{name}.md)")).collect();
    assert_eq!(listed, expected, "`SUMMARY.md` doesn't list the page of each rule");
}

#[test]
fn rules_report_their_examples() {
    for &rule in Rule::ALL {
        let name = rule.name();
        let docs: Vec<_> = rule.info().docs.lines().map(|line| line.trim_start()).collect();
        let example = code_after(&docs, |line| line == "## Example")
            .unwrap_or_else(|| panic!("`{name}` has no example"));
        let instead = code_after(&docs, |line| line.starts_with("Use instead"));

        let dialect = dialect_of(&example.0).unwrap_or_else(|| {
            panic!("the example of `{name}` isn't in a dialect's code block: `{}`", example.0)
        });
        // A rule that is off by default is turned on, as a project would.
        let mut settings = Settings::default();
        if rule.default_level() == Level::Off {
            settings.linter_settings.rules.set(rule, Level::Warn);
        }
        assert!(
            reports(rule, dialect, &example.1, &settings),
            "`{name}` doesn't report its example:\n{}",
            example.1
        );

        // What to write instead is a template in the example's dialect, or the
        // settings of a `bracketlint.toml`, with which the example isn't
        // reported.
        let Some((language, code)) = instead else {
            continue;
        };
        let (template, settings) = match language.as_str() {
            "toml" => {
                let config = ProjectConfig::parse(&code).unwrap();
                (example.1.clone(), Settings::default().with_project(config))
            }
            _ => {
                assert_eq!(dialect_of(&language), Some(dialect), "`{name}`'s code blocks differ");
                (code, settings)
            }
        };
        assert!(
            !reports(rule, dialect, &template, &settings),
            "`{name}` reports what its docs say to write instead:\n{template}"
        );
    }
}

/// The language and the lines of the first code block after the first line of
/// `docs` that `start` matches.
fn code_after(docs: &[&str], start: impl Fn(&str) -> bool) -> Option<(String, String)> {
    let mut lines = docs.iter().skip_while(|line| !start(line)).skip(1);
    let language = lines.find_map(|line| line.strip_prefix("```"))?;
    let code = lines.take_while(|line| !line.starts_with("```"));
    Some((language.to_string(), code.map(|line| format!("{line}\n")).collect()))
}

/// The dialect that a code block's language names, e.g. `jinja`.
fn dialect_of(language: &str) -> Option<Dialect> {
    Dialect::ALL.iter().copied().find(|dialect| dialect.name() == language)
}

/// Whether `rule` reports `template`, in `dialect`, with `settings`.
fn reports(rule: Rule, dialect: Dialect, template: &str, settings: &Settings) -> bool {
    let mut members = WorkspaceMembers::new();
    let path = PathBuf::from("template");
    let id = members.reserve_member(path, template.to_string(), dialect, DialectSource::Flag);

    let arena = Arena::new();
    let query = ParseQuery::new(id, members.member(id))
        .with_dialect_config(settings.parser_settings.dialect_config(dialect))
        .with_rules(&settings.linter_settings.rules)
        .linted();
    let ParseQueryResult { diagnostics, .. } = parse_source(query, &arena);

    diagnostics.iter().any(|report| report.error_code.as_deref() == Some(rule.name()))
}
