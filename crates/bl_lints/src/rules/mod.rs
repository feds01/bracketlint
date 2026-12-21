//! The rules, each declared in a module of its own with
//! [declare_rule](crate::registry::declare_rule), as clippy declares its lints.
//! The parser checks some of them as it reads a template, and the rest are
//! checked on the template's tree, by [crate::check].

pub mod clause_after_else;
pub mod content_outside_blocks;
pub mod duplicate_block;
pub mod extends_not_first;
pub mod foreign_comment;
pub mod foreign_loop_variable;
pub mod foreign_tag;
pub mod ignored_markup;
pub mod invalid_suppression;
pub mod lax_markup;
pub mod string_block_label;
pub mod unknown_filter;
pub mod unknown_tag;

use bl_ast::{AstNode, Statement, Tag};

use crate::Template;

/// The statements at the top of `template`, and the index of its
/// `{% extends %}` among them, if it extends another template. Its
/// `{% extends %}` has to be at its top, which the rules on a template that
/// extends another look at.
pub(crate) fn extends<'a>(
    template: Template<'a>,
) -> Option<(&'a [AstNode<'a, Statement<'a>>], usize)> {
    let statements = template.document.document.contents.nodes;
    let extends = statements
        .iter()
        .position(|statement| matches!(statement.body(), Statement::Tag(Tag::Extends(_))))?;
    Some((statements, extends))
}
