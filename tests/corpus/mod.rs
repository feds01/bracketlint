//! Checks bracketlint against real-world templates in each dialect.
//!
//! The templates come from the sources in `sources.toml` (see [source]), and
//! each is parsed and formatted as `bracketlint check` and `bracketlint fmt`
//! would (see [check]).
//!
//! `baselines/` records how every template of each source does. Like the
//! snapshots of the UI tests, the test fails if they differ from how the
//! templates do now, and `just update-snapshots` records them again, so that
//! support for each dialect only grows. The test prints a report of how each
//! dialect and source does (see [report]), which `just corpus` shows.
//!
//! With `CORPUS_COMPARE_WITH` set to a directory of baselines, such as those
//! of `main`, the test also writes how the templates do compared with them to
//! `target/corpus/comparison.md` (see [compare]). CI comments on each pull
//! request with it, and `just corpus compare` shows it.
#![cfg(test)]

pub(crate) mod check;
mod compare;
mod report;
mod source;

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use bl_fmt::FormatterOptions;
use bl_workspace::config::{Layout, Markup};
use check::CheckedSource;
use source::Source;

use crate::assert_snapshot;

/// The directory of the corpus, `tests/corpus`.
fn corpus_dir() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/corpus"))
}

/// The directory that the corpus downloads its sources into, and writes the
/// comparison to, `target/corpus`.
fn target_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/corpus")
}

#[test]
fn corpus() {
    let sources = Source::read_all();
    let results: Vec<_> = sources.iter().map(CheckedSource::new).collect();
    println!("{}", report::render(&results));

    if let Some(base) = env::var_os("CORPUS_COMPARE_WITH") {
        let comparison = compare::render(&results, Path::new(&base));
        fs::create_dir_all(target_dir()).unwrap();
        fs::write(target_dir().join("comparison.md"), comparison).unwrap();
    }

    for checked in &results {
        let path = corpus_dir().join("baselines").join(format!("{}.txt", checked.source.name));
        assert_snapshot(&path, &checked.baseline()).unwrap();
    }
}

/// Formatting a template that outputs text, see [Markup::Text], keeps all of
/// its source between its tags, which is output as it is written, and changes
/// its tags only by their whitespace. The real-world templates are HTML, but
/// they hold each kind of tag that a template that outputs text can.
#[test]
fn text_is_kept_between_tags() {
    let options = FormatterOptions { markup: Markup::Text, ..Default::default() };
    for_each_formatted(options, |path, contents, formatted| {
        assert_eq!(check::between_tags(contents), check::between_tags(formatted), "{path}");
        assert_eq!(check::tags(contents), check::tags(formatted), "{path}");
    });
}

/// Putting the tags of blocks on lines of their own, see [Layout::Blocks],
/// changes nothing that a template outputs between its tags, and changes its
/// tags only by their whitespace and the markers next to their delimiters.
#[test]
fn text_is_output_the_same_in_blocks() {
    let tags = |text: &str| -> Vec<String> {
        let unmarked = |tag: String| tag[2..tag.len() - 2].trim_matches(['-', '~', '+']).into();
        check::tags(text).into_iter().map(unmarked).collect()
    };

    let options =
        FormatterOptions { markup: Markup::Text, layout: Layout::Blocks, ..Default::default() };
    for_each_formatted(options, |path, contents, formatted| {
        let (before, after) =
            (check::output_between_tags(contents), check::output_between_tags(formatted));
        assert_eq!(before, after, "{path}");
        assert_eq!(tags(contents), tags(formatted), "{path}");
    });
}

/// Run `check` on the path and the contents of each template, and on what it is
/// formatted to with `options`, which has to format the same way again. A
/// template that doesn't parse is left out.
fn for_each_formatted(options: FormatterOptions, check: impl Fn(&str, &str, &str)) {
    for source in Source::read_all() {
        for template in source.templates() {
            let format = |contents: &str| check::format(source.dialect, options, contents);
            let Ok(formatted) = format(&template.contents) else {
                continue;
            };

            let path = &template.path;
            check(path, &template.contents, &formatted);
            assert_eq!(format(&formatted).ok().as_ref(), Some(&formatted), "{path}");
        }
    }
}
