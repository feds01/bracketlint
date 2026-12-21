//! Library definition of the `bracketlint` crate.

pub mod cli;
pub mod commands;
mod crash;
pub(crate) mod version;

use std::{
    io::{self, IsTerminal, Write},
    panic,
    path::{Path, PathBuf},
    process::ExitCode,
};

use anyhow::{Ok, Result};
use bl_lints::settings::FixMode;
use bl_reporting::{Reporter, Reports, pluralise};
use bl_utils::{logging::ToolLogger, stream::CompilerOutputStream, stream_writeln};
use bl_workspace::{Workspace, WorkspaceBuilder, config::ProjectConfig, settings::Settings};
use cli::{CheckCommand, FormatCommand};
use commands::fmt::FormatResults;
use crash::crash_handler;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ExitStatus {
    /// Linting was successful and there were no linting errors or warnings.
    Success,
    /// Linting was successful and there were linting warnings, but no errors.
    /// A warning doesn't fail the run, unless `--deny-warnings` is passed.
    Warnings,
    /// Linting was successful but there were linting errors, or `fmt --check`
    /// or `fmt --diff` found templates that formatting would change.
    Failure,
    /// Linting failed, as bracketlint crashed or couldn't run.
    Error,
}

impl ExitStatus {
    /// The status when warnings fail the run, as `--deny-warnings` asks.
    fn deny_warnings(self) -> Self {
        match self {
            ExitStatus::Warnings => ExitStatus::Failure,
            status => status,
        }
    }

    /// The status when `fmt --check` or `fmt --diff` finds templates that
    /// formatting would change, which fail the run as errors do.
    fn would_reformat(self) -> Self {
        match self {
            ExitStatus::Error => ExitStatus::Error,
            _ => ExitStatus::Failure,
        }
    }
}

impl From<ExitStatus> for ExitCode {
    fn from(status: ExitStatus) -> Self {
        match status {
            ExitStatus::Success | ExitStatus::Warnings => ExitCode::from(0),
            ExitStatus::Failure => ExitCode::from(1),
            ExitStatus::Error => ExitCode::from(2),
        }
    }
}

pub static LOGGER: ToolLogger = ToolLogger::new();

/// Handler function which will delegate functionality to the appropriate
/// command.
pub fn run(cli::Cli { command, verbose }: cli::Cli) -> Result<ExitStatus> {
    // Initial grunt work, panic handler and logger setup...
    panic::set_hook(Box::new(crash_handler));

    log::set_logger(&LOGGER).unwrap_or_else(|_| panic!("couldn't initiate logger"));

    // Logs go to `stderr`, so that `stdout` only has what the command outputs,
    // e.g. `bracketlint fmt --diff > changes.diff`. The info logs are the tree
    // that `--dump-ast` asks for, and the count of errors and warnings, so
    // only debug logs, such as timings, wait for `--verbose`.
    LOGGER.error_stream.set(CompilerOutputStream::stderr()).unwrap();
    LOGGER.set_colours(stderr_colours());
    log::set_max_level(if verbose { log::LevelFilter::Debug } else { log::LevelFilter::Info });

    // We also need to create a global-config

    match command {
        cli::Command::Check(args) => check(args),
        cli::Command::Fmt(args) => fmt(args),
        cli::Command::Rule(args) => {
            commands::rule::rule(args.rule);
            Ok(ExitStatus::Success)
        }
        cli::Command::Version => version(),
    }
}

/// Returns the default set of files if none are provided, otherwise returns
/// `None`.
fn resolve_default_files(files: Vec<PathBuf>, is_stdin: bool) -> Vec<PathBuf> {
    if files.is_empty() {
        if is_stdin {
            vec![Path::new("-").to_path_buf()]
        } else {
            vec![Path::new(".").to_path_buf()]
        }
    } else {
        files
    }
}

pub fn check(args: CheckCommand) -> Result<ExitStatus> {
    let CheckCommand { files, dump_ast, shared } = args;
    let files = resolve_default_files(files, false); // @@Todo: add stdin support.

    // No rule fixes what it finds yet, so there are no fixes to apply.
    let settings =
        Settings::new(shared.respect_gitignore(), FixMode::default(), dump_ast, shared.dialect)
            .with_project(project_config()?);
    let mut workspace = build_workspace(settings);

    let messages = commands::check::check(&files, &mut workspace)?;
    let status = consume_diagnostics(&workspace, messages)?;
    Ok(if shared.deny_warnings { status.deny_warnings() } else { status })
}

