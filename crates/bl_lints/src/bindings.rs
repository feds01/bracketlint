//! The names that a template binds, such as the variable of a `{% set %}`, and
//! whether anything in the template reads them.
//!
//! Tags that the parser doesn't know can read a name in ways that it can't
//! tell, so a name is read if it is written anywhere in the template's tags
//! and `{{ }}`s, other than where it is bound. This misses some names that
//! nothing reads, but doesn't take one that is read for one that isn't.

use std::{collections::HashSet, convert::Infallible};

use bl_ast::{
    Arg, AstNode, AstNodeRef, AstVisitorMutSelf, Block, ByteRange, Capture, Comment, Expr, For,
    GenericTag, Import, Text, UnprocessableTag, With, ast_visitor_mut_self_default_impl,
    walk_mut_self,
};
use bl_ast_utils::Template;

/// The words that pass a tag or a function the variables around it, rather
/// than name them, so that any of them may be read there.
const READS_ALL: &[&str] =
    &["_context", "context", "debug", "dump", "embed", "include", "include_relative"];

/// The functions that render a block with the variables around the call, i.e.
/// Twig's [`block`] and [`parent`].
///
/// [`block`]: https://twig.symfony.com/doc/3.x/functions/block.html
/// [`parent`]: https://twig.symfony.com/doc/3.x/functions/parent.html
const BLOCK_CALLS: &[&str] = &["block", "parent"];

/// What binds a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BindingKind {
    /// A `{% set %}`, or a Liquid `{% assign %}` or `{% capture %}`.
    Variable,

    /// A `{% macro %}`.
    Macro,

    /// An `{% import %}` or a `{% from %}`.
    Import,
}

/// A name that a template binds.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Binding {
    pub kind: BindingKind,

    /// Where the name is written.
    pub name: ByteRange,

    /// The scope that the name is bound in.
    pub scope: Scope,
}

/// A part of a template that the names bound in it don't leave: the whole
/// template, or the body of a block, a loop, a `{% with %}`, a `{% macro %}` or
/// a `{% call %}`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scope {
    /// Whether this is the whole template, whose names other templates may
    /// read, such as the one that it extends.
    pub is_template: bool,

    /// Whether a block is defined in the scope, which can read its names, and
    /// which a template that extends this one can replace.
    pub has_blocks: bool,

    /// Whether something in the scope may read all of its names, such as an
    /// `{% include %}`.
    pub reads_all: bool,

    range: ByteRange,
}

/// The names that `template` binds, and that nothing in it reads. The names of
/// a tag that binds several at once, e.g. `{% set a, b = pair %}`, are left
/// out, as is a variable that is set to what a method returns, which is how a
/// template calls one for its effect, e.g. `{% set _ = list.append(1) %}`.
pub(crate) fn unread_bindings(template: Template) -> Vec<Binding> {
    let root = Scope {
        is_template: true,
        has_blocks: false,
        reads_all: false,
        range: ByteRange::new(0, template.source.len()),
    };
    let mut collector =
        Collector { template, scopes: vec![root], open: vec![Open::root()], bindings: Vec::new() };
    let Ok(()) = collector.visit_document(template.document);
    let Collector { mut scopes, mut bindings, .. } = collector;
    if bindings.is_empty() {
        return Vec::new();
    }

    let mut names: Vec<_> = bindings.iter().map(|(name, _, _)| name.start()).collect();
    names.sort_unstable();

    let mut read = HashSet::new();
    for word in markup_words(template) {
        if word.is_field || word.is_filter || names.binary_search(&word.start).is_ok() {
            continue;
        }
        if READS_ALL.contains(&word.text) || (word.is_call && BLOCK_CALLS.contains(&word.text)) {
            for scope in &mut scopes {
                scope.reads_all |= (scope.range.start()..=scope.range.end()).contains(&word.start);
            }
        }
        read.insert(word.text);
    }

    bindings.retain(|(name, _, _)| !read.contains(template.hunk(*name)));
    bindings
        .into_iter()
        .map(|(name, kind, scope)| Binding { kind, name, scope: scopes[scope] })
        .collect()
}

/// A word in a template's markup, such as a name or a keyword.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Word<'a> {
    pub text: &'a str,

    /// The byte that the word starts at.
    pub start: usize,

    /// Whether the word is the field of a value, e.g. `title` in `page.title`.
    pub is_field: bool,

    /// Whether the word is the name of a filter, e.g. `title` in `name|title`.
    pub is_filter: bool,

    /// Whether the word is right before a `(`, e.g. `parent` in `parent()`.
    pub is_call: bool,
}

