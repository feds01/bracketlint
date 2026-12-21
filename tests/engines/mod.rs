//! Checks that formatting a template that outputs text doesn't change what it
//! outputs, by rendering UI cases with the engine of their dialect before and
//! after they are formatted.
//!
//! A case in `tests/cases` is rendered if it has data to render it with, in a
//! `.json` file next to it: a list, of which each item is the variables for one
//! render, e.g. `[{ "media": true }, { "media": false }]` to render each branch
//! of an `{% if media %}`.
//!
//! Each [Runtime] has a directory here, with a script that renders and the
//! files that pin its engines, which are installed into `target/engines`. A
//! runtime that isn't installed is skipped, except in CI.
#![cfg(test)]

use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use bl_ast::Dialect;
use bl_fmt::FormatterOptions;
use bl_testing_internal::metadata::{ParsedMetadata, parse_test_case_metadata, strip_config_line};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::corpus;

/// A language that engines are written in.
struct Runtime {
    /// The name of its directory, here and in `target/engines`.
    name: &'static str,

    /// The dialects that its engines render.
    dialects: &'static [Dialect],

    /// What has to be installed, and the shell command that succeeds if it is.
    requires: &'static str,
    check: &'static str,

    /// The shell command that installs its engines into the directory that it
    /// runs in.
    install: &'static str,

    /// The shell command that renders.
    render: &'static str,
}

const RUNTIMES: [Runtime; 3] = [
    Runtime {
        name: "node",
        dialects: &[Dialect::Liquid, Dialect::Nunjucks],
        requires: "Node.js 16 or later, with npm",
        check: "node -e 'process.exit(parseInt(process.versions.node) < 16 ? 1 : 0)' && npm --version",
        install: "npm ci --ignore-scripts --no-audit --no-fund",
        render: "node render.mjs",
    },
    Runtime {
        name: "php",
        dialects: &[Dialect::Twig],
        requires: "PHP 8.1 or later, with Composer",
        check: "php -r 'exit(PHP_VERSION_ID < 80100 ? 1 : 0);' && composer --version",
        install: "composer install --no-interaction --no-plugins --no-scripts",
        render: "php render.php",
    },
    Runtime {
        name: "python",
        dialects: &[Dialect::Django, Dialect::Jinja],
        requires: "Python 3.12 or later",
        check: "python3 -c 'import sys, venv; sys.exit(sys.version_info < (3, 12))'",
        install: "python3 -m venv venv && venv/bin/pip install --require-hashes -r requirements.txt",
        render: "venv/bin/python render.py",
    },
];

/// A template to render with `data`.
#[derive(Serialize)]
struct Request<'a> {
    dialect: &'static str,
    template: &'a str,
    data: &'a Value,
}

/// What an engine did with a [Request].
#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Rendered {
    /// What the template outputs, with each set of options that the engine is
    /// run with.
    Outputs(Vec<String>),

    /// Why the template didn't render.
    Error(String),
}

impl Runtime {
    /// Whether what it requires is installed, which it has to be in CI.
    fn is_available(&self) -> bool {
        let check = Command::new("sh").args(["-c", self.check]).output().unwrap();
        let is_available = check.status.success();

        if !is_available {
            assert!(env::var_os("CI").is_none(), "{} isn't installed", self.requires);
            println!("skipped the engines in `{}`, which need {}", self.name, self.requires);
        }

        is_available
    }

    /// Install its engines, unless they already are, returning the directory
    /// to render in.
    fn install(&self) -> PathBuf {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = root.join("../target/engines").join(self.name);
        fs::create_dir_all(&dir).unwrap();

        let mut files: Vec<_> = fs::read_dir(root.join("engines").join(self.name))
            .unwrap()
            .map(|file| file.unwrap().path())
            .collect();
        files.sort();

        // The contents of the files are written once the engines are installed,
        // so that they are installed again when a file changes, or if the last
        // time failed half way.
        let mut contents = vec![];
        for file in files {
            fs::copy(&file, dir.join(file.file_name().unwrap())).unwrap();
            contents.extend(fs::read(file).unwrap());
        }

        let installed = dir.join(".installed");
        if fs::read(&installed).ok().as_ref() != Some(&contents) {
            self.run(self.install, &dir, &[]);
            fs::write(installed, contents).unwrap();
        }

        dir
    }

