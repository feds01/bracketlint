//! The separators of the arguments of filters and tags, which the formatter
//! spaces as the dialect's docs write them, e.g. `f: a, b` in Liquid.

use std::{convert::Infallible, iter};

use bl_ast::{
    AstNode, AstNodeRef, AstVisitorMutSelf, ByteRange, Dialect, SpannedSource,
    ast_visitor_mut_self_default_impl, walk_mut_self,
};

/// The separators in a tag or a `{{ }}` that aren't spaced as the dialect's
/// docs write them, with a space after each and none before it, e.g. the
/// `:` of `join:", "` and the `,` of `"card" ,title`. A separator is spaced
/// only when there is nothing but whitespace around it, so that formatting
/// changes the tag only in its whitespace, and none of it is a line break,
/// so that a tag with an argument on each line keeps them there.
pub(crate) struct Separators<'s> {
    source: SpannedSource<'s>,
    dialect: Dialect,

    /// The range of each separator with the whitespace around it.
    gaps: Vec<ByteRange>,
}

impl<'s> Separators<'s> {
    pub(crate) fn new(source: SpannedSource<'s>, dialect: Dialect) -> Self {
        Self { source, dialect, gaps: vec![] }
    }

    /// The source at `range`, which holds the nodes that have been visited,
    /// with each of their separators spaced, or `None` if each one already is.
    pub(crate) fn spaced(mut self, range: ByteRange) -> Option<String> {
        if self.gaps.is_empty() {
            return None;
        }

        // A separator of a node is found before those of its children, which
        // can come before it, e.g. the `:` of a named argument of a filter.
        self.gaps.sort_unstable_by_key(ByteRange::start);

        let (source, mut from) = (self.source.source, range.start());
        let mut spaced = String::with_capacity(range.len() + self.gaps.len());
        for gap in self.gaps {
            spaced.push_str(&source[from..gap.start()]);
            spaced.push_str(source[gap.start()..=gap.end()].trim_ascii());
            spaced.push(' ');
            from = gap.end() + 1;
        }

        spaced.push_str(&source[from..=range.end()]);
        Some(spaced)
    }

    /// Space the `separator` between `before` and `after`, if there is nothing
    /// else between them but whitespace on the same line, and it isn't spaced
    /// yet.
    fn space(&mut self, before: ByteRange, after: ByteRange, separator: &str) {
        let Some(between) = self.source.source.get(before.end() + 1..after.start()) else {
            return;
        };

        // Only ASCII whitespace is whitespace here, as for [Liquid's lexer], so
        // that a separator next to another space, e.g. a non-breaking one, is
        // kept as it is written.
        //
        // [Liquid's lexer]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/lexer.rb#L31
        if between.trim_ascii() == separator
            && !between.contains('\n')
            && between.strip_prefix(separator) != Some(" ")
        {
            self.gaps.push(ByteRange::new(before.end() + 1, after.start() - 1));
        }
    }

    /// Space the separators of `args`, which come after `before`: `first`
    /// before the first argument and `,` before each other one, and the `:`
    /// of each that is named.
    fn space_args(&mut self, before: ByteRange, first: &str, args: &[AstNode<bl_ast::Arg>]) {
        let previous = iter::once((before, first)).chain(args.iter().map(|arg| (arg.range(), ",")));
        for ((before, separator), arg) in previous.zip(args) {
            self.space(before, arg.range(), separator);

            if let (Some(name), Some(value)) = (arg.name, arg.value) {
                self.space(name.range(), value.range(), ":");
            }
        }
    }
}

impl AstVisitorMutSelf for Separators<'_> {
    type Error = Infallible;

    ast_visitor_mut_self_default_impl!(hiding: Filter, Render, Include);

    type FilterRet = ();

    fn visit_filter(
        &mut self,
        node: AstNodeRef<bl_ast::Filter>,
    ) -> Result<Self::FilterRet, Self::Error> {
        // A filter's arguments can be spaced in [Liquid], whose docs write
        // `f: a, b`, but not in [Django], which reads one right after its `:`.
        //
        // [Liquid]: https://shopify.github.io/liquid/filters/replace/
        // [Django]: https://github.com/django/django/blob/6.1.2/django/template/base.py#L718-L734
        if self.dialect.filter_args_can_be_spaced() {
            let bl_ast::Filter { name, args } = node.body();
            self.space_args(name.range(), ":", args);
        }

        walk_mut_self::walk_filter(self, node)?;
        Ok(())
    }

    type RenderRet = ();

    /// A Liquid [`render`], whose docs write its arguments `"card", a: 1`,
    /// after its template, and its value and alias if it has them.
    ///
    /// [`render`]: https://shopify.github.io/liquid/tags/template/#render-parameters
    fn visit_render(
        &mut self,
        node: AstNodeRef<bl_ast::Render>,
    ) -> Result<Self::RenderRet, Self::Error> {
        let bl_ast::Render { template, with_value, for_value, alias, args } = node.body();

        let value = with_value.or(*for_value).map(|value| value.range());
        let before = alias.map(|alias| alias.range()).or(value).unwrap_or(template.range());
        self.space_args(before, ",", args);

        walk_mut_self::walk_render(self, node)?;
        Ok(())
    }

    type IncludeRet = ();

    fn visit_include(
        &mut self,
        node: AstNodeRef<bl_ast::Include>,
    ) -> Result<Self::IncludeRet, Self::Error> {
        // An `include` takes its arguments as a `render` does in [Liquid], e.g.
        // `{% include "card", a: 1 %}`. Jekyll's `name=value` ones are kept as
        // they are written.
        //
        // [Liquid]: https://shopify.github.io/liquid/tags/template/#render-parameters
        if self.dialect.requires_comma_separated_args() {
            let bl_ast::Include { template, context, .. } = node.body();
            self.space_args(template.range(), ",", context);
        }

        walk_mut_self::walk_include(self, node)?;
        Ok(())
    }
}
