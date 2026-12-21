//! The rules that bracketlint checks templates with, the levels that a project
//! sets for them, and the comments that suppress them in a template.
//!
//! The parser reports some rules itself, such as `unknown-filter`, as it reads
//! a template. The rest are checked here, on the template's tree. Either way,
//! a report of what a rule finds goes through a [RulePolicy], which names the
//! report after the rule and gives it the rule's level, unless the rule is off
//! or a comment suppresses it.

pub mod diff;
pub mod docs;
pub mod registry;
pub mod rules;
pub mod settings;
pub mod suppression;

use bl_ast::{AstNodeRef, ByteRange, Dialect, Document, SourceId, Span, SpannedSource};
use bl_reporting::{Report, ReportKind, Reports};
pub use registry::Rule;
use settings::RuleLevels;
use suppression::{InvalidSuppression, Suppressions};

/// Decides whether, and as what, what a rule finds in a template is reported:
/// at the level that the project sets for the rule, unless a comment in the
/// template suppresses it.
pub struct RulePolicy<'a> {
    levels: &'a RuleLevels,
    suppressions: Suppressions,
}

impl<'a> RulePolicy<'a> {
    pub fn new(levels: &'a RuleLevels, suppressions: Suppressions) -> Self {
        Self { levels, suppressions }
    }

    /// The kind of report of what `rule` finds at the byte `at`, unless it
    /// isn't reported.
    pub fn report_kind(&self, rule: Rule, at: usize) -> Option<ReportKind> {
        let kind = self.levels.level(rule).report_kind()?;
        (!self.suppressions.suppresses(rule, at)).then_some(kind)
    }

    /// `reports` of what `rule` finds at the byte `at`, named after the rule
    /// and of the kind that its level makes, or none if it isn't reported.
    pub fn apply(&self, rule: Rule, at: usize, reports: impl FnOnce() -> Reports) -> Reports {
        let Some(kind) = self.report_kind(rule, at) else {
            return Reports::new();
        };

        let mut reports = reports();
        for report in &mut reports {
            report.kind = kind;
            report.error_code = Some(rule.name().to_string());
        }
        reports
    }

    /// The reports of the suppression comments of a template, the source `id`,
    /// that can't be read.
    pub fn report_invalid(&self, id: SourceId, invalid: Vec<InvalidSuppression>) -> Reports {
        let rule = Rule::InvalidSuppression;
        invalid
            .into_iter()
            .flat_map(|InvalidSuppression { range, reason }| {
                self.apply(rule, range.start(), || {
                    let mut report = Report::new();
                    report
                        .title("this suppression comment can't be read")
                        .add_span(Span::new(range, id))
                        .add_help(reason);
                    vec![report]
                })
            })
            .collect()
    }
}

/// A template that the rules check.
#[derive(Clone, Copy)]
pub struct Template<'a> {
    /// The tree of the template.
    pub document: AstNodeRef<'a, Document<'a>>,

    /// The source of the template.
    pub source: SpannedSource<'a>,

    /// The id of the source.
    pub id: SourceId,

    /// The dialect that the template is parsed in.
    pub dialect: Dialect,
}

impl<'a> Template<'a> {
    /// The source at `range`.
    pub(crate) fn hunk(&self, range: ByteRange) -> &'a str {
        self.source.hunk(range)
    }

    /// The span of `range` in the template.
    pub(crate) fn span(&self, range: ByteRange) -> Span {
        Span::new(range, self.id)
    }
}

/// A function that checks a template with a rule, and adds what it finds.
type Check = fn(Template, &mut Findings);

/// The rules that are checked on the tree of a template, after the parser has
/// read it, and their checks.
const CHECKS: [(Rule, Check); 3] = [
    (Rule::DuplicateBlock, rules::duplicate_block::check),
    (Rule::ExtendsNotFirst, rules::extends_not_first::check),
    (Rule::ContentOutsideBlocks, rules::content_outside_blocks::check),
];

/// Check `template` with the rules that are checked on its tree, and report
/// what they find, as `policy` decides.
pub fn check(template: Template, policy: &RulePolicy) -> Reports {
    let mut findings = Findings { policy, reports: Reports::new() };
    for (rule, check) in CHECKS {
        if findings.is_enabled(rule) {
            check(template, &mut findings);
        }
    }
    findings.reports
}

/// The reports of what the rules find in a template.
pub(crate) struct Findings<'a> {
    policy: &'a RulePolicy<'a>,
    reports: Reports,
}

impl Findings<'_> {
    /// Whether what `rule` finds is reported anywhere, so that a rule that
    /// isn't can be skipped.
    pub(crate) fn is_enabled(&self, rule: Rule) -> bool {
        self.policy.levels.is_enabled(rule)
    }

    /// Report what `rule` finds at `span`, which `build` describes, unless it
    /// isn't reported.
    pub(crate) fn add(&mut self, rule: Rule, span: Span, build: impl FnOnce(&mut Report)) {
        let reports = self.policy.apply(rule, span.range.start(), || {
            let mut report = Report::new();
            build(&mut report);
            vec![report]
        });
        self.reports.extend(reports);
    }
}