fn fmt(args: FormatCommand) -> Result<ExitStatus> {
    let FormatCommand { files, check, diff, shared } = args;
    let files = resolve_default_files(files, false); // @@Todo: add stdin support.

    // The formatted templates are written back to their files, unless `--check`
    // or `--diff` asks to only show which of them would change, or how.
    let fix_mode = if check {
        FixMode::Check
    } else if diff {
        FixMode::Diff
    } else {
        FixMode::Apply
    };

    let settings = Settings::new(shared.respect_gitignore(), fix_mode, false, shared.dialect)
        .with_project(project_config()?);
    let mut workspace = build_workspace(settings);

    let FormatResults { reports, counts } = commands::fmt::fmt(&files, &mut workspace)?;
    let status = consume_diagnostics(&workspace, reports)?;

    if let Some(summary) = counts.summary(fix_mode) {
        stream_writeln!(workspace.error_stream(), "{summary}");
    }

    let status = if shared.deny_warnings { status.deny_warnings() } else { status };

    // A template that `--check` or `--diff` finds isn't formatted fails the
    // run, so that CI can require that templates are formatted.
    let would_reformat = counts.changed != 0 && matches!(fix_mode, FixMode::Check | FixMode::Diff);
    Ok(if would_reformat { status.would_reformat() } else { status })
}

/// Whether what goes to `stderr`, i.e. diagnostics and logs, is coloured: on a
/// terminal, unless `NO_COLOR` asks for none, but not in a file or a pipe, e.g.
/// a CI log.
fn stderr_colours() -> bool {
    let no_colour = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
    io::stderr().is_terminal() && !no_colour
}

/// A workspace with the given `settings`, which writes to `stdout` and
/// `stderr`.
fn build_workspace(settings: Settings) -> Workspace {
    WorkspaceBuilder::new()
        .with_settings(settings)
        .with_stdout(CompilerOutputStream::stdout())
        .with_stderr(CompilerOutputStream::stderr())
        .build()
}

/// The settings in the project's `bracketlint.toml`, the first in the current
/// directory or any of its parents, if there is one.
fn project_config() -> Result<ProjectConfig> {
    let (config, path) = ProjectConfig::discover(&std::env::current_dir()?)?;
    if let Some(path) = path {
        log::debug!("read the project settings in `{}`", path.display());
    }

    Ok(config)
}

fn version() -> Result<ExitStatus> {
    commands::version::version()?;
    Ok(ExitStatus::Success)
}

/// Emit diagnostics to the error stream with the applied settings.
fn consume_diagnostics(workspace: &Workspace, diagnostics: Reports) -> Result<ExitStatus> {
    let mut err_count = 0;
    let mut warn_count = 0;
    let mut stderr = workspace.error_stream();

    for diagnostic in diagnostics.iter() {
        if diagnostic.is_error() {
            err_count += 1;
        }

        if diagnostic.is_warning() {
            warn_count += 1;
        }
    }

    if !diagnostics.is_empty() {
        let mut reporter = Reporter::new(workspace, diagnostics);
        stream_writeln!(stderr, "{}", reporter.with_colours(stderr_colours()));
    }

    // ##Hack: to prevent the compiler from printing this message when the pipeline
    // when it was instructed to terminate before all of the stages. For example, if
    // the compiler is just checking the source, then it will terminate early.
    if err_count != 0 || warn_count != 0 {
        log::info!(
            "bracketlint terminated with {err_count} error{}, and {warn_count} warning{}",
            pluralise!(err_count),
            pluralise!(warn_count)
        );
    }

    // A warning points out something that is likely wrong, such as another
    // dialect's syntax, but doesn't stop a template from being checked or
    // formatted, so only errors fail the run, unless `--deny-warnings` is
    // passed.
    if err_count != 0 {
        Ok(ExitStatus::Failure)
    } else if warn_count != 0 {
        Ok(ExitStatus::Warnings)
    } else {
        Ok(ExitStatus::Success)
    }
}

#[cfg(test)]
mod test_super {
    use super::*;

    #[test]
    fn test_deny_warnings() {
        assert_eq!(ExitStatus::Warnings.deny_warnings(), ExitStatus::Failure);
        assert_eq!(ExitStatus::Success.deny_warnings(), ExitStatus::Success);
        assert_eq!(ExitStatus::Failure.deny_warnings(), ExitStatus::Failure);
    }

    #[test]
    fn test_would_reformat() {
        assert_eq!(ExitStatus::Success.would_reformat(), ExitStatus::Failure);
        assert_eq!(ExitStatus::Warnings.would_reformat(), ExitStatus::Failure);
        assert_eq!(ExitStatus::Failure.would_reformat(), ExitStatus::Failure);
        assert_eq!(ExitStatus::Error.would_reformat(), ExitStatus::Error);
    }
}
