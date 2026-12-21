//! The rules, each declared in a module of its own with
//! [declare_rule](crate::registry::declare_rule), as clippy declares its lints.
//! The parser checks some of them as it reads a template, and reports its
//! warnings as them. The rest are checked on the template's tree, by
//! [crate::check], with the `check` function of their modules.

pub mod autoescape_off;
pub mod clause_after_else;
pub mod content_outside_blocks;
pub mod deprecated_filter;
pub mod deprecated_tag;
pub mod duplicate_block;
pub mod extends_not_first;
pub mod foreign_comment;
pub mod foreign_loop_variable;
pub mod foreign_tag;
pub mod ignored_markup;
pub mod invalid_suppression;
pub mod lax_markup;
pub mod string_block_label;
pub mod unescaped_output;
pub mod unknown_filter;
pub mod unknown_tag;
pub mod unused_import;
pub mod unused_load;
pub mod unused_macro;
pub mod unused_variable;
