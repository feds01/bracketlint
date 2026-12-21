//! The [DEPRECATED_TAG] rule.

use std::convert::Infallible;

use bl_ast::{
    AstNodeRef, AstVisitorMutSelf, ByteRange, Expr, GenericTag, Include,
    ast_visitor_mut_self_default_impl, walk_mut_self,
};
use bl_ast_utils::Template;

use crate::{Findings, Rule, registry::declare_rule};

declare_rule! {
    /// ## What it does
    /// Checks for a tag that the template's dialect has deprecated: Liquid's
    /// `{% include %}`, and Twig's `{% sandbox %}`.
    ///
    /// ## Why is this bad?
    /// A later version of the engine can remove the tag. Liquid deprecated
    /// `{% include %}` because the template that it renders can read and
    /// change all the variables of its parent, which makes both hard to follow.
    ///
    /// Jekyll has its own `{% include %}`, which isn't deprecated, and names a
    /// file without quotes, so this rule only checks one whose file is in
    /// quotes.
    ///
    /// ## Example
    /// ```liquid
    /// {% include "card" %}
    /// ```
    ///
    /// Use instead:
    /// ```liquid
    /// {% render "card", product: product %}
    /// ```
    ///
    /// ## References
    /// - [Liquid: `include`](https://shopify.github.io/liquid/tags/template/#include)
    /// - [Twig: `sandbox`](https://twig.symfony.com/doc/3.x/tags/sandbox.html)
    pub DEPRECATED_TAG: "deprecated-tag",
    suspicious,
    warn,
    "a tag that the template's dialect has deprecated"
}

/// Report each tag of `template` that its dialect has deprecated, see
/// [bl_ast::Dialect::deprecated_tag].
pub(crate) fn check(template: Template, findings: &mut Findings) {
    let mut tags = Tags { template, deprecated: Vec::new() };
    let Ok(()) = tags.visit_document(template.document);

    for (name, range, instead) in tags.deprecated {
        let span = template.span(range);
        findings.add(Rule::DeprecatedTag, span, |report| {
            report
                .title(format!("{} has deprecated `{{% {name} %}}`", template.dialect.title()))
                .add_labelled_span(span, "deprecated tag")
                .add_help(instead);
        });
    }
}

/// Collects the deprecated tags of a template: the name of each, where it is,
/// and what to use instead.
struct Tags<'t> {
    template: Template<'t>,
    deprecated: Vec<(&'t str, ByteRange, &'static str)>,
}

impl<'t> Tags<'t> {
    fn check(&mut self, name: &'t str, range: ByteRange) {
        if let Some(instead) = self.template.dialect.deprecated_tag(name) {
            self.deprecated.push((name, range, instead));
        }
    }
}

impl AstVisitorMutSelf for Tags<'_> {
    type Error = Infallible;

    ast_visitor_mut_self_default_impl!(hiding: GenericTag, Include);

    type GenericTagRet = ();

    fn visit_generic_tag(&mut self, node: AstNodeRef<GenericTag>) -> Result<(), Infallible> {
        self.check(self.template.hunk(node.name.range()), node.range());
        walk_mut_self::walk_generic_tag(self, node).map(drop)
    }

    type IncludeRet = ();

    fn visit_include(&mut self, node: AstNodeRef<Include>) -> Result<(), Infallible> {
        // A [Jekyll] `{% include %}` names a file without quotes.
        //
        // [Jekyll]: https://jekyllrb.com/docs/includes/
        if matches!(node.template.body(), Expr::Lit(_)) {
            self.check("include", node.range());
        }
        Ok(())
    }
}
