//! Defines all of the settings that a [super::Workspace] can hold.

use std::{
    ops::Deref,
    path::{Path, PathBuf},
    str::FromStr,
};

use anyhow::Result;
use bl_ast::Dialect;
use bl_lints::settings::{FixMode, RuleLevels};
use globset::{Glob, GlobSet, GlobSetBuilder};

use crate::config::{DialectConfig, Layout, Markup, ProjectConfig};

#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord)]
pub enum FilePattern {
    Builtin(&'static str),
    User(String, PathBuf),
}

impl FilePattern {
    pub fn add_to(self, builder: &mut GlobSetBuilder) -> Result<()> {
        match self {
            FilePattern::Builtin(pattern) => {
                builder.add(Glob::from_str(pattern)?);
            }
            FilePattern::User(pattern, absolute) => {
                // Add the absolute path.
                builder.add(Glob::new(&absolute.to_string_lossy())?);

                // Add basename path.
                if !pattern.contains(std::path::MAIN_SEPARATOR) {
                    builder.add(Glob::new(&pattern)?);
                }
            }
        }
        Ok(())
    }
}

pub(crate) static EXCLUDE: &[FilePattern] = &[
    FilePattern::Builtin(".bzr"),
    FilePattern::Builtin(".direnv"),
    FilePattern::Builtin(".eggs"),
    FilePattern::Builtin(".git"),
    FilePattern::Builtin(".git-rewrite"),
    FilePattern::Builtin(".hg"),
    FilePattern::Builtin(".ipynb_checkpoints"),
    FilePattern::Builtin(".mypy_cache"),
    FilePattern::Builtin(".nox"),
    FilePattern::Builtin(".pants.d"),
    FilePattern::Builtin(".pyenv"),
    FilePattern::Builtin(".pytest_cache"),
    FilePattern::Builtin(".pytype"),
    FilePattern::Builtin(".ruff_cache"),
    FilePattern::Builtin(".svn"),
    FilePattern::Builtin(".tox"),
    FilePattern::Builtin(".venv"),
    FilePattern::Builtin(".vscode"),
    FilePattern::Builtin("__pypackages__"),
    FilePattern::Builtin("_build"),
    FilePattern::Builtin("buck-out"),
    FilePattern::Builtin("dist"),
    FilePattern::Builtin("node_modules"),
    FilePattern::Builtin("site-packages"),
    FilePattern::Builtin("venv"),
];

pub(crate) static INCLUDE: &[FilePattern] = &[
    FilePattern::Builtin("*.html"),
    FilePattern::Builtin("*.jinja"),
    FilePattern::Builtin("*.liquid"),
    FilePattern::Builtin("*.njk"),
    FilePattern::Builtin("*.twig"),
];

#[derive(Debug, Clone, Default)]
pub struct FilePatternSet {
    /// The actual set of globs that are used to match files.
    set: GlobSet,

    _set_internals: Vec<FilePattern>,
}

impl FilePatternSet {
    pub fn try_from_iter<I>(patterns: I) -> Result<Self, anyhow::Error>
    where
        I: IntoIterator<Item = FilePattern>,
    {
        let mut builder = GlobSetBuilder::new();

        let mut _set_internals = vec![];

        for pattern in patterns {
            _set_internals.push(pattern.clone());
            pattern.add_to(&mut builder)?;
        }

        let set = builder.build()?;

        Ok(FilePatternSet { set, _set_internals })
    }
}

impl Deref for FilePatternSet {
    type Target = GlobSet;

    fn deref(&self) -> &Self::Target {
        &self.set
    }
}

/// The settings for the file resolver.
#[derive(Default)]
pub struct FileResolverSettings {
    /// Files that are explicitly included in the [super::Workspace].
    pub include: FilePatternSet,

    /// Files that are explicitly excluded from the [super::Workspace].
    pub exclude: FilePatternSet,

    /// Any user extensions to the exclusion patterns.
    pub user_exclude: FilePatternSet,

    /// Whether to enforce file exclusions.
    pub force_exclude: bool,
}

impl FileResolverSettings {
    pub fn new() -> Self {
        FileResolverSettings {
            include: FilePatternSet::try_from_iter(INCLUDE.iter().cloned()).unwrap(),
            exclude: FilePatternSet::try_from_iter(EXCLUDE.iter().cloned()).unwrap(),
            user_exclude: FilePatternSet::default(),
            force_exclude: false,
        }
    }
}

pub struct LinterSettings {
    pub fix_mode: FixMode,

    /// The level of each rule, which the project's `bracketlint.toml` sets
    /// under `[rules]`.
    pub rules: RuleLevels,
}

pub struct ParserSettings {
    pub dump_ast: bool,

    /// The dialect to parse every file in, instead of picking one from each
    /// file's extension.
    pub dialect: Option<Dialect>,

    /// The dialect that the project's `bracketlint.toml` sets for the files
    /// whose extension doesn't name one.
    pub project_dialect: Option<Dialect>,

    /// The settings that the project's `bracketlint.toml` gives each dialect,
    /// with their names sorted, see [ParserSettings::dialect_config] for which
    /// is which.
    pub dialect_configs: [DialectConfig; Dialect::ALL.len()],
}

impl ParserSettings {
    /// The settings that the project gives the templates of `dialect`, such
    /// as the tags and filters that they have besides the dialect's own.
    pub fn dialect_config(&self, dialect: Dialect) -> &DialectConfig {
        let [django, jinja, liquid, nunjucks, twig] = &self.dialect_configs;
        match dialect {
            Dialect::Django => django,
            Dialect::Jinja => jinja,
            Dialect::Liquid => liquid,
            Dialect::Nunjucks => nunjucks,
            Dialect::Twig => twig,
        }
    }