    /// Run the shell command `command` in `dir` with `input`, returning what it
    /// prints.
    fn run(&self, command: &str, dir: &Path, input: &[u8]) -> Vec<u8> {
        let mut process = Command::new("sh")
            .args(["-c", command])
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        process.stdin.take().unwrap().write_all(input).unwrap();

        let output = process.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "`{command}` failed:\n{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    }

    /// Render `requests` with its engines.
    fn render(&self, requests: &[Request]) -> Vec<Rendered> {
        let input = serde_json::to_vec(requests).unwrap();
        let output = self.run(self.render, &self.install(), &input);
        serde_json::from_slice(&output).unwrap()
    }
}

/// A case that is rendered before and after it is formatted.
struct Case {
    path: PathBuf,
    dialect: Dialect,
    before: String,
    after: String,

    /// The variables for each render.
    data: Vec<Value>,
}

impl Case {
    /// Find the cases in `dir` that have data to render them with.
    fn find_in(dir: &Path, cases: &mut Vec<Case>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                Self::find_in(&path, cases);
            } else if path.extension().is_some_and(|extension| extension == "json") {
                cases.push(Self::with_data(&path));
            }
        }
    }

    /// The case next to its data at `data`.
    fn with_data(data: &Path) -> Self {
        let extensions = Dialect::ALL.iter().filter_map(|dialect| dialect.extension());
        let path = extensions
            .chain(["html"])
            .map(|extension| data.with_extension(extension))
            .find(|path| path.is_file())
            .unwrap_or_else(|| panic!("there is no case next to `{}`", data.display()));

        let ParsedMetadata { metadata, .. } = parse_test_case_metadata(&path).unwrap();
        let dialect = metadata.dialect.or_else(|| Dialect::from_path(&path)).unwrap_or_default();

        let contents = fs::read_to_string(&path).unwrap();
        let before = strip_config_line(&contents).to_string();
        let options = FormatterOptions {
            markup: metadata.markup,
            layout: metadata.layout,
            ..Default::default()
        };
        let after = match corpus::check::format(dialect, options, &before) {
            Ok(after) => after,
            Err(outcome) => panic!("`{}` failed to format: {:?}", path.display(), outcome.error),
        };

        let data = serde_json::from_slice(&fs::read(data).unwrap())
            .unwrap_or_else(|error| panic!("couldn't read `{}`: {error}", data.display()));
        Self { path, dialect, before, after, data }
    }
}

#[test]
fn cases_render_the_same_once_formatted() {
    let mut cases = vec![];
    Case::find_in(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cases"), &mut cases);

    for runtime in RUNTIMES.iter().filter(|runtime| runtime.is_available()) {
        let renders: Vec<(&Case, &Value)> = cases
            .iter()
            .filter(|case| runtime.dialects.contains(&case.dialect))
            .flat_map(|case| case.data.iter().map(move |data| (case, data)))
            .collect();
        assert!(!renders.is_empty(), "no case has data for the engines in `{}`", runtime.name);

        // Each case is rendered before it is formatted, and then after.
        let requests: Vec<_> = renders
            .iter()
            .flat_map(|(case, data)| {
                let dialect = case.dialect.name();
                [&case.before, &case.after].map(|template| Request { dialect, template, data })
            })
            .collect();

        for ((case, data), rendered) in renders.iter().zip(runtime.render(&requests).chunks(2)) {
            let (path, [before, after]) = (case.path.display(), rendered) else { unreachable!() };

            if let Rendered::Error(error) = before {
                panic!("`{path}` doesn't render with {data}: {error}");
            }
            pretty_assertions::assert_eq!(
                before,
                after,
                "\nformatting `{path}` changes what it outputs with {data}\n"
            );
        }
    }
}
