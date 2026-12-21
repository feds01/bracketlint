//! Contains all of AST definitions for HTML templates.

pub mod bindings;
mod pretty_print;
pub mod template;

pub use bl_utils::tree_writing::{TreeWriter, TreeWriterConfig};
pub use pretty_print::AstTreePrinter;
pub use template::{PairedTag, Template};
