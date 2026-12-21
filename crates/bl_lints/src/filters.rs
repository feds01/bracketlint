//! The filters that a template applies.

use std::convert::Infallible;

use bl_ast::{
    AstNodeRef, AstVisitorMutSelf, ByteRange, Expr, FilteredExpr, GenericTag,
    ast_visitor_mut_self_default_impl, walk_mut_self,
};
use bl_ast_utils::Template;

/// A filter that a template applies.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AppliedFilter {
    /// Where the name of the filter is written.
    pub name: ByteRange,

    /// Whether the filter is applied right to a literal, e.g. `"<br>"|safe`.
    pub to_literal: bool,
}

/// The filters that `template` applies, in a `|`, or in a tag that applies them
/// to its body: `{% filter %}`, or Twig's `{% apply %}`, in the order that they
/// are written.
pub(crate) fn applied_filters(template: Template) -> Vec<AppliedFilter> {
    let mut collector = Collector { template, filters: Vec::new() };
    let Ok(()) = collector.visit_document(template.document);

    // The last filter of a chain is around the others in the tree.
    collector.filters.sort_unstable_by_key(|filter| filter.name.start());
    collector.filters
}

struct Collector<'t> {
    template: Template<'t>,
    filters: Vec<AppliedFilter>,
}

impl AstVisitorMutSelf for Collector<'_> {
    type Error = Infallible;

    ast_visitor_mut_self_default_impl!(hiding: FilteredExpr, GenericTag);

    type FilteredExprRet = ();

    fn visit_filtered_expr(&mut self, node: AstNodeRef<FilteredExpr>) -> Result<(), Infallible> {
        self.filters.push(AppliedFilter {
            name: node.filter.name.range(),
            to_literal: matches!(node.subject.body(), Expr::Lit(_)),
        });
        walk_mut_self::walk_filtered_expr(self, node).map(drop)
    }

    type GenericTagRet = ();

    fn visit_generic_tag(&mut self, node: AstNodeRef<GenericTag>) -> Result<(), Infallible> {
        // The first filter of the tag is parsed as a value, or as a call if it
        // has arguments, that the others are applied to.
        if let "filter" | "apply" = self.template.hunk(node.name.range())
            && let Some(mut first) = node.args.nodes.first().and_then(|arg| arg.value.as_ref())
        {
            loop {
                match first.body() {
                    Expr::FilteredExpr(filtered) => first = &filtered.subject,
                    Expr::Call(call) => first = &call.subject,
                    Expr::Var(_) => {
                        self.filters.push(AppliedFilter { name: first.range(), to_literal: false });
                        break;
                    }
                    _ => break,
                }
            }
        }
        walk_mut_self::walk_generic_tag(self, node).map(drop)
    }
}
