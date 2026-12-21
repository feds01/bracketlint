//! Options for the formatter.

use bl_workspace::config::{Layout, Markup};

/// Various options for the formatter.
#[derive(Debug, Clone, Copy)]
pub struct FormatterOptions {
    /// The size of the indent in spaces.
    pub indent_size: u8,

    /// What the template outputs, which decides what the formatter can change
    /// between its tags.
    pub markup: Markup,

    /// Where the tags of the blocks go in a template that outputs text.
    pub layout: Layout,
}

impl Default for FormatterOptions {
    fn default() -> Self {
        Self { indent_size: 4, markup: Markup::default(), layout: Layout::default() }
    }
}
