//! The settings of a project, which its `bracketlint.toml` holds, e.g.
//!
//! ```toml
//! dialect = "jinja"
//! markup = "text"
//! layout = "blocks"
//!
//! [jinja]
//! tags = ["cache"]
//! filters = ["markdown"]
//!
//! [rules]
//! unknown-filter = "off"
//! ```

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use bl_ast::Dialect;
use bl_lints::settings::RuleLevels;
use serde::Deserialize;

/// The name of the file that holds the settings of a project.
pub const CONFIG_FILE: &str = "bracketlint.toml";

/// What the templates of a project output, which decides what the formatter
/// can change between their tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Markup {
    /// HTML, in which a run of whitespace between words is shown as a single
    /// space, so the formatter indents the text and wraps its lines.
    #[default]
    Html,

    /// Text, e.g. Markdown or a prompt for a language model, whose whitespace
    /// is output as it is written. The formatter keeps all of it, and only
    /// formats the tags.
    Text,
}

/// Where the formatter puts the tags of the blocks, e.g. an `if`, in templates
/// that output [Markup::Text]. It lays out the blocks of [Markup::Html] itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// Where the source has them.
    #[default]
    Source,

    /// Each on a line of its own, and that of an `extends`. A `-` next to its
    /// delimiters, as in `{%- if x -%}`, trims the line breaks that this adds,
    /// so that the template outputs the same.
    Blocks,
}

/// The settings in a project's `bracketlint.toml`. Any that it leaves out
/// keeps its default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectConfig {
    /// The dialect of the templates whose extension doesn't name one, e.g.
    /// `.html`, which are otherwise read as Django. `--dialect` still reads
    /// every file in the dialect that it names.
    pub dialect: Option<Dialect>,

    /// What the templates output.
    #[serde(default)]
    pub markup: Markup,

    /// Where the tags of the blocks go in templates that output text.
    #[serde(default)]
    pub layout: Layout,

    /// The settings of the Django templates, under `[django]`.
    #[serde(default)]
    pub django: DialectConfig,

    /// The settings of the Jinja templates, under `[jinja]`.
    #[serde(default)]
    pub jinja: DialectConfig,

    /// The settings of the Liquid templates, under `[liquid]`.
    #[serde(default)]
    pub liquid: DialectConfig,

    /// The settings of the Nunjucks templates, under `[nunjucks]`.
    #[serde(default)]
    pub nunjucks: DialectConfig,

    /// The settings of the Twig templates, under `[twig]`.
    #[serde(default)]
    pub twig: DialectConfig,

    /// The level of each rule, under `[rules]`, e.g. `unknown-filter = "off"`.
    /// A rule that it leaves out keeps its default level.
    #[serde(default)]
    pub rules: RuleLevels,
}

/// The settings of the templates of a dialect, under its table in a project's
/// `bracketlint.toml`, e.g. `[liquid]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialectConfig {
    /// The tags that the templates have besides the dialect's own, which the
    /// project or its engine registers, e.g. Shopify's `schema`. A tag also
    /// declares its end tag, e.g. `endschema`.
    #[serde(default)]
    pub tags: Vec<String>,

    /// The filters that the templates have besides the dialect's own, which
    /// the project or its engine registers, e.g. Jekyll's `slugify`.
    #[serde(default)]
    pub filters: Vec<String>,
}

impl DialectConfig {
    /// The settings, with each list of names sorted and without repeats, so
    /// that the parser finds a name in it by a binary search.
    pub fn sorted(mut self) -> Self {
        for names in [&mut self.tags, &mut self.filters] {
            names.sort_unstable();
            names.dedup();
        }
        self
    }
}

impl ProjectConfig {
    /// The settings in the first `bracketlint.toml` in `dir` or any of its
    /// parents, with the path that they are read from, or the defaults if
    /// there is none.
    pub fn discover(dir: &Path) -> Result<(Self, Option<PathBuf>)> {
        let Some(path) = dir.ancestors().map(|dir| dir.join(CONFIG_FILE)).find(|p| p.is_file())
        else {
            return Ok((Self::default(), None));
        };

        Ok((Self::read(&path)?, Some(path)))
    }