/// The words in the tags and the `{{ }}`s of `template`, outside its text and
/// its comments.
pub(crate) fn markup_words<'a>(template: Template<'a>) -> Vec<Word<'a>> {
    let mut text = TextRanges { ranges: Vec::new() };
    let Ok(()) = text.visit_document(template.document);

    let source = template.source.source;
    let starts = [0].into_iter().chain(text.ranges.iter().map(|range| range.end() + 1));
    let ends = text.ranges.iter().map(|range| range.start()).chain([source.len()]);

    // A name can have hyphens in it in [Liquid], which has no `-` operator.
    //
    // [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/lexer.rb#L23
    let hyphens = template.dialect.is_liquid();

    let mut words = Vec::new();
    for (start, end) in starts.zip(ends).filter(|(start, end)| start < end) {
        let mut at = start;
        for text in source[start..end].split(|c| !is_word(c, hyphens)) {
            // A `-` around a word is a trim marker.
            let word = text.trim_start_matches('-');
            let start = at + text.len() - word.len();
            let word = word.trim_end_matches('-');

            // The next word is after this one, and the character that ends it.
            at += text.len();
            at += source[at..].chars().next().map_or(0, char::len_utf8);
            if word.is_empty() {
                continue;
            }

            let (before, after) = (&source[..start], &source[start + word.len()..]);
            let operator = before.trim_end();
            words.push(Word {
                text: word,
                start,
                is_field: before.ends_with('.') && !before.ends_with(".."),
                is_filter: operator.ends_with('|') && !operator.ends_with("||"),
                is_call: after.starts_with('('),
            });
        }
    }
    words
}

/// Whether `c` can be in a name, which can have `hyphens` in it.
fn is_word(c: char, hyphens: bool) -> bool {
    c.is_alphanumeric() || c == '_' || (hyphens && c == '-')
}

/// Collects where the text and the comments of a template are, in order.
struct TextRanges {
    ranges: Vec<ByteRange>,
}

impl AstVisitorMutSelf for TextRanges {
    type Error = Infallible;

    ast_visitor_mut_self_default_impl!(hiding: Text, Comment);

    type TextRet = ();

    fn visit_text(&mut self, node: AstNodeRef<Text>) -> Result<(), Infallible> {
        self.ranges.push(node.range());
        Ok(())
    }

    type CommentRet = ();

    fn visit_comment(&mut self, node: AstNodeRef<Comment>) -> Result<(), Infallible> {
        self.ranges.push(node.range());
        Ok(())
    }
}

/// A scope that the collector is in.
struct Open {
    /// The index of the scope in [Collector::scopes].
    scope: usize,

    /// The name of the tag that opens the scope, if the parser reads it as a
    /// tag of its own, such as `macro`, so that its end tag closes the scope.
    tag: Option<&'static str>,
}

impl Open {
    fn root() -> Self {
        Self { scope: 0, tag: None }
    }
}

/// Collects the names that a template binds, and the scopes they are in.
struct Collector<'t> {
    template: Template<'t>,
    scopes: Vec<Scope>,

    /// The scopes that are open, innermost last.
    open: Vec<Open>,

    /// Each name, what binds it, and the index of its scope.
    bindings: Vec<(ByteRange, BindingKind, usize)>,
}

impl Collector<'_> {
    /// Bind the name at `range`, unless it isn't a plain name, such as
    /// `items[0]`, which [Liquid] can capture into, as it can into a name in
    /// quotes.
    ///
    /// [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/capture.rb#L25
    fn bind(&mut self, range: ByteRange, kind: BindingKind) {
        let quoted = self.template.hunk(range);
        let name = quoted.trim_matches(['"', '\'']);
        if name.is_empty() || !name.chars().all(|c| is_word(c, true)) {
            return;
        }
        let start = range.start() + (quoted.len() - quoted.trim_start_matches(['"', '\'']).len());
        let name = ByteRange::new(start, start + name.len() - 1);
        let scope = self.open.last().map_or(0, |open| open.scope);
        self.bindings.push((name, kind, scope));
    }

    /// Open a scope at `range`.
    fn enter(&mut self, range: ByteRange, tag: Option<&'static str>) {
        self.open.push(Open { scope: self.scopes.len(), tag });
        self.scopes.push(Scope { is_template: false, has_blocks: false, reads_all: false, range });
    }

    /// Visit a node at `range` with `visit`, as a scope of its own.
    fn scoped(
        &mut self,
        range: ByteRange,
        visit: impl FnOnce(&mut Self) -> Result<(), Infallible>,
    ) -> Result<(), Infallible> {
        let depth = self.open.len();
        self.enter(range, None);
        visit(self)?;
        self.open.truncate(depth);
        Ok(())
    }

    /// Open the scope of a `{% macro %}` or a `{% call %}`, which goes on until
    /// its end tag.
    fn enter_tag(&mut self, tag: &'static str, at: ByteRange) {
        let end = self.template.source.len();
        self.enter(ByteRange::new(at.start(), end), Some(tag));
    }

    /// Bind the name that a `{% set %}` or an `{% assign %}` sets.
    fn bind_set(&mut self, args: &[AstNode<Arg>]) {
        let [arg] = args else {
            return;
        };
        let name = match (&arg.name, &arg.value) {
            (Some(_), Some(value)) if is_method_call(value) => return,
            (Some(name), _) => name.range(),

            // A `{% set %}` with a body only names the variable, and in Jinja,
            // the filters that its body goes through.
            (None, Some(value)) => match value.body() {
                Expr::Var(_) => value.range(),
                Expr::FilteredExpr(filtered) if filtered.subject.is_var() => {
                    filtered.subject.range()
                }
                _ => return,
            },
            (None, None) => return,
        };
        self.bind(name, BindingKind::Variable);
    }

    /// Bind the names of a `{% from "forms.html" import input as field %}`,
    /// which the parser doesn't read, at `range`.
    fn bind_from(&mut self, range: ByteRange) {
        let source = self.template.hunk(range);
        let Some(tag) = source.strip_prefix("{%").and_then(|tag| tag.strip_suffix("%}")) else {
            return;
        };
        if !tag.trim_start_matches(['-', '+', '~']).trim_start().starts_with("from") {
            return;
        }
        let Some((_, names)) = tag.rsplit_once(" import ") else {
            return;
        };

        for name in names.split(',') {
            // `with context` and `without context` can come after the names.
            let mut words =
                name.split_whitespace().filter(|word| !matches!(*word, "-" | "+" | "~"));
            let Some(mut name) = words.next() else {
                continue;
            };
            if words.next() == Some("as")
                && let Some(alias) = words.next()
            {
                name = alias;
            }
            let name = name.trim_end_matches(['-', '+', '~']);
            let start = range.start() + (name.as_ptr() as usize - source.as_ptr() as usize);
            if !name.is_empty() {
                self.bind(ByteRange::new(start, start + name.len() - 1), BindingKind::Import);
            }
        }
    }
}

