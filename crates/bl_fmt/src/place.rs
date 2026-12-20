//! Where the tags go in a template that outputs text, whose source between them
//! is copied as it is, see [Markup::Text](bl_workspace::config::Markup::Text).

use bl_ast::{ByteRange, Dialect};

/// What a formatted tag takes the place of in the source.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    /// Where the source that the tag takes the place of starts and ends, with
    /// the spaces around the tag that a line break takes the place of.
    pub(crate) start: usize,
    pub(crate) end: usize,

    /// Whether a line break goes before the tag, and after it. The tag gets a
    /// `-` on that side, which trims the line break, so that the template
    /// outputs the same.
    pub(crate) breaks_before: bool,
    pub(crate) breaks_after: bool,
}

impl Place {
    /// The place of a tag that stays where it is in the source, at `tag`.
    pub(crate) fn in_source(tag: ByteRange) -> Self {
        Self { start: tag.start(), end: tag.end() + 1, breaks_before: false, breaks_after: false }
    }

    /// The place of the tag at `tag` in `source` on a line of its own, where
    /// `next` is the tag after it, if any.
    ///
    /// No line break goes on a side where the tag already starts or ends a
    /// line, or where a `-` would also trim whitespace that is output, e.g.
    /// before the tag in `a {% if b %}`.
    pub(crate) fn on_own_line(
        tag: ByteRange,
        next: Option<ByteRange>,
        source: &str,
        dialect: Dialect,
    ) -> Self {
        let mut place = Self::in_source(tag);

        // Only a `-` trims a line break, which [Jinja], [Liquid], [Nunjucks] and
        // [Twig] have, and Django doesn't.
        //
        // [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#whitespace-control
        // [Liquid]: https://shopify.github.io/liquid/basics/whitespace/
        // [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#whitespace-control
        // [Twig]: https://twig.symfony.com/doc/3.x/templates.html#whitespace-control
        if !dialect.trim_markers().contains(&'-') {
            return place;
        }

        // The markers next to the delimiters of a tag, which are two bytes wide.
        let opening = |tag: ByteRange| source[tag.start() + 2..].chars().next();
        let closing = |tag: ByteRange| source[..tag.end() - 1].chars().next_back();

        // A `-` that ends the tag before this one doesn't count, as it may not
        // trim: [Nunjucks] ignores that of a `{% set x -%}` block.
        //
        // [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L505-L518
        let before = source[..place.start].trim_end_matches(SPACES);
        if can_break(before.len() < place.start, before.chars().next_back(), [opening(tag), None]) {
            place.start = before.len();
            place.breaks_before = true;
        }

        let after = source[place.end..].trim_start_matches(SPACES);
        let after_start = source.len() - after.len();
        let next = next.filter(|next| next.start() == after_start).and_then(opening);
        if can_break(place.end < after_start, after.chars().next(), [closing(tag), next]) {
            place.end = after_start;
            place.breaks_after = true;
        }

        place
    }
}

/// The spaces that can be between a tag and the rest of its line.
const SPACES: [char; 2] = [' ', '\t'];

/// Whether a line break that a `-` trims can go between a tag and `beyond`, the
/// character before or after it, without changing what the template outputs.
/// `spaces` is whether there are spaces between them, and `markers` are those
/// next to the spaces, which trim them.
fn can_break(spaces: bool, beyond: Option<char>, markers: [Option<char>; 2]) -> bool {
    match beyond {
        // The tag already starts or ends a line, or the template.
        None | Some('\n' | '\r') => false,

        // All of the whitespace here is trimmed as it is.
        _ if markers.contains(&Some('-')) => true,

        // The `~` of [Twig] trims spaces, but not line breaks.
        //
        // [Twig]: https://twig.symfony.com/doc/3.x/templates.html#whitespace-control
        Some(c) => (!spaces || markers.contains(&Some('~'))) && !can_be_trimmed(c),
    }
}

/// Whether a `-` trims `c` in the engine of any dialect. Each trims what its
/// language takes for whitespace: Python in [Jinja], JavaScript in [LiquidJS]
/// and [Nunjucks], Ruby in [Liquid], and PHP in [Twig]. These are all of those
/// characters, e.g. a non-breaking space, and a few more.
///
/// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/lexer.py#L736-L738
/// [LiquidJS]: https://github.com/harttle/liquidjs/blob/v10.31.0/src/parser/whitespace-ctrl.ts#L26-L39
/// [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L1285-L1303
/// [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/block_body.rb#L178-L190
/// [Twig]: https://github.com/twigphp/Twig/blob/v3.30.0/src/Lexer.php#L289-L298
fn can_be_trimmed(c: char) -> bool {
    c.is_whitespace() || c.is_control() || matches!(c, '\u{180E}' | '\u{FEFF}')
}

#[cfg(test)]
mod tests {
    use super::can_break;

    #[test]
    fn breaks_next_to_text() {
        assert!(can_break(false, Some('a'), [None, None]));
        assert!(can_break(false, Some('}'), [None, Some('+')]));
    }

    #[test]
    fn no_break_at_the_end_of_a_line() {
        for beyond in [None, Some('\n'), Some('\r')] {
            assert!(!can_break(false, beyond, [None, None]), "{beyond:?}");
            assert!(!can_break(true, beyond, [Some('-'), None]), "{beyond:?}");
        }
    }

    #[test]
    fn no_break_that_trims_whitespace_that_is_output() {
        assert!(!can_break(true, Some('a'), [None, None]));
        for c in ['\u{A0}', '\u{B}', '\0', '\u{1C}', '\u{180E}', '\u{2028}', '\u{FEFF}'] {
            assert!(!can_break(false, Some(c), [None, None]), "{c:?}");
            assert!(!can_break(false, Some(c), [Some('~'), None]), "{c:?}");
        }
    }

    #[test]
    fn breaks_where_whitespace_is_trimmed_already() {
        for markers in [[Some('-'), None], [None, Some('-')]] {
            assert!(can_break(true, Some('a'), markers), "{markers:?}");
            assert!(can_break(false, Some('\u{A0}'), markers), "{markers:?}");
        }
        assert!(can_break(true, Some('a'), [Some('~'), None]));
    }
}