    /// The settings in the `bracketlint.toml` at `path`.
    pub fn read(path: &Path) -> Result<Self> {
        let contents = fs::read_to_string(path)
            .with_context(|| format!("couldn't read `{}`", path.display()))?;

        Self::parse(&contents).with_context(|| format!("`{}` isn't valid", path.display()))
    }

    /// The settings in `contents`, the TOML of a `bracketlint.toml`.
    pub fn parse(contents: &str) -> Result<Self> {
        Ok(toml::from_str(contents)?)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use bl_lints::{Rule, settings::Level};

    use super::*;

    #[test]
    fn settings_default_when_left_out() {
        assert_eq!(ProjectConfig::parse("").unwrap(), ProjectConfig::default());

        let config = "dialect = \"jinja\"\nmarkup = \"text\"\nlayout = \"blocks\"\n";
        let config = ProjectConfig::parse(config).unwrap();
        let expected = ProjectConfig {
            dialect: Some(Dialect::Jinja),
            markup: Markup::Text,
            layout: Layout::Blocks,
            ..Default::default()
        };
        assert_eq!(config, expected);
    }

    #[test]
    fn each_dialect_has_a_table() {
        let config = ProjectConfig::parse(
            "[liquid]\ntags = [\"schema\"]\nfilters = [\"json\", \"slugify\"]\n",
        )
        .unwrap();
        assert_eq!(config.liquid.tags, ["schema"]);
        assert_eq!(config.liquid.filters, ["json", "slugify"]);
        assert_eq!(config.jinja, DialectConfig::default());

        let tags = vec!["section".into(), "schema".into(), "section".into()];
        let config =
            DialectConfig { tags, filters: vec!["slugify".into(), "json".into()] }.sorted();
        assert_eq!(config.tags, ["schema", "section"]);
        assert_eq!(config.filters, ["json", "slugify"]);

        let error = ProjectConfig::parse("[liquid]\ntag = [\"schema\"]").unwrap_err().to_string();
        assert!(error.contains("unknown field `tag`"), "{error}");
    }

    #[test]
    fn unknown_settings_and_values_are_errors() {
        let error = ProjectConfig::parse("markup = \"markdown\"").unwrap_err().to_string();
        assert!(error.contains("unknown variant `markdown`"), "{error}");

        let error = ProjectConfig::parse("layout = \"lines\"").unwrap_err().to_string();
        assert!(error.contains("unknown variant `lines`"), "{error}");

        let error = ProjectConfig::parse("dialects = \"jinja\"").unwrap_err().to_string();
        assert!(error.contains("unknown field `dialects`"), "{error}");

        let error = ProjectConfig::parse("[rules]\nunknown-filters = \"off\"").unwrap_err();
        let error = format!("{error:#}");
        assert!(error.contains("did you mean `unknown-filter`?"), "{error}");
    }

    #[test]
    fn rules_have_levels() {
        let config = ProjectConfig::parse("[rules]\nunknown-filter = \"off\"").unwrap();
        assert_eq!(config.rules.level(Rule::UnknownFilter), Level::Off);
        assert_eq!(config.rules.level(Rule::UnknownTag), Level::Warn);
    }

    #[test]
    fn discovered_in_the_closest_parent() {
        let root = tempfile::tempdir().unwrap();
        let nested = root.path().join("templates/emails");
        fs::create_dir_all(&nested).unwrap();

        assert_eq!(ProjectConfig::discover(&nested).unwrap(), (ProjectConfig::default(), None));

        let path = root.path().join(CONFIG_FILE);
        fs::write(&path, "markup = \"text\"").unwrap();
        let (config, found) = ProjectConfig::discover(&nested).unwrap();
        assert_eq!((config.markup, found), (Markup::Text, Some(path)));
    }
}
