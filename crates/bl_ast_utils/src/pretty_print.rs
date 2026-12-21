//! AST visualisation utilities.
use std::convert::Infallible;

use bl_ast::{self as ast, AstVisitor, SpannedSource, walk};
use bl_utils::tree_writing::TreeNode;
use derive_more::Constructor;

/// Struct implementing [crate::visitor::AstVisitor], for the purpose of
/// transforming the AST tree into a [TreeNode] tree, for visualisation
/// purposes.
#[derive(Constructor)]
pub struct AstTreePrinter<'s> {
    /// The source of the AST.
    source: SpannedSource<'s>,
}

/// Easy way to format a [TreeNode] label with a main label as well as short
/// contents, and a quoting string.
fn labelled(label: impl ToString, contents: impl ToString, quote_str: &str) -> String {
    format!("{} {quote_str}{}{quote_str}", label.to_string(), contents.to_string())
}

/// Ways to build the [TreeNode]s that several AST nodes print.
trait TreeNodeUtils {
    /// The leaf for an `import` or `include` that says whether the template
    /// sees the variables of the one that names it, if it says so.
    fn context_leaf(with_context: Option<bool>) -> Option<TreeNode>;
}

impl TreeNodeUtils for TreeNode {
    fn context_leaf(with_context: Option<bool>) -> Option<TreeNode> {
        with_context.map(|with| Self::leaf(if with { "with context" } else { "without context" }))
    }
}

impl AstTreePrinter<'_> {
    /// The leaf `label` for the text at `markup` after the name of a tag, if
    /// there is any, e.g. after an `{% else %}` or end tag, which Liquid
    /// ignores, see [ast::Dialect::else_and_end_tags_ignore_markup].
    fn markup_leaf(&self, label: &str, markup: Option<ast::ByteRange>) -> Option<TreeNode> {
        markup.map(|range| TreeNode::leaf(labelled(label, self.source.hunk(range), "\"")))
    }
}

