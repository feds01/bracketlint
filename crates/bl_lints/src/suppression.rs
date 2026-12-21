//! Comments that suppress what rules find in a template, written in the
//! template's own comments, e.g.
//!
//! ```html
//! {# bracketlint: ignore[unknown-filter] the engine registers `markdown` #}
//! {{ post.body|markdown }}
//! ```
//!
//! `ignore[...]` suppresses the rules that it names on the line after the
//! comment, and `ignore-file[...]` in the whole template. Anything after the
//! `]` is a note on why, which bracketlint doesn't read. Liquid has no `{# #}`
//! comments, so a Liquid template writes `{% # bracketlint: ignore[...] %}`, or
//! the same in a `{% comment %}` block.

use std::convert::Infallible;

use bl_ast::{
    AstNodeRef, AstVisitorMutSelf, ByteRange, Comment, Dialect, Document, SpannedSource,
    ast_visitor_mut_self_default_impl,
};

use crate::{registry::Rule, settings::UnknownRule};

/// What starts a suppression comment, after the comment's delimiters.
const PREFIX: &str = "bracketlint:";

/// A set of rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RuleSet(u64);

const _: () = assert!(Rule::COUNT <= u64::BITS as usize, "a rule set holds each rule in a bit");

impl RuleSet {
    fn insert(&mut self, rule: Rule) {
        self.0 |= 1 << rule.index();
    }

    pub fn contains(self, rule: Rule) -> bool {
        self.0 & (1 << rule.index()) != 0
    }

    fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// The suppression comments of a template.
#[derive(Debug, Default)]
pub struct Suppressions {
    /// The rules that `ignore-file` suppresses in the whole template.
    file: RuleSet,

    /// The rules that each `ignore` suppresses, and the bytes of the line that
    /// it suppresses them on, the one after the comment.
    lines: Vec<(std::ops::Range<usize>, RuleSet)>,
}

impl Suppressions {
    /// Whether a comment suppresses what `rule` finds at the byte `at`.
    pub fn suppresses(&self, rule: Rule, at: usize) -> bool {
        self.file.contains(rule)
            || self.lines.iter().any(|(line, rules)| line.contains(&at) && rules.contains(rule))
    }

    /// The suppression comments of `document`, whose source is `source`, and
    /// the comments that start like one but can't be read as one.
    pub fn of(
        document: AstNodeRef<Document>,
        source: SpannedSource,
        dialect: Dialect,
    ) -> (Suppressions, Vec<InvalidSuppression>) {
        let mut collector = Collector {
            source,
            dialect,
            suppressions: Suppressions::default(),
            invalid: Vec::new(),
        };

        // Most templates have no suppression comments, so the tree is only
        // walked for them when the source has one.
        if source.source.contains(PREFIX) {
            let Ok(()) = collector.visit_document(document);
        }

        (collector.suppressions, collector.invalid)
    }
}

/// A comment that starts like a suppression comment, but can't be read as one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidSuppression {
    /// Where the comment is.
    pub range: ByteRange,

    /// Why the comment can't be read.
    pub reason: String,
}

/// Collects the suppression comments of a template.
struct Collector<'s> {
    source: SpannedSource<'s>,
    dialect: Dialect,
    suppressions: Suppressions,
    invalid: Vec<InvalidSuppression>,
}

impl<'s> Collector<'s> {
    /// The text of `comment`, inside its delimiters and trim markers: that of
    /// a `{# #}` or a Liquid `{% # %}`, without the `#`, or the contents of a
    /// `{% comment %}` block.
    fn text(&self, comment: AstNodeRef<Comment>) -> Option<&'s str> {
        if let Some(block) = comment.block {
            return block.contents.map(|contents| self.source.hunk(contents));
        }

        let tag = self.source.hunk(comment.range());
        let inner = tag.get(2..tag.len().checked_sub(2)?)?;
        let markers = self.dialect.trim_markers();
        let inner = inner.trim_start_matches(markers).trim_end_matches(markers).trim_start();
        Some(inner.strip_prefix('#').unwrap_or(inner))
    }

    /// Read the `directive` after the [PREFIX] of the suppression comment at
    /// `range`, e.g. `ignore[unknown-filter]`, or say why it can't be read.
    fn read(&mut self, directive: &str, range: ByteRange) -> Result<(), String> {
        let usage = "write `ignore[rule]` to ignore a rule on the next line, or \
                     `ignore-file[rule]` to ignore it in the whole file";
        let directive = directive.trim_start();
        let action_len = directive.find(|c: char| c != '-' && !c.is_ascii_alphabetic());
        let (action, rest) = directive.split_at(action_len.unwrap_or(directive.len()));

        let names = rest.strip_prefix('[').and_then(|rest| rest.split_once(']'));
        let Some((names, _note)) = names else {
            return Err(format!("name the rules to ignore in brackets: {usage}"));
        };

        let mut rules = RuleSet::default();
        for name in names.split(',').map(str::trim).filter(|name| !name.is_empty()) {
            rules.insert(Rule::from_name(name).ok_or_else(|| UnknownRule(name).to_string())?);
        }
        if rules.is_empty() {
            return Err(format!("name the rules to ignore in brackets: {usage}"));
        }

        match action {
            "ignore" => {
                // The line after the comment, if there is one.
                let after = range.end() + 1;
                let source = self.source.source;
                if let Some(start) = source[after..].find('\n').map(|end| after + end + 1) {
                    let end = source[start..].find('\n').map_or(source.len(), |end| start + end);
                    self.suppressions.lines.push((start..end, rules));
                }
            }
            "ignore-file" => self.suppressions.file.0 |= rules.0,
            _ => return Err(format!("`{action}` isn't a suppression: {usage}")),
        }

        Ok(())
    }
}

impl AstVisitorMutSelf for Collector<'_> {
    type Error = Infallible;

    ast_visitor_mut_self_default_impl!(hiding: Comment);

    type CommentRet = ();

    fn visit_comment(&mut self, node: AstNodeRef<Comment>) -> Result<(), Infallible> {
        if let Some(text) = self.text(node)
            && let Some(directive) = text.trim_start().strip_prefix(PREFIX)
            && let Err(reason) = self.read(directive, node.range())
        {
            self.invalid.push(InvalidSuppression { range: node.range(), reason });
        }

        // A comment holds no other comments.
        Ok(())
    }
}
