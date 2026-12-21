//! Various structures and options for the linting system.

use std::{collections::BTreeMap, fmt};

use bl_reporting::ReportKind;
use bl_utils::suggest::closest;
use serde::{Deserialize, Deserializer, de};

use crate::registry::Rule;

/// When a lint option is detected, this is the method of communicating the fix,
/// whether it is simply displaying the fix, applying it to the file,
/// generating a new file with the fix, or naming the file that it would fix.
#[derive(Debug, Clone, Copy, Default)]
pub enum FixMode {
    #[default]
    Diff,

    Generate,

    Apply,

    /// Name each file that a fix would change, without changing it.
    Check,
}

/// The level that a rule reports at, which a project sets in the `[rules]` of
/// its `bracketlint.toml`, e.g. `unknown-filter = "off"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// The rule isn't checked.
    Off,

    /// What the rule finds is reported as a warning, which doesn't fail the
    /// run, unless `--deny-warnings` is passed.
    Warn,

    /// What the rule finds is reported as an error, which fails the run.
    Error,
}

impl Level {
    /// The level that `bracketlint.toml` names `name`, e.g. `warn`.
    pub fn from_name(name: &str) -> Option<Level> {
        [Level::Off, Level::Warn, Level::Error].into_iter().find(|level| level.name() == name)
    }

    /// The name of the level, as `bracketlint.toml` writes it, e.g. `warn`.
    pub const fn name(self) -> &'static str {
        match self {
            Level::Off => "off",
            Level::Warn => "warn",
            Level::Error => "error",
        }
    }

    /// The kind of report that the level makes, if it makes any.
    pub fn report_kind(self) -> Option<ReportKind> {
        match self {
            Level::Off => None,
            Level::Warn => Some(ReportKind::Warning),
            Level::Error => Some(ReportKind::Error),
        }
    }
}

/// The level of each rule: its default, unless the project sets another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleLevels([Level; Rule::COUNT]);

impl RuleLevels {
    /// Each rule at its default level.
    pub const DEFAULT: RuleLevels = {
        let mut levels = [Level::Off; Rule::COUNT];
        let mut index = 0;
        while index < Rule::COUNT {
            levels[index] = Rule::ALL[index].default_level();
            index += 1;
        }
        RuleLevels(levels)
    };

    /// The level of `rule`.
    pub fn level(&self, rule: Rule) -> Level {
        self.0[rule.index()]
    }

    /// Report what `rule` finds at `level`.
    pub fn set(&mut self, rule: Rule, level: Level) {
        self.0[rule.index()] = level;
    }

    /// Whether `rule` is checked.
    /// The levels, with each that is above `max` lowered to it.
    pub fn at_most(&self, max: Level) -> RuleLevels {
        RuleLevels(self.0.map(|level| level.min(max)))
    }

    pub fn is_enabled(&self, rule: Rule) -> bool {
        self.level(rule) != Level::Off
    }
}

impl Default for RuleLevels {
    fn default() -> Self {
        RuleLevels::DEFAULT
    }
}

/// The levels in the `[rules]` of a `bracketlint.toml`, which name the rules,
/// e.g. `duplicate-block = "warn"`. A name that isn't a rule's is an error,
/// which names the rule that was likely meant.
impl<'de> Deserialize<'de> for RuleLevels {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut levels = RuleLevels::DEFAULT;
        for (name, level) in BTreeMap::<String, Level>::deserialize(deserializer)? {
            let rule =
                Rule::from_name(&name).ok_or_else(|| de::Error::custom(UnknownRule(&name)))?;
            levels.set(rule, level);
        }
        Ok(levels)
    }
}

/// The message that `0` isn't the name of a rule, which names the rule that
/// was likely meant, if there is one.
pub(crate) struct UnknownRule<'a>(pub &'a str);

impl fmt::Display for UnknownRule<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown rule `{}`", self.0)?;
        match closest(self.0, Rule::names()) {
            Some(rule) => write!(f, ", did you mean `{rule}`?"),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize)]
    struct Config {
        rules: RuleLevels,
    }

    fn parse(toml: &str) -> Result<RuleLevels, String> {
        toml::from_str::<Config>(toml).map(|config| config.rules).map_err(|err| err.to_string())
    }

    #[test]
    fn rules_keep_their_default_unless_set() {
        let levels =
            parse("[rules]\nunknown-filter = \"off\"\nduplicate-block = \"warn\"").unwrap();
        assert_eq!(levels.level(Rule::UnknownFilter), Level::Off);
        assert_eq!(levels.level(Rule::DuplicateBlock), Level::Warn);
        assert_eq!(levels.level(Rule::UnknownTag), Rule::UnknownTag.default_level());
        assert!(!levels.is_enabled(Rule::UnknownFilter));
    }

    #[test]
    fn unknown_rules_and_levels_are_errors() {
        let error = parse("[rules]\nunknwon-tag = \"off\"").unwrap_err();
        assert!(
            error.contains("unknown rule `unknwon-tag`, did you mean `unknown-tag`?"),
            "{error}"
        );

        let error = parse("[rules]\nunknown-tag = \"deny\"").unwrap_err();
        assert!(error.contains("unknown variant `deny`"), "{error}");
    }

    #[test]
    fn levels_make_reports_of_their_kind() {
        assert_eq!(Level::Off.report_kind(), None);
        assert_eq!(Level::Warn.report_kind(), Some(ReportKind::Warning));
        assert_eq!(Level::Error.report_kind(), Some(ReportKind::Error));
    }
}