impl AstVisitor for AstTreePrinter<'_> {
    type Error = Infallible;

    type IfClauseRet = TreeNode;
    fn visit_if_clause(
        &self,
        node: ast::AstNodeRef<ast::IfClause>,
    ) -> Result<Self::IfClauseRet, Self::Error> {
        let walk::IfClause { condition, clause_body } = walk::walk_if_clause(self, node)?;
        let label = match node.body().kind {
            ast::ClauseKind::If => "if_clause",
            ast::ClauseKind::Elif => "elif_clause",
            ast::ClauseKind::Unless => "unless_clause",
        };

        Ok(TreeNode::branch(
            label,
            vec![
                TreeNode::branch("condition", vec![condition]),
                TreeNode::branch("clause_body", vec![clause_body]),
            ],
        ))
    }

    type DocumentRet = TreeNode;
    fn visit_document(
        &self,
        node: ast::AstNodeRef<ast::Document>,
    ) -> Result<Self::DocumentRet, Self::Error> {
        let walk::Document { document } = walk::walk_document(self, node)?;
        Ok(document)
    }

    type ArgRet = TreeNode;

    fn visit_arg(&self, node: ast::AstNodeRef<ast::Arg>) -> Result<Self::ArgRet, Self::Error> {
        let walk::Arg { name, value } = walk::walk_arg(self, node)?;

        let mut nodes = vec![];

        match node.body().unpack {
            Some(ast::Unpack::Items) => nodes.push(TreeNode::leaf("unpack `*`")),
            Some(ast::Unpack::Pairs) => nodes.push(TreeNode::leaf("unpack `**`")),
            None => {}
        }

        if let Some(name) = name {
            nodes.push(name);
        }

        if let Some(value) = value {
            nodes.push(value);
        }

        Ok(TreeNode::branch("arg", nodes))
    }

    type CommentRet = TreeNode;

    fn visit_comment(
        &self,
        node: ast::AstNodeRef<ast::Comment>,
    ) -> Result<Self::CommentRet, Self::Error> {
        let walk::Comment { block } = walk::walk_comment(self, node)?;
        Ok(block.unwrap_or_else(|| TreeNode::leaf("comment")))
    }

    type CommentBlockRet = TreeNode;

    fn visit_comment_block(
        &self,
        node: ast::AstNodeRef<ast::CommentBlock>,
    ) -> Result<Self::CommentBlockRet, Self::Error> {
        let mut children = vec![];
        children.extend(self.markup_leaf("markup", node.body().markup));
        children.extend(self.markup_leaf("end_markup", node.body().end_markup));

        Ok(TreeNode::branch("comment", children))
    }

    type GenericTagRet = TreeNode;

    fn visit_generic_tag(
        &self,
        node: ast::AstNodeRef<ast::GenericTag>,
    ) -> Result<Self::GenericTagRet, Self::Error> {
        let walk::GenericTag { name, args } = walk::walk_generic_tag(self, node)?;

        Ok(TreeNode::branch("generic_tag", vec![name, TreeNode::branch("args", args)]))
    }

    type WithRet = TreeNode;

    fn visit_with(&self, node: ast::AstNodeRef<ast::With>) -> Result<Self::WithRet, Self::Error> {
        let walk::With { assignments, value, block_body } = walk::walk_with(self, node)?;

        let mut children = vec![TreeNode::branch("assignments", assignments)];
        children.extend(value.map(|value| TreeNode::branch("value", vec![value])));
        if node.body().only {
            children.push(TreeNode::leaf("only"));
        }
        // @@Todo: we should probably not show these if the `kind` is `Set`.
        children.push(block_body);

        Ok(TreeNode::branch("set", children))
    }

    type TextRet = TreeNode;

    fn visit_text(&self, _: ast::AstNodeRef<ast::Text>) -> Result<Self::TextRet, Self::Error> {
        Ok(TreeNode::leaf("text"))
    }

    type RawRet = TreeNode;

    fn visit_raw(&self, node: ast::AstNodeRef<ast::Raw>) -> Result<Self::RawRet, Self::Error> {
        let walk::Raw { block_body } = walk::walk_raw(self, node)?;

        let ast::Raw { name, markup, end_markup, .. } = node.body();

        let mut children = vec![];
        children.extend(self.markup_leaf("markup", *markup));
        children.push(block_body);
        children.extend(self.markup_leaf("end_markup", *end_markup));

        Ok(TreeNode::branch(name.as_ref().to_string(), children))
    }

    type VarRet = TreeNode;

    fn visit_var(&self, node: ast::AstNodeRef<ast::Var>) -> Result<Self::VarRet, Self::Error> {
        let walk::Var { name } = walk::walk_var(self, node)?;

        Ok(TreeNode::branch("var", vec![name]))
    }

    type BoolLitRet = TreeNode;

    fn visit_bool_lit(
        &self,
        node: ast::AstNodeRef<ast::BoolLit>,
    ) -> Result<Self::BoolLitRet, Self::Error> {
        Ok(TreeNode::leaf(labelled("bool_lit", self.source.hunk(node.range()), "")))
    }

    type MacroDefRet = TreeNode;

    fn visit_macro_def(
        &self,
        node: ast::AstNodeRef<ast::MacroDef>,
    ) -> Result<Self::MacroDefRet, Self::Error> {
        let walk::MacroDef { name, args, block_body } = walk::walk_macro_def(self, node)?;

        Ok(TreeNode::branch("macro_def", vec![name, TreeNode::branch("args", args), block_body]))
    }

    type TagRet = TreeNode;

    fn visit_tag(&self, node: ast::AstNodeRef<ast::Tag>) -> Result<Self::TagRet, Self::Error> {
        walk::walk_tag_same_children(self, node)
    }

    type MacroCallExprRet = TreeNode;

    fn visit_macro_call_expr(
        &self,
        node: ast::AstNodeRef<ast::MacroCallExpr>,
    ) -> Result<Self::MacroCallExprRet, Self::Error> {
        let walk::MacroCallExpr { name, namespace, args } = walk::walk_macro_call_expr(self, node)?;

        Ok(TreeNode::branch(
            "macro_call_expr",
            vec![
                name,
                TreeNode::branch("namespace", vec![namespace]),
                TreeNode::branch("args", args),
            ],
        ))
    }

    type LitRet = TreeNode;

    fn visit_lit(&self, node: ast::AstNodeRef<ast::Lit>) -> Result<Self::LitRet, Self::Error> {
        walk::walk_lit_same_children(self, node)
    }

    type BinExprRet = TreeNode;

    fn visit_bin_expr(
        &self,
        node: ast::AstNodeRef<ast::BinExpr>,
    ) -> Result<Self::BinExprRet, Self::Error> {
        let walk::BinExpr { lhs, op, rhs } = walk::walk_bin_expr(self, node)?;

        Ok(TreeNode::branch(
            "bin_expr",
            vec![TreeNode::branch("lhs", vec![lhs]), op, TreeNode::branch("rhs", vec![rhs])],
        ))
    }

    type ExprRet = TreeNode;

    fn visit_expr(&self, node: ast::AstNodeRef<ast::Expr>) -> Result<Self::ExprRet, Self::Error> {
        walk::walk_expr_same_children(self, node)
    }

    type ImportRet = TreeNode;

    fn visit_import(
        &self,
        node: ast::AstNodeRef<ast::Import>,
    ) -> Result<Self::ImportRet, Self::Error> {
        let walk::Import { template, names } = walk::walk_import(self, node)?;

        let mut children =
            vec![TreeNode::branch("template", vec![template]), TreeNode::branch("names", names)];
        children.extend(TreeNode::context_leaf(node.body().with_context));
        Ok(TreeNode::branch("import", children))
    }

    type FilteredExprRet = TreeNode;

    fn visit_filtered_expr(
        &self,
        node: ast::AstNodeRef<ast::FilteredExpr>,
    ) -> Result<Self::FilteredExprRet, Self::Error> {
        let walk::FilteredExpr { subject, filter } = walk::walk_filtered_expr(self, node)?;

        Ok(TreeNode::branch(
            "filtered_expr",
            vec![TreeNode::branch("subject", vec![subject]), filter],
        ))
    }

    type CallExprRet = TreeNode;

    fn visit_call_expr(
        &self,
        node: ast::AstNodeRef<ast::CallExpr>,
    ) -> Result<Self::CallExprRet, Self::Error> {
        let walk::CallExpr { subject, args } = walk::walk_call_expr(self, node)?;

        Ok(TreeNode::branch(
            "call_expr",
            vec![TreeNode::branch("subject", vec![subject]), TreeNode::branch("args", args)],
        ))
    }

    type SuperRet = TreeNode;

    fn visit_super(&self, _: ast::AstNodeRef<ast::Super>) -> Result<Self::SuperRet, Self::Error> {
        Ok(TreeNode::leaf("super"))
    }

    type FloatLitRet = TreeNode;

    fn visit_float_lit(
        &self,
        node: ast::AstNodeRef<ast::FloatLit>,
    ) -> Result<Self::FloatLitRet, Self::Error> {
        Ok(TreeNode::leaf(labelled("float_lit", self.source.hunk(node.range()), "")))
    }

    type BodyRet = TreeNode;

    fn visit_body(&self, node: ast::AstNodeRef<ast::Body>) -> Result<Self::BodyRet, Self::Error> {
        let walk::Body { contents } = walk::walk_body(self, node)?;

        Ok(TreeNode::branch("body", contents))
    }

    type ExtendsRet = TreeNode;

    fn visit_extends(
        &self,
        node: ast::AstNodeRef<ast::Extends>,
    ) -> Result<Self::ExtendsRet, Self::Error> {
        let walk::Extends { template } = walk::walk_extends(self, node)?;
        Ok(TreeNode::branch("extends", vec![template]))
    }

    type LitExprRet = TreeNode;

    fn visit_lit_expr(
        &self,
        node: ast::AstNodeRef<ast::LitExpr>,
    ) -> Result<Self::LitExprRet, Self::Error> {
        let walk::LitExpr { lit } = walk::walk_lit_expr(self, node)?;

        Ok(TreeNode::branch("lit_expr", vec![lit]))
    }

    type BreakRet = TreeNode;

    fn visit_break(&self, _: ast::AstNodeRef<ast::Break>) -> Result<Self::BreakRet, Self::Error> {
        Ok(TreeNode::leaf("break"))
    }

    type IncludeRet = TreeNode;

    fn visit_include(
        &self,
        node: ast::AstNodeRef<ast::Include>,
    ) -> Result<Self::IncludeRet, Self::Error> {
        let walk::Include { template, context } = walk::walk_include(self, node)?;

        let mut children = vec![template, TreeNode::branch("context", context)];
        children.extend(TreeNode::context_leaf(node.body().with_context));

        let label = if node.body().relative { "include_relative" } else { "include" };
        Ok(TreeNode::branch(label, children))
    }

    type IntLitRet = TreeNode;

    fn visit_int_lit(
        &self,
        node: ast::AstNodeRef<ast::IntLit>,
    ) -> Result<Self::IntLitRet, Self::Error> {
        Ok(TreeNode::leaf(labelled("int_lit", self.source.hunk(node.range()), "")))
    }

    type UnaryExprRet = TreeNode;

    fn visit_unary_expr(
        &self,
        node: ast::AstNodeRef<ast::UnaryExpr>,
    ) -> Result<Self::UnaryExprRet, Self::Error> {
        let walk::UnaryExpr { op, expr } = walk::walk_unary_expr(self, node)?;

        Ok(TreeNode::branch("unary_expr", vec![op, expr]))
    }

    type NameRet = TreeNode;

    fn visit_name(&self, node: ast::AstNodeRef<ast::Name>) -> Result<Self::NameRet, Self::Error> {
        Ok(TreeNode::leaf(labelled("name", self.source.hunk(node.range()), "\"")))
    }

    type StrLitRet = TreeNode;

    fn visit_str_lit(
        &self,
        node: ast::AstNodeRef<ast::StrLit>,
    ) -> Result<Self::StrLitRet, Self::Error> {
        Ok(TreeNode::leaf(labelled("str_lit", self.source.hunk(node.range()), "")))
    }

    type PathExprRet = TreeNode;

    fn visit_path_expr(
        &self,
        node: ast::AstNodeRef<ast::PathExpr>,
    ) -> Result<Self::PathExprRet, Self::Error> {
        Ok(TreeNode::leaf(labelled("path", self.source.hunk(node.range()), "")))
    }

    type ArrayExprRet = TreeNode;

    fn visit_array_expr(
        &self,
        node: ast::AstNodeRef<ast::ArrayExpr>,
    ) -> Result<Self::ArrayExprRet, Self::Error> {
        let walk::ArrayExpr { children } = walk::walk_array_expr(self, node)?;

        Ok(TreeNode::branch("array_expr", children))
    }

    type SliceExprRet = TreeNode;

    fn visit_slice_expr(
        &self,
        node: ast::AstNodeRef<ast::SliceExpr>,
    ) -> Result<Self::SliceExprRet, Self::Error> {
        let walk::SliceExpr { start, stop, step } = walk::walk_slice_expr(self, node)?;

        let parts = [("start", start), ("stop", stop), ("step", step)];
        let children = parts
            .into_iter()
            .filter_map(|(label, part)| part.map(|part| TreeNode::branch(label, vec![part])))
            .collect();

        Ok(TreeNode::branch("slice_expr", children))
    }

    type ArrowExprRet = TreeNode;

    fn visit_arrow_expr(
        &self,
        node: ast::AstNodeRef<ast::ArrowExpr>,
    ) -> Result<Self::ArrowExprRet, Self::Error> {
        let walk::ArrowExpr { params, expr } = walk::walk_arrow_expr(self, node)?;

        Ok(TreeNode::branch(
            "arrow_expr",
            vec![TreeNode::branch("params", params), TreeNode::branch("expr", vec![expr])],
        ))
    }

    type CondExprRet = TreeNode;

    fn visit_cond_expr(
        &self,
        node: ast::AstNodeRef<ast::CondExpr>,
    ) -> Result<Self::CondExprRet, Self::Error> {
        let walk::CondExpr { condition, then, otherwise } = walk::walk_cond_expr(self, node)?;

        let mut children = vec![
            TreeNode::branch("condition", vec![condition]),
            TreeNode::branch("then", vec![then]),
        ];
        if let Some(otherwise) = otherwise {
            children.push(TreeNode::branch("otherwise", vec![otherwise]));
        }

        Ok(TreeNode::branch("cond_expr", children))
    }

    type MappingExprRet = TreeNode;

    fn visit_mapping_expr(
        &self,
        node: ast::AstNodeRef<ast::MappingExpr>,
    ) -> Result<Self::MappingExprRet, Self::Error> {
        let walk::MappingExpr { pairs } = walk::walk_mapping_expr(self, node)?;

        Ok(TreeNode::branch("mapping_expr", pairs))
    }

    type PairRet = TreeNode;

    fn visit_pair(&self, node: ast::AstNodeRef<ast::Pair>) -> Result<Self::PairRet, Self::Error> {
        let walk::Pair { key, value } = walk::walk_pair(self, node)?;

        let mut children = vec![TreeNode::branch("key", vec![key])];
        if let Some(value) = value {
            children.push(TreeNode::branch("value", vec![value]));
        }

        Ok(TreeNode::branch("pair", children))
    }

    type TupleExprRet = TreeNode;

    fn visit_tuple_expr(
        &self,
        node: ast::AstNodeRef<ast::TupleExpr>,
    ) -> Result<Self::TupleExprRet, Self::Error> {
        let walk::TupleExpr { children } = walk::walk_tuple_expr(self, node)?;

        Ok(TreeNode::branch("tuple_expr", children))
    }

    type UnaryOpRet = TreeNode;

    fn visit_unary_op(
        &self,
        node: ast::AstNodeRef<ast::UnaryOp>,
    ) -> Result<Self::UnaryOpRet, Self::Error> {
        Ok(TreeNode::leaf(format!("unary operator `{}`", node.body())))
    }

    type VarExprRet = TreeNode;

    fn visit_var_expr(
        &self,
        node: ast::AstNodeRef<ast::VarExpr>,
    ) -> Result<Self::VarExprRet, Self::Error> {
        let walk::VarExpr { name } = walk::walk_var_expr(self, node)?;

        Ok(TreeNode::branch("var_expr", vec![name]))
    }

    type BlockRet = TreeNode;

    fn visit_block(
        &self,
        node: ast::AstNodeRef<ast::Block>,
    ) -> Result<Self::BlockRet, Self::Error> {
        let walk::Block { label, block_body, end_label } = walk::walk_block(self, node)?;

        let mut children = label.into_iter().collect::<Vec<_>>();
        if node.body().scoped {
            children.push(TreeNode::leaf("scoped"));
        }
        if node.body().required {
            children.push(TreeNode::leaf("required"));
        }
        children.push(block_body);
        children.extend(end_label.map(|name| TreeNode::branch("end_label", vec![name])));

        Ok(TreeNode::branch("block", children))
    }

    type BlockShortcutRet = TreeNode;

    fn visit_block_shortcut(
        &self,
        node: ast::AstNodeRef<ast::BlockShortcut>,
    ) -> Result<Self::BlockShortcutRet, Self::Error> {
        let walk::BlockShortcut { label, value } = walk::walk_block_shortcut(self, node)?;

        Ok(TreeNode::branch("block_shortcut", vec![label, TreeNode::branch("value", vec![value])]))
    }

    type BinOpRet = TreeNode;

    fn visit_bin_op(
        &self,
        node: ast::AstNodeRef<ast::BinOp>,
    ) -> Result<Self::BinOpRet, Self::Error> {
        Ok(TreeNode::leaf(format!("operator `{}`", node.body())))
    }

    type IfRet = TreeNode;

    fn visit_if(&self, node: ast::AstNodeRef<ast::If>) -> Result<Self::IfRet, Self::Error> {
        let walk::If { clauses, otherwise, late } = walk::walk_if(self, node)?;

        let mut children = vec![TreeNode::branch("clauses", clauses)];

        if let Some(otherwise) = otherwise {
            children.push(TreeNode::branch("otherwise", vec![otherwise]));
        }

        if !late.is_empty() {
            children.push(TreeNode::branch("late", late));
        }

        children.extend(self.markup_leaf("else_markup", node.body().else_markup));
        children.extend(self.markup_leaf("end_markup", node.body().end_markup));

        Ok(TreeNode::branch("if", children))
    }

    type ForRet = TreeNode;

    fn visit_for(&self, node: ast::AstNodeRef<ast::For>) -> Result<Self::ForRet, Self::Error> {
        let walk::For { target, iterator, guard, loop_body, loop_empty, reverse_modifier, params } =
            walk::walk_for(self, node)?;

        let mut children = vec![
            TreeNode::branch("target", vec![target]),
            TreeNode::branch("iterator", vec![iterator]),
        ];

        if !params.is_empty() {
            children.push(TreeNode::branch("params", params));
        }

        children.push(TreeNode::branch("loop_body", vec![loop_body]));

        if let Some(loop_empty) = loop_empty {
            children.push(TreeNode::branch("loop_empty", vec![loop_empty]));
        }

        if reverse_modifier.is_some() {
            children.push(TreeNode::leaf("reversed"));
        }

        if let Some(guard) = guard {
            children.push(TreeNode::branch("guard", vec![guard]));
        }

        if node.body().recursive {
            children.push(TreeNode::leaf("recursive"));
        }

        children.extend(self.markup_leaf("empty_markup", node.body().empty_markup));
        children.extend(self.markup_leaf("end_markup", node.body().end_markup));

        let label = match node.body().kind {
            ast::LoopKind::For => "for",
            ast::LoopKind::TableRow => "tablerow",
        };

        Ok(TreeNode::branch(label, children))
    }

    type CaseRet = TreeNode;

    fn visit_case(&self, node: ast::AstNodeRef<ast::Case>) -> Result<Self::CaseRet, Self::Error> {
        let walk::Case { subject, leading, branches, otherwise, late } =
            walk::walk_case(self, node)?;

        let mut children = vec![
            TreeNode::branch("subject", vec![subject]),
            TreeNode::branch("leading", vec![leading]),
            TreeNode::branch("branches", branches),
        ];

        if let Some(otherwise) = otherwise {
            children.push(TreeNode::branch("otherwise", vec![otherwise]));
        }

        if !late.is_empty() {
            children.push(TreeNode::branch("late", late));
        }

        children.extend(self.markup_leaf("end_markup", node.body().end_markup));

        Ok(TreeNode::branch("case", children))
    }

    type LateClauseRet = TreeNode;

    fn visit_late_clause(
        &self,
        node: ast::AstNodeRef<ast::LateClause>,
    ) -> Result<Self::LateClauseRet, Self::Error> {
        let walk::LateClause { values, clause_body } = walk::walk_late_clause(self, node)?;

        let mut children = vec![];
        if !values.is_empty() {
            children.push(TreeNode::branch("values", values));
        }
        children.push(TreeNode::branch("clause_body", vec![clause_body]));

        Ok(TreeNode::branch(format!("late_{}", node.body().name.as_ref()), children))
    }

    type GuardRet = TreeNode;

    fn visit_guard(
        &self,
        node: ast::AstNodeRef<ast::Guard>,
    ) -> Result<Self::GuardRet, Self::Error> {
        let walk::Guard { name, guard_body, otherwise } = walk::walk_guard(self, node)?;

        let mut children = vec![
            TreeNode::leaf(node.body().kind.as_str()),
            name,
            TreeNode::branch("guard_body", vec![guard_body]),
        ];

        if let Some(otherwise) = otherwise {
            children.push(TreeNode::branch("otherwise", vec![otherwise]));
        }

        Ok(TreeNode::branch("guard", children))
    }

    type RenderRet = TreeNode;

    fn visit_render(
        &self,
        node: ast::AstNodeRef<ast::Render>,
    ) -> Result<Self::RenderRet, Self::Error> {
        let walk::Render { template, with_value, for_value, alias, args } =
            walk::walk_render(self, node)?;

        let mut children = vec![TreeNode::branch("template", vec![template])];
        children.extend(with_value.map(|value| TreeNode::branch("with", vec![value])));
        children.extend(for_value.map(|value| TreeNode::branch("for", vec![value])));
        children.extend(alias.map(|alias| TreeNode::branch("as", vec![alias])));

        if !args.is_empty() {
            children.push(TreeNode::branch("args", args));
        }

        Ok(TreeNode::branch("render", children))
    }

    type CaptureRet = TreeNode;

    fn visit_capture(
        &self,
        node: ast::AstNodeRef<ast::Capture>,
    ) -> Result<Self::CaptureRet, Self::Error> {
        let walk::Capture { name, block_body } = walk::walk_capture(self, node)?;

        let mut children = vec![name, block_body];
        children.extend(self.markup_leaf("end_markup", node.body().end_markup));

        Ok(TreeNode::branch("capture", children))
    }

    type LiquidTagRet = TreeNode;

    fn visit_liquid_tag(
        &self,
        node: ast::AstNodeRef<ast::LiquidTag>,
    ) -> Result<Self::LiquidTagRet, Self::Error> {
        let walk::LiquidTag { block_body } = walk::walk_liquid_tag(self, node)?;
        Ok(TreeNode::branch("liquid", vec![block_body]))
    }

    type WhenRet = TreeNode;

    fn visit_when(&self, node: ast::AstNodeRef<ast::When>) -> Result<Self::WhenRet, Self::Error> {
        let walk::When { values, clause_body } = walk::walk_when(self, node)?;

        Ok(TreeNode::branch(
            "when",
            vec![
                TreeNode::branch("values", values),
                TreeNode::branch("clause_body", vec![clause_body]),
            ],
        ))
    }

    type AssignmentRet = TreeNode;

    fn visit_assignment(
        &self,
        node: ast::AstNodeRef<ast::Assignment>,
    ) -> Result<Self::AssignmentRet, Self::Error> {
        let walk::Assignment { name, value } = walk::walk_assignment(self, node)?;

        Ok(TreeNode::branch("assignment", vec![name, value]))
    }

    type ContinueRet = TreeNode;

    fn visit_continue(
        &self,
        _: ast::AstNodeRef<ast::Continue>,
    ) -> Result<Self::ContinueRet, Self::Error> {
        Ok(TreeNode::leaf("continue"))
    }

    type StatementRet = TreeNode;

    fn visit_statement(
        &self,
        node: ast::AstNodeRef<ast::Statement>,
    ) -> Result<Self::StatementRet, Self::Error> {
        walk::walk_statement_same_children(self, node)
    }

    type InlineRet = TreeNode;

    fn visit_inline(
        &self,
        node: ast::AstNodeRef<ast::Inline>,
    ) -> Result<Self::InlineRet, Self::Error> {
        let walk::Inline { expr } = walk::walk_inline(self, node)?;
        Ok(TreeNode::branch("inline", vec![expr]))
    }

    type AccessExprRet = TreeNode;

    fn visit_access_expr(
        &self,
        node: ast::AstNodeRef<ast::AccessExpr>,
    ) -> Result<Self::AccessExprRet, Self::Error> {
        let walk::AccessExpr { subject, field } = walk::walk_access_expr(self, node)?;
        Ok(TreeNode::branch(
            "access_expr",
            vec![
                TreeNode::branch("subject", vec![subject]),
                TreeNode::branch("field", vec![field]),
            ],
        ))
    }

    type IndexExprRet = TreeNode;

    fn visit_index_expr(
        &self,
        node: ast::AstNodeRef<ast::IndexExpr>,
    ) -> Result<Self::IndexExprRet, Self::Error> {
        let walk::IndexExpr { subject, index } = walk::walk_index_expr(self, node)?;
        Ok(TreeNode::branch(
            "index_expr",
            vec![
                TreeNode::branch("subject", vec![subject]),
                TreeNode::branch("index", vec![index]),
            ],
        ))
    }

    type LookupExprRet = TreeNode;

    fn visit_lookup_expr(
        &self,
        node: ast::AstNodeRef<ast::LookupExpr>,
    ) -> Result<Self::LookupExprRet, Self::Error> {
        let walk::LookupExpr { name } = walk::walk_lookup_expr(self, node)?;
        Ok(TreeNode::branch("lookup_expr", vec![name]))
    }

    type RangeExprRet = TreeNode;

    fn visit_range_expr(
        &self,
        node: ast::AstNodeRef<ast::RangeExpr>,
    ) -> Result<Self::RangeExprRet, Self::Error> {
        let walk::RangeExpr { start, end } = walk::walk_range_expr(self, node)?;
        Ok(TreeNode::branch(
            "range_expr",
            vec![TreeNode::branch("start", vec![start]), TreeNode::branch("end", vec![end])],
        ))
    }

    type UnparsedExprRet = TreeNode;

    fn visit_unparsed_expr(
        &self,
        node: ast::AstNodeRef<ast::UnparsedExpr>,
    ) -> Result<Self::UnparsedExprRet, Self::Error> {
        Ok(TreeNode::leaf(labelled("unparsed_expr", self.source.hunk(node.range()), "`")))
    }

    type NilLitRet = TreeNode;

    fn visit_nil_lit(
        &self,
        node: ast::AstNodeRef<ast::NilLit>,
    ) -> Result<Self::NilLitRet, Self::Error> {
        Ok(TreeNode::leaf(labelled("nil_lit", self.source.hunk(node.range()), "")))
    }

    type EmptyLitRet = TreeNode;

    fn visit_empty_lit(
        &self,
        node: ast::AstNodeRef<ast::EmptyLit>,
    ) -> Result<Self::EmptyLitRet, Self::Error> {
        Ok(TreeNode::leaf(labelled("empty_lit", self.source.hunk(node.range()), "")))
    }

    type FilterRet = TreeNode;

    fn visit_filter(
        &self,
        node: ast::AstNodeRef<ast::Filter>,
    ) -> Result<Self::FilterRet, Self::Error> {
        let walk::Filter { name, args } = walk::walk_filter(self, node)?;
        Ok(TreeNode::branch("filter", vec![name, TreeNode::branch("args", args)]))
    }

    type ForTargetRet = TreeNode;

    fn visit_for_target(
        &self,
        node: ast::AstNodeRef<ast::ForTarget>,
    ) -> Result<Self::ForTargetRet, Self::Error> {
        let walk::ForTarget { items } = walk::walk_for_target(self, node)?;
        let length = items.len();

        // For 1, just get the item, otherwise create a branch.
        Ok(if length == 1 {
            items.into_iter().next().unwrap()
        } else {
            TreeNode::branch("for_target", items)
        })
    }

    type UnprocessableTagRet = TreeNode;

    fn visit_unprocessable_tag(
        &self,
        _: ast::AstNodeRef<ast::UnprocessableTag>,
    ) -> Result<Self::UnprocessableTagRet, Self::Error> {
        Ok(TreeNode::leaf("unprocessable_tag"))
    }
}