    /// The dialect to parse the file at `path` in, and how it is picked.
    pub fn dialect_for(&self, path: &Path) -> (Dialect, DialectSource) {
        if let Some(dialect) = self.dialect {
            return (dialect, DialectSource::Flag);
        }

        match (Dialect::from_path(path), self.project_dialect) {
            (Some(dialect), _) => (dialect, DialectSource::Extension),
            (None, Some(dialect)) => (dialect, DialectSource::Project),
            (None, None) => (Dialect::default(), DialectSource::Default),
        }
    }
}

/// How the dialect of a file is picked, see [ParserSettings::dialect_for].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialectSource {
    /// `--dialect` names it.
    Flag,

    /// The file's extension identifies it, see [Dialect::from_path].
    Extension,

    /// The project's `bracketlint.toml` sets it for files whose extension
    /// doesn't name one.
    Project,

    /// Nothing names it, so it is the default, Django.
    Default,
}

pub struct Settings {
    pub respect_gitignore: bool,

    /// Settings to do with file exclusions/inclusions.
    pub file_resolver: FileResolverSettings,

    /// Settings to do with the parser.
    pub parser_settings: ParserSettings,

    /// Settings to do with the linter.
    pub linter_settings: LinterSettings,

    /// What the templates output, which decides what the formatter can change
    /// between their tags.
    pub markup: Markup,

    /// Where the formatter puts the tags of the blocks in templates that output
    /// text.
    pub layout: Layout,
}

impl Settings {
    pub fn new(
        respect_gitignore: bool,
        fix_mode: FixMode,
        dump_ast: bool,
        dialect: Option<Dialect>,
    ) -> Self {
        Settings {
            respect_gitignore,
            parser_settings: ParserSettings {
                dump_ast,
                dialect,
                project_dialect: None,
                dialect_configs: Default::default(),
            },
            file_resolver: FileResolverSettings::new(),
            linter_settings: LinterSettings { fix_mode, rules: RuleLevels::default() },
            markup: Markup::default(),
            layout: Layout::default(),
        }
    }

    /// The settings, with those that the project's `bracketlint.toml` sets.
    pub fn with_project(mut self, project: ProjectConfig) -> Self {
        let ProjectConfig { dialect, markup, layout, django, jinja, liquid, nunjucks, twig, rules } =
            project;
        self.parser_settings.project_dialect = dialect;
        let configs = [django, jinja, liquid, nunjucks, twig];
        self.parser_settings.dialect_configs = configs.map(DialectConfig::sorted);
        self.markup = markup;
        self.layout = layout;
        self.linter_settings.rules = rules;
        self
    }

    pub fn should_dump_ast(&self) -> bool {
        self.parser_settings.dump_ast
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings::new(true, FixMode::default(), false, None)
    }
}

#[cfg(test)]
mod test_super {
    use super::*;

    #[test]
    fn test_include() {
        let settings = FileResolverSettings::new();

        for path in ["index.html", "base.jinja", "product.liquid", "page.njk", "layout.twig"] {
            assert!(settings.include.is_match(path), "{path} isn't included");
        }

        assert!(!settings.include.is_match("main.rs"));
    }

    #[test]
    fn test_dialect_for() {
        let by_extension = ParserSettings {
            dump_ast: false,
            dialect: None,
            project_dialect: None,
            dialect_configs: Default::default(),
        };
        assert_eq!(
            by_extension.dialect_for(Path::new("cart.liquid")),
            (Dialect::Liquid, DialectSource::Extension)
        );
        assert_eq!(
            by_extension.dialect_for(Path::new("index.html")),
            (Dialect::Django, DialectSource::Default)
        );

        // `--dialect` wins over the extension.
        let overridden = ParserSettings {
            dump_ast: false,
            dialect: Some(Dialect::Twig),
            project_dialect: None,
            dialect_configs: Default::default(),
        };
        assert_eq!(
            overridden.dialect_for(Path::new("cart.liquid")),
            (Dialect::Twig, DialectSource::Flag)
        );
        assert_eq!(
            overridden.dialect_for(Path::new("index.html")),
            (Dialect::Twig, DialectSource::Flag)
        );

        // The project's dialect is for the files whose extension doesn't name
        // one.
        let project = ParserSettings {
            dump_ast: false,
            dialect: None,
            project_dialect: Some(Dialect::Jinja),
            dialect_configs: Default::default(),
        };
        assert_eq!(
            project.dialect_for(Path::new("index.html")),
            (Dialect::Jinja, DialectSource::Project)
        );
        assert_eq!(
            project.dialect_for(Path::new("cart.liquid")),
            (Dialect::Liquid, DialectSource::Extension)
        );
    }

    #[test]
    fn test_dialect_config() {
        let config =
            |tag: &str| DialectConfig { tags: vec![tag.to_string()], ..Default::default() };
        let project = ProjectConfig {
            django: config("django"),
            jinja: config("jinja"),
            liquid: config("liquid"),
            nunjucks: config("nunjucks"),
            twig: config("twig"),
            ..Default::default()
        };

        // Each dialect has the settings of its own table.
        let settings = Settings::default().with_project(project);
        for &dialect in Dialect::ALL {
            let config = settings.parser_settings.dialect_config(dialect);
            assert_eq!(config.tags, [dialect.name()], "{dialect}");
        }
    }
}
