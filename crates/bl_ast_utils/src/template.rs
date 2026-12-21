//! A parsed template, with its source, and what can be read off its tree that
//! is of use to more than one pass over it, such as its `{% extends %}`.

use std::ops::Range;

use bl_ast::{
    AstNode, AstNodeRef, ByteRange, Dialect, Document, SourceId, Span, SpannedSource, Statement,
    Tag,
};

/// A parsed template: its tree, its source, and the dialect it is parsed in.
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
    pub fn hunk(&self, range: ByteRange) -> &'a str {
        self.source.hunk(range)
    }

    /// The span of `range` in the template.
    pub fn span(&self, range: ByteRange) -> Span {
        Span::new(range, self.id)
    }

    /// The statements at the top of the template, outside any tag.
    pub fn statements(&self) -> &'a [AstNode<'a, Statement<'a>>] {
        self.document.document.contents.nodes
    }

    /// The index of the template's `{% extends %}` among its
    /// [Template::statements], if it extends another template. An
    /// `{% extends %}` is only read at the top of a template.
    pub fn extends(&self) -> Option<usize> {
        self.statements()
            .iter()
            .position(|statement| matches!(statement.body(), Statement::Tag(Tag::Extends(_))))
    }

    /// The tags among `statements` that the parser reads as tags of their
    /// own, such as a `{% macro %}`, or a `{% set %}` with a body, paired with
    /// their end tags, in the order of their end tags. The body of such a tag
    /// is then between it and its end tag, rather than in the tag.
    ///
    /// An end tag ends the closest tag before it of its name, and the tags
    /// opened after that one, which have no end tags.
    pub fn paired_tags(&self, statements: &[AstNode<'a, Statement<'a>>]) -> Vec<PairedTag> {
        let mut pairs = Vec::new();
        let mut open: Vec<(&str, usize)> = Vec::new();

        for (index, statement) in statements.iter().enumerate() {
            let Statement::Tag(Tag::Generic(tag)) = statement.body() else {
                continue;
            };
            let name = self.hunk(tag.name.range());
            let Some(ended) = name.strip_prefix("end").filter(|ended| !ended.is_empty()) else {
                open.push((name, index));
                continue;
            };

            let at = open.iter().rposition(|&(name, _)| name == ended);
            let start = at.map(|at| {
                let (_, start) = open[at];
                open.truncate(at);
                start
            });
            pairs.push(PairedTag { start, end: index });
        }

        pairs
    }
}

/// A tag that the parser reads as a tag of its own, paired with its end tag,
/// by their indices among the statements that they are in, see
/// [Template::paired_tags].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PairedTag {
    /// The index of the tag, or `None` if no tag before its end tag has its
    /// name, as when the parser couldn't read the tag.
    pub start: Option<usize>,

    /// The index of the end tag.
    pub end: usize,
}

impl PairedTag {
    /// The indices of the statements in the tag's body, between it and its end
    /// tag. The body of a tag that isn't found may start anywhere before its
    /// end tag, so it is all the statements before the end tag.
    pub fn body(self) -> Range<usize> {
        self.start.map_or(0, |start| start + 1)..self.end
    }
}