/// Whether `value` is a call of a method, e.g. `list.append(1)`.
fn is_method_call(value: &AstNode<Expr>) -> bool {
    matches!(value.body(), Expr::Call(call) if matches!(call.subject.body(), Expr::Access(_)))
}

impl AstVisitorMutSelf for Collector<'_> {
    type Error = Infallible;

    ast_visitor_mut_self_default_impl!(
        hiding: Block, Capture, For, GenericTag, Import, UnprocessableTag, With
    );

    type BlockRet = ();

    fn visit_block(&mut self, node: AstNodeRef<Block>) -> Result<(), Infallible> {
        for open in &self.open {
            self.scopes[open.scope].has_blocks = true;
        }
        self.scoped(node.range(), |this| walk_mut_self::walk_block(this, node).map(drop))
    }

    type CaptureRet = ();

    fn visit_capture(&mut self, node: AstNodeRef<Capture>) -> Result<(), Infallible> {
        self.bind(node.name.range(), BindingKind::Variable);
        walk_mut_self::walk_capture(self, node).map(drop)
    }

    type ForRet = ();

    fn visit_for(&mut self, node: AstNodeRef<For>) -> Result<(), Infallible> {
        // A loop has no scope of its own in [Liquid], which assigns to the
        // variables of the template.
        //
        // [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/assign.rb#L67
        if self.template.dialect.is_liquid() {
            return walk_mut_self::walk_for(self, node).map(drop);
        }
        self.scoped(node.range(), |this| walk_mut_self::walk_for(this, node).map(drop))
    }

    type WithRet = ();

    fn visit_with(&mut self, node: AstNodeRef<With>) -> Result<(), Infallible> {
        self.scoped(node.range(), |this| walk_mut_self::walk_with(this, node).map(drop))
    }

    type ImportRet = ();

    fn visit_import(&mut self, node: AstNodeRef<Import>) -> Result<(), Infallible> {
        for name in node.names.iter() {
            self.bind(name.range(), BindingKind::Import);
        }
        Ok(())
    }

    type GenericTagRet = ();

    fn visit_generic_tag(&mut self, node: AstNodeRef<GenericTag>) -> Result<(), Infallible> {
        match self.template.hunk(node.name.range()) {
            "set" | "assign" => self.bind_set(node.args.nodes),
            "macro" => {
                if let [arg] = node.args.nodes
                    && let Some(value) = &arg.value
                    && let Expr::Call(call) = value.body()
                {
                    self.bind(call.subject.range(), BindingKind::Macro);
                }
                self.enter_tag("macro", node.range());
            }
            "call" => self.enter_tag("call", node.range()),
            name => {
                // An end tag closes the innermost scope, if it is the scope of
                // its tag.
                if let Some(open) = self.open.last()
                    && let Some(tag) = open.tag
                    && name.strip_prefix("end") == Some(tag)
                {
                    let range = &mut self.scopes[open.scope].range;
                    *range = ByteRange::new(range.start(), node.range().end());
                    self.open.pop();
                }
            }
        }
        Ok(())
    }

    type UnprocessableTagRet = ();

    fn visit_unprocessable_tag(
        &mut self,
        node: AstNodeRef<UnprocessableTag>,
    ) -> Result<(), Infallible> {
        self.bind_from(node.range());
        Ok(())
    }
}
