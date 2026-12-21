//! BL lexer implementation for the parser.

#![feature(macro_metavar_expr)]

pub mod diagnostics;
pub mod token;

use bitflags::bitflags;
use bl_ast::{BinOp, ByteRange, Dialect, Keyword, SourceId, Span, SpannedSource};
use bl_reporting::DiagnosticsMut;
use diagnostics::{LexerDiagnostics, LexerError, LexerErrorKind};
use token::{Delimiter, NumberFlags, Token, TokenKind};

/// Representing the end of stream, or the initial character that is set as
/// 'prev' in a [Lexer] since there is no character before the start.
const EOF_CHAR: char = '\0';

/// The number of source bytes per token that the [Lexer] reserves space for
/// up front, so that the tokens rarely need to grow. Half of real-world
/// templates have more than 13 bytes per token, and the densest about 4.
const BYTES_PER_TOKEN: usize = 8;

/// A table of whether each byte is one that the closure accepts, so that a byte
/// is looked up with one load.
macro_rules! byte_table {
    (|$byte:ident| $accepts:expr) => {{
        let mut table = [false; 256];
        let mut index = 0;
        while index < table.len() {
            let $byte = index as u8;
            table[index] = $accepts;
            index += 1;
        }

        table
    }};
}

/// Information about a tree that is being lexed by the [Lexer]. Includes
/// information about the start of the lexer (in the token buffer), and if the
/// lexer consumed a delimiter token.
#[derive(Clone, Copy, Debug)]
struct TreeInfo {
    /// An index into the stream of tokens, pointing to where the tree begins.
    start: usize,

    /// The [Delimiter] that opens the tree.
    opener: Delimiter,

    /// The [Delimiter] that closes the tree, once one does.
    delimiter: Option<Delimiter>,
}

enum ShouldSkip {
    Yes,
    No,
}

/// Metadata that the lexer produces once it finished processing the given
/// input.
pub struct LexerMetadata {
    /// Token tree store, essentially a collection of token trees that are
    /// produced when the lexer encounters bracketed token streams.
    pub tokens: Vec<Token>,

    /// Diagnostics produced by the lexer.
    pub diagnostics: LexerDiagnostics,
}

/// The lexer itself, which is responsible for converting a stream of characters
/// into a stream of tokens.
///
/// It is intended that a lexer is "consumed" after it has been used to produce
/// a stream of tokens. If the lexer encounters a fatal error, this is still
/// considered to be a successful operation, and the lexer will still produce a
/// stream of tokens that it was able to produce before the error occurred.
pub struct Lexer<'lex> {
    /// The source that the lexer is processing.
    pub spanned: SpannedSource<'lex>,

    /// Location of the lexer in the current stream.
    offset: usize,

    /// The offset that the lexer stops at, which is the end of the source,
    /// except while it lexes a line of a Liquid `{% liquid %}` tag.
    end: usize,

    /// The ID of the member that the lexer is processing, useful for error
    /// reporting.
    pub id: SourceId,

    /// The template dialect of the source.
    pub dialect: Dialect,

    /// Diagnostics that the lexer has produced.
    pub diagnostics: LexerDiagnostics,

    tree: Option<TreeInfo>,

    /// What the lexer has seen that changes how it lexes what comes next.
    flags: LexerFlags,

    /// The tokens that the lexer has produced.
    pub tokens: Vec<Token>,
}

bitflags! {
    /// What a [Lexer] has seen that changes how it lexes what comes next.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct LexerFlags: u8 {
        /// The lexer found an error that it stops at, see
        /// [Lexer::emit_fatal_error].
        const FatalError = 1 << 0;

        /// The next token is the file that an `include` names, which can be a
        /// path, since the token before it is the tag's name, see
        /// [Lexer::at_include_path].
        const PathNext = 1 << 1;

        /// The `{% %}` tag that is being lexed is named `verbatim`, so that the
        /// contents of the block that it opens are text, see
        /// [Lexer::hunk_verbatim]. The tag's own tree takes it when it closes,
        /// rather than a tree in it, e.g. `(a)`.
        const VerbatimTag = 1 << 2;
    }
}

impl<'lex> Lexer<'lex> {
    pub fn new(spanned: SpannedSource<'lex>, id: SourceId, dialect: Dialect) -> Self {
        Self::with_buffer(spanned, id, dialect, Vec::new())
    }

    /// Create a lexer that pushes its tokens to `buffer`, after clearing it,
    /// so that the memory of a buffer that lexed another source is reused.
    pub fn with_buffer(
        spanned: SpannedSource<'lex>,
        id: SourceId,
        dialect: Dialect,
        mut buffer: Vec<Token>,
    ) -> Self {
        buffer.clear();
        buffer.reserve(spanned.source.len() / BYTES_PER_TOKEN);

        Self {
            id,
            dialect,
            spanned,
            diagnostics: LexerDiagnostics::default(),
            tokens: buffer,
            tree: None,
            offset: 0,
            end: spanned.source.len(),
            flags: LexerFlags::empty(),
        }
    }

    /// Whether `flag` is set, which unsets it. This is checked for each token
    /// and few set a flag, so the flags are only written when one is set.
    #[inline]
    fn take_flag(&mut self, flag: LexerFlags) -> bool {
        let is_set = self.flags.contains(flag);
        if is_set {
            self.flags.remove(flag);
        }

        is_set
    }

    /// Emit an error into [LexerDiagnostics] and also
    /// set [LexerFlags::FatalError] so that the
    /// lexer terminates on the next advancement.
    #[inline]
    fn emit_fatal_error(&mut self, kind: LexerErrorKind, span: ByteRange) -> TokenKind {
        self.flags.insert(LexerFlags::FatalError);
        self.emit_error(kind, span)
    }

    /// Put an error into the [LexerDiagnostics], whilst returning a
    /// [TokenKind::Err] in place of a lexed token.
    #[inline]
    fn emit_error(&mut self, kind: LexerErrorKind, span: ByteRange) -> TokenKind {
        self.diagnostics.add_error(LexerError { kind, span: Span { range: span, id: self.id } });

        TokenKind::Err
    }

    /// Moves to the next character. It is almost always ASCII, so its byte is
    /// read directly, and only a character of several bytes is decoded.
    #[inline]
    fn next(&mut self) -> Option<char> {
        let slice = unsafe { self.as_slice() };
        let &byte = slice.as_bytes().first()?;
        if byte.is_ascii() {
            self.offset += 1;
            return Some(char::from(byte));
        }

        let ch = slice.chars().next()?;
        self.offset += ch.len_utf8();
        Some(ch)
    }

    /// Returns nth character relative to the current position.
    /// If requested position doesn't exist, `EOF_CHAR` is returned.
    /// However, getting `EOF_CHAR` doesn't always mean actual end of file,
    /// it should be checked with `is_eof` method.
    #[inline]
    fn nth_char(&self, n: usize) -> char {
        let slice = unsafe { self.as_slice() };

        // The characters up to the `n`th are almost always ASCII, and then the
        // `n`th is the `n`th byte.
        match slice.as_bytes().get(..=n) {
            Some(bytes) if bytes.is_ascii() => char::from(bytes[n]),
            _ => slice.chars().nth(n).unwrap_or(EOF_CHAR),
        }
    }

    /// Peeks the next symbol from the input stream without consuming it.
    #[inline]
    fn peek(&self) -> char {
        self.nth_char(0)
    }

    /// Peeks the second symbol from the input stream.
    #[inline]
    fn peek_second(&self) -> char {
        self.nth_char(1)
    }

    #[inline]
    fn skip_ascii(&mut self) {
        self.offset += 1;
    }

    /// Get the remaining un-lexed contents as a raw string.
    #[inline]
    unsafe fn as_slice(&self) -> &'lex str {
        let offset = self.offset;

        // ##Safety: We rely that the byte offset is correctly computed when stepping
        // over the characters in the iterator.
        unsafe {
            std::str::from_utf8_unchecked(
                self.spanned.source.as_bytes().get_unchecked(offset..self.end),
            )
        }
    }

    /// Checks if there is nothing more to consume.
    fn is_eof(&self) -> bool {
        self.end == self.offset
    }

    /// Returns amount of already consumed symbols.
    #[inline(always)]
    fn len_consumed(&self) -> usize {
        self.offset - 1
    }

    /// Skip the whitespace before the next token. It is almost always ASCII,
    /// so its bytes are checked directly, up to the first non-ASCII byte, from
    /// where [char::is_whitespace] decides.
    ///
    /// ##Note: This runs before each token, so it is inlined into the loops
    /// that lex them, rather than called.
    #[inline(always)]
    fn skip_whitespace(&mut self) {
        let rest = unsafe { self.as_slice() }.as_bytes();
        let len =
            rest.iter().position(|&byte| !WHITESPACE[usize::from(byte)]).unwrap_or(rest.len());

        self.offset += len;

        if rest.get(len).is_some_and(|byte| !byte.is_ascii()) {
            self.eat_while_and_discard(char::is_whitespace);
        }
    }

    /// Eat while the condition holds, and discard any characters that it
    /// encounters whilst eating the input, this is useful because in some
    /// cases we don't want to preserve what the token represents, such as
    /// comments or white-spaces...
    fn eat_while_and_discard(&mut self, mut condition: impl FnMut(char) -> bool) {
        if self.is_eof() {
            return;
        }

        let slice = unsafe { self.as_slice() };
        let index = slice.find(|c| !condition(c)).unwrap_or(slice.len());
        self.offset += index;
    }

    /// Eat while the condition holds, and produces a slice from where it began
    /// to eat the input and where it finished, this is sometimes beneficial
    /// as the slice doesn't have to be re-allocated as a string.
    fn eat_while_and_slice(&mut self, condition: impl FnMut(char) -> bool) -> &'lex str {
        if self.is_eof() {
            return "";
        }

        // Capture the range of the slice, and then finally update the offset
        let start = self.offset;
        self.eat_while_and_discard(condition);
        let consumed = self.offset;
        let end = if consumed == start { start } else { consumed - 1 };

        self.spanned.hunk(ByteRange::new(start, end))
    }

    /// Lex the next token outside of a tree, or the next tree with each of
    /// its tokens, and push them. Returns whether there was one, and so `false`
    /// at the end of the source, or after a fatal error.
    ///
    /// ##Note: The tokens are pushed here, rather than returned, so that the
    /// token after a tree is lexed by the loop that lexed the tree's opener,
    /// rather than by a recursive call that returns it.
    fn advance_token(&mut self) -> bool {
        // First, discard all of the white-space characters that we encounter
        // before we start lexing the next token.
        self.skip_whitespace();

        // Record where the token starts, and then we can start lexing the
        // token.
        let offset = self.offset;
        let Some(c) = self.next() else {
            return false;
        };

        let kind = match c {
            '{' => {
                // we need to handle whether this a variable block, we have a few options:
                //
                // 1. We have a variable block, which is `{{ ... }}`
                // 2. We have a function block, which is `{% ... %}`
                // 3. We have a comment block, which is `{# ... #}`
                match self.peek() {
                    '%' if self.at_inline_comment() => self.inline_comment(),
                    c @ ('%' | '{') => {
                        self.skip_ascii();

                        let delimiter =
                            if c == '%' { Delimiter::Percent } else { Delimiter::Brace };
                        return self.open_tree(delimiter, offset);
                    }
                    // A `{# #}` comment, as in [Django], [Jinja], [Nunjucks]
                    // and [Twig]. Liquid has none.
                    //
                    // [Django]: https://docs.djangoproject.com/en/stable/ref/templates/language/#comments
                    // [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#comments
                    // [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#comments
                    // [Twig]: https://twig.symfony.com/doc/3.x/templates.html#comments
                    '#' if self.dialect.has_hash_comments() => {
                        self.skip_ascii();
                        self.comment()
                    }
                    _ => self.text(),
                }
            }
            // We assume that this is just "text"
            _ => self.text(),
        };

        let location = ByteRange::new(offset, self.len_consumed());
        self.tokens.push(Token::new(kind, location));
        true
    }

    /// Lex the next token in the tree that is being lexed, or the next tree in
    /// it with each of its tokens, like [Lexer::advance_token], and push them.
    /// Returns `false` at the end of the tree or of the source, or after a
    /// fatal error.
    ///
    /// ##Note: Most tokens are in a tree, so this is inlined into the loop of
    /// [Lexer::eat_token_tree], which then lexes each token of a tree without
    /// a call, and makes one only for a tree in the tree, see
    /// [Lexer::open_tree].
    #[inline(always)]
    fn advance_in_tree(&mut self) -> bool {
        loop {
            // First, discard all of the white-space characters that we
            // encounter before we start lexing the next token.
            self.skip_whitespace();

            // Record where the token starts, and then we can start lexing the
            // token.
            let offset = self.offset;

            // Each line of a [`liquid`] tag, which only Liquid has, is a tag
            // without delimiters, or a comment if it starts with `#`.
            //
            // [`liquid`]: https://shopify.github.io/liquid/tags/template/#liquid
            if self.dialect.has_liquid_tag()
                && let Some(info) = self.tree
                && self.at_liquid_line(info)
            {
                if self.peek() != '#' {
                    return self.open_tree(Delimiter::Line, offset);
                }

                self.offset = self.line_end();
                let span = ByteRange::new(offset, self.len_consumed());
                self.tokens.push(Token::new(TokenKind::Comment, span));
                return true;
            }

            let kind = if self.take_flag(LexerFlags::PathNext) && self.at_include_path() {
                self.include_path()
            } else {
                let (Some(mut info), Some(c)) = (self.tree, self.next()) else {
                    return false;
                };

                match c {
                    '%' => match self.peek() {
                        '}' => {
                            info.delimiter = Some(Delimiter::Percent);
                            self.tree = Some(info);

                            self.skip_ascii();
                            return false;
                        }
                        _ => TokenKind::Percent,
                    },
                    // A `}` closes a mapping, e.g. the first in `{a: {b: 1}}`.
                    '}' if info.opener == Delimiter::Curly => {
                        info.delimiter = Some(Delimiter::Curly);
                        self.tree = Some(info);
                        return false;
                    }
                    '}' => match self.peek() {
                        '}' => {
                            info.delimiter = Some(Delimiter::Brace);
                            self.tree = Some(info);
                            self.skip_ascii();
                            return false;
                        }
                        _ => TokenKind::RightDelim(Delimiter::Brace),
                    },
                    c @ (')' | ']') => {
                        info.delimiter = Some(Delimiter::try_from(c).unwrap());
                        self.tree = Some(info);
                        return false;
                    }
                    ch @ ('(' | '[') => {
                        return self.open_tree(Delimiter::try_from(ch).unwrap(), offset);
                    }
                    // A mapping in [Jinja], [Nunjucks] and [Twig], e.g. `{'a': 1}`.
                    //
                    // [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#literals
                    // [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#expressions
                    // [Twig]: https://twig.symfony.com/doc/3.x/templates.html#literals
                    '{' if self.dialect.has_mappings() => {
                        return self.open_tree(Delimiter::Curly, offset);
                    }
                    // A whitespace control marker belongs to the delimiter after
                    // it, e.g. the `-` in `-%}`.
                    c if self.is_trim_marker(c) && self.at_closing_delimiter(0) => continue,
                    c if is_ident_start(c) => self.ident(c),
                    '0'..='9' => self.number(ShouldSkip::No),
                    '|' => TokenKind::Pipe,
                    // `!==` and `===` in [Nunjucks] and [Twig], which compare
                    // without converting either side.
                    //
                    // [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/lexer.js#L165-L178
                    // [Twig]: https://twig.symfony.com/doc/3.x/templates.html#comparisons
                    '!' => match self.peek() {
                        '=' if self.dialect.has_strict_comparisons()
                            && self.peek_second() == '=' =>
                        {
                            self.skip_ascii();
                            self.skip_ascii();
                            TokenKind::NotEqEq
                        }
                        '=' => {
                            self.skip_ascii();
                            TokenKind::NotEq
                        }
                        _ => TokenKind::Exclamation,
                    },
                    ':' => TokenKind::Colon,
                    ',' => TokenKind::Comma,
                    // The conditional `a ? b : c`, and `a ?? b`, in [Twig]. The
                    // `?:` in `a ?: b` is a `?` and a `:`, since it can also be
                    // written `? :`.
                    //
                    // [Twig]: https://twig.symfony.com/doc/3.x/templates.html#other-operators
                    '?' if self.dialect.has_conditional_operators() => match self.peek() {
                        '?' => {
                            self.skip_ascii();
                            TokenKind::QuestionQuestion
                        }
                        _ => TokenKind::Question,
                    },
                    '.' => match self.peek() {
                        // The spread operator `...` in [Twig].
                        //
                        // [Twig]: https://twig.symfony.com/doc/3.x/templates.html#other-operators
                        '.' if self.dialect.has_spread_operator() && self.peek_second() == '.' => {
                            self.skip_ascii();
                            self.skip_ascii();
                            TokenKind::DotDotDot
                        }
                        '.' => {
                            self.skip_ascii();
                            TokenKind::DotDot
                        }
                        _ => TokenKind::Dot,
                    },
                    '=' => match self.peek() {
                        '=' if self.dialect.has_strict_comparisons()
                            && self.peek_second() == '=' =>
                        {
                            self.skip_ascii();
                            self.skip_ascii();
                            TokenKind::EqEqEq
                        }
                        '=' => {
                            self.skip_ascii();
                            TokenKind::EqEq
                        }
                        // The arrow of an arrow function in [Twig], e.g. `x => x.name`.
                        //
                        // [Twig]: https://github.com/twigphp/Twig/blob/v3.30.0/src/ExpressionParser/Infix/ArrowExpressionParser.php#L28-L32
                        '>' if self.dialect.has_arrow_functions() => {
                            self.skip_ascii();
                            TokenKind::Arrow
                        }
                        _ => TokenKind::Eq,
                    },
                    '>' => match self.peek() {
                        '=' => {
                            self.skip_ascii();
                            TokenKind::GtEq
                        }
                        _ => TokenKind::Gt,
                    },
                    '<' => match self.peek() {
                        // The spaceship operator `<=>` in [Twig].
                        //
                        // [Twig]: https://twig.symfony.com/doc/3.x/templates.html#spaceship-operator
                        '=' if self.dialect.has_spaceship_operator()
                            && self.peek_second() == '>' =>
                        {
                            self.skip_ascii();
                            self.skip_ascii();
                            TokenKind::Spaceship
                        }
                        '=' => {
                            self.skip_ascii();
                            TokenKind::LtEq
                        }
                        _ => TokenKind::Lt,
                    },
                    '-' => match self.peek() {
                        c if c.is_ascii_digit() && !self.minus_subtracts() => {
                            self.number(ShouldSkip::Yes)
                        }
                        _ => TokenKind::Minus,
                    },
                    '+' => TokenKind::Plus,
                    '*' => match self.peek() {
                        '*' => {
                            self.skip_ascii();
                            TokenKind::StarStar
                        }
                        _ => TokenKind::Star,
                    },
                    '/' => match self.peek() {
                        '/' => {
                            self.skip_ascii();
                            TokenKind::SlashSlash
                        }
                        _ => TokenKind::Slash,
                    },
                    // `~` is also Twig's whitespace control marker, which the arm
                    // for markers above takes when it is next to the delimiter.
                    '~' => TokenKind::Tilde,
                    c @ ('\'' | '"') => self.string(c),
                    c => TokenKind::Unexpected(c),
                }
            };

            let location = ByteRange::new(offset, self.len_consumed());
            self.tokens.push(Token::new(kind, location));
            return true;
        }
    }

    /// Lex the tree that `delimiter` opens at `offset`, and push it and each of
    /// its tokens. Returns `false` after a fatal error.
    fn open_tree(&mut self, delimiter: Delimiter, offset: usize) -> bool {
        // The length and the span of the tree are set once it closes.
        let tree = self.tokens.len();
        self.tokens.push(Token::new(TokenKind::Tree(delimiter, 0), ByteRange::singleton(offset)));
        self.eat_token_tree(delimiter);

        if self.flags.contains(LexerFlags::FatalError) {
            return false;
        }

        // The contents of a `{% raw %}` block, as in [Jinja], [Liquid] and
        // [Nunjucks], are output as they are written, so they are text
        // rather than tokens.
        //
        // [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#escaping
        // [Liquid]: https://shopify.github.io/liquid/tags/template/#raw
        // [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#raw
        if self.dialect.has_raw_blocks()
            && matches!(self.tokens[tree..], tree!(Percent, [kw!(Raw)]))
        {
            self.hunk("endraw");
        }

        // The contents of a `{% verbatim %}` block, as in [Django], [Nunjucks]
        // and [Twig], are text too. The tag's name is noted as it is lexed,
        // see [Lexer::name_kind], so that each tree needn't be checked for it.
        //
        // [Django]: https://github.com/django/django/blob/6.1.2/django/template/base.py#L445-L456
        // [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L611-L612
        // [Twig]: https://github.com/twigphp/Twig/blob/v3.30.0/src/Lexer.php#L319-L323
        if delimiter == Delimiter::Percent && self.take_flag(LexerFlags::VerbatimTag) {
            self.hunk_verbatim(tree);
        }

        // The contents of a `{% doc %}` block, as in [Liquid], are
        // documentation that needn't be valid Liquid, so they are text too.
        //
        // [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/doc.rb#L38-L55
        if self.dialect.has_doc_blocks()
            && matches!(self.tokens[tree..], tree!(Percent, [kw!(Doc)]))
        {
            self.hunk("enddoc");
        }

        // And so are the contents of a `{% comment %}` block in [Liquid], or
        // of one in the lines of a `{% liquid %}` tag.
        //
        // [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/comment.rb#L31-L86
        if self.dialect.comment_blocks_hold_text()
            && delimiter.is_tag()
            && matches!(self.tokens.get(tree + 1), Some(kw!(Comment)))
        {
            self.hunk_comment(delimiter);
        }

        true
    }

    /// This will essentially recursively consume tokens until it reaches the
    /// right hand-side variant of the provided delimiter. If no delimiter
    /// is reached, but the stream has reached EOF, this is reported
    /// as an error because it is essentially an un-closed block. This kind of
    /// behaviour is desired and avoids performing complex delimiter depth
    /// analysis later on.
    fn eat_token_tree(&mut self, delimiter: Delimiter) -> TokenKind {
        let delim_offset = self.offset - delimiter.width(); // we need to ge the previous location to accurately denote the error...

        // A whitespace control marker belongs to the delimiter before it, e.g.
        // the `-` in `{%-`. The markers are all ASCII.
        if matches!(delimiter, Delimiter::Percent | Delimiter::Brace)
            && self.is_trim_marker(self.peek())
        {
            self.skip_ascii();
        }

        // A line of a `liquid` tag has no closing delimiter, and ends at the end
        // of the line instead.
        let end = self.end;
        if delimiter == Delimiter::Line {
            self.end = self.line_end();
        }

        // we need to reset self.prev here as it might be polluted with previous token
        // trees
        let outer = self.tree.replace(TreeInfo {
            start: self.tokens.len(),
            opener: delimiter,
            delimiter: None,
        });

        // `None` here doesn't just mean EOF, it could also be that
        // the next token failed to be parsed.
        while !self.is_eof() {
            match self.advance_in_tree() {
                true => {}
                // A closing delimiter in a line closes nothing, e.g. the `)` in
                // `echo total)`, and the rest of the line is still lexed.
                false if delimiter == Delimiter::Line => {
                    let Some(TreeInfo { delimiter: Some(closer), start, opener }) = self.tree
                    else {
                        break;
                    };

                    let span = ByteRange::new(self.offset - closer.width(), self.len_consumed());
                    let kind = self.emit_error(LexerErrorKind::UnexpectedClose(closer), span);
                    self.tokens.push(Token::new(kind, span));
                    self.tree = Some(TreeInfo { start, opener, delimiter: None });
                }
                false => break,
            }
        }

        // ##Note: Now that we have done parsing the inner tree (with or without error),
        // we want to put the `old` tree value back into `self.tree`, and
        // retrieve the one that we were working with. Beyond this point,
        // everyone should refer to `tree`, not `self.tree` since this is now
        // the old one.
        let tree = std::mem::replace(&mut self.tree, outer);
        self.end = end;

        // If there is a fatal error, then we need to abort
        if self.flags.contains(LexerFlags::FatalError) {
            return TokenKind::Err;
        }

        match tree {
            // A line closes at its end, rather than at a delimiter.
            Some(TreeInfo { delimiter: closer, start, .. })
                if closer == Some(delimiter)
                    || (closer.is_none() && delimiter == Delimiter::Line) =>
            {
                // Update the tree token with the length of the tree.
                self.tokens[start - 1] = Token::new(
                    TokenKind::Tree(delimiter, (self.tokens.len() - start) as u32),
                    ByteRange::new(delim_offset, self.len_consumed()),
                );

                // ##Hack: This token won't be put into the token stream, it's just
                // a dummy token to denote the end of the tree.
                TokenKind::RightDelim(delimiter)
            }
            tree => {
                // Step back over a closing delimiter of another tree, so that tree can
                // still close, e.g. the `]` in `items[f(0]` closes the `[` tree. There is
                // nothing to step back over at the end of the source.
                if matches!(tree, Some(TreeInfo { delimiter: Some(_), .. })) {
                    self.offset -= 1;
                }

                self.emit_error(
                    LexerErrorKind::Unclosed(delimiter),
                    ByteRange::singleton(delim_offset),
                )
            }
        }
    }

    /// Consume the lexer and produce a stream of tokens.
    pub fn tokenise(mut self) -> LexerMetadata {
        while self.advance_token() {}

        LexerMetadata { tokens: self.tokens, diagnostics: self.diagnostics }
    }

    fn number(&mut self, skip: ShouldSkip) -> TokenKind {
        // record the start location of the literal
        let start = self.offset - (skip as usize);

        // If we didn't get a radix, then we eat all the digits that we can, and then
        // check if it is a float literal.
        self.eat_while_and_slice(move |c| c.is_ascii_digit());

        match self.peek() {
            // A fraction, but not the `..` of a range like `1..5`, or the next
            // index in an access like `items.0.1`.
            '.' if self.peek_second().is_ascii_digit() && !self.after_dot() => {
                self.skip_ascii();
                self.eat_while_and_slice(move |c| c.is_ascii_digit());
                self.eat_float_lit(start)
            }
            // Immediate exponent
            'e' | 'E' => self.eat_float_lit(start),
            _ => TokenKind::Number(NumberFlags::Int),
        }
    }

    /// Lex the rest of a float literal, after its fraction or right before its
    /// exponent, i.e. the optional exponent.
    fn eat_float_lit(&mut self, start: usize) -> TokenKind {
        if !matches!(self.peek(), 'e' | 'E') {
            return TokenKind::Number(NumberFlags::Float);
        }

        self.skip_ascii(); // consume the exponent

        // Check if there is a sign before the digits start in the exponent...
        if self.peek() == '-' {
            self.skip_ascii();
        };

        // Check that there is at least on digit in the exponent
        if self.peek() == EOF_CHAR {
            return self.emit_error(
                LexerErrorKind::MissingExponentDigits,
                ByteRange::new(start, self.len_consumed()),
            );
        }

        if self.eat_decimal_digits(10).parse::<i32>().is_err() {
            self.emit_error(
                LexerErrorKind::InvalidFloatExponent,
                ByteRange::new(start, self.len_consumed()),
            )
        } else {
            TokenKind::Number(NumberFlags::Float)
        }
    }

    /// Consume only decimal digits up to encountering a non-decimal digit.
    fn eat_decimal_digits(&mut self, radix: u32) -> &'lex str {
        self.eat_while_and_slice(move |c| c.is_digit(radix))
    }

    fn text(&mut self) -> TokenKind {
        // Keep eating until we find the `{%` or `{{` of the next tag, or the
        // `{#` of a comment, as in [Django], [Jinja], [Nunjucks] and [Twig],
        // whose contents aren't text. A `{` is ASCII, so it can't be part of a
        // multi-byte character, and the bytes can be searched directly.
        //
        // [Django]: https://docs.djangoproject.com/en/stable/ref/templates/language/#comments
        // [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#comments
        // [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#comments
        // [Twig]: https://twig.symfony.com/doc/3.x/templates.html#comments
        let comments = self.dialect.has_hash_comments();
        let rest = unsafe { self.as_slice() }.as_bytes();
        let len = memchr::memchr_iter(b'{', rest)
            .find(|&index| match rest.get(index + 1) {
                Some(b'%' | b'{') => true,
                Some(b'#') => comments,
                _ => false,
            })
            .unwrap_or(rest.len());

        self.offset += len;
        TokenKind::Text
    }

    fn string(&mut self, start: char) -> TokenKind {
        let is_double = start == '"';
        let mut closed = false;

        let start = self.offset;

        // The quote and the backslash are ASCII, so they can't be part of a
        // multi-byte character, and the bytes can be searched for them.
        let quote = if is_double { b'"' } else { b'\'' };
        while let Some(index) = memchr::memchr2(quote, b'\\', unsafe { self.as_slice() }.as_bytes())
        {
            let byte = self.spanned.source.as_bytes()[self.offset + index];
            self.offset += index + 1;

            if byte == quote {
                closed = true;
                break;
            }

            // A backslash escapes the character after it, e.g. `\"`.
            self.next();
        }

        // Report that the literal is unclosed and set the error as being fatal
        if !closed {
            self.offset = self.end;
            return self.emit_fatal_error(
                LexerErrorKind::UnclosedStringLit,
                ByteRange::new(start, self.len_consumed()),
            );
        }

        // Avoid interning on a global level until later, we check locally if we've
        // seen the string, and then push it into our literal map if we haven't...
        TokenKind::Str
    }

    fn ident(&mut self, first: char) -> TokenKind {
        debug_assert!(is_ident_start(first));

        let start = self.offset - first.len_utf8();

        // The characters of an identifier are all ASCII, so its bytes are
        // scanned directly. It can contain a `-`, but not the whitespace control
        // marker of the delimiter right after it, e.g. the `-` in `x-%}`.
        //
        // A tag's name is only word characters in [Liquid], whose [`TagName`]
        // is `\w+`, so a `-` ends it, e.g. `endfor` in `{% endfor- %}`, and it
        // doesn't end with a `?`.
        //
        // [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/block_body.rb#L7-L8
        // [`TagName`]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid.rb#L34
        let bytes = self.spanned.source.as_bytes();
        let word = self.dialect.tag_names_are_word_characters() && self.at_any_tag_name();
        let mut end = self.offset;

        loop {
            // A `-` is rare in a name, so the bytes up to one are scanned on
            // their own, and whether the `-` ends the name is only checked then.
            while let Some(&byte) = bytes.get(end)
                && ID_CONTINUE[usize::from(byte)]
            {
                end += 1;
            }

            let at_marker = || {
                self.is_trim_marker('-')
                    && matches!(
                        (bytes.get(end + 1), bytes.get(end + 2)),
                        (Some(b'%' | b'}'), Some(b'}'))
                    )
            };
            if bytes.get(end) != Some(&b'-') || word || at_marker() {
                break;
            }

            end += 1;
        }

        self.offset = end;

        // [Liquid's lexer] lets a name end with one `?`, e.g.
        // `product.gift_card?`, though not a tag's name, see above.
        //
        // [Liquid's lexer]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/lexer.rb#L23
        if self.dialect.names_can_end_with_question_mark() && !word && self.peek() == '?' {
            self.skip_ascii();
        }

        // ##Safety: Each byte of the name is ASCII, so it starts and ends on a
        // character boundary.
        let name = unsafe { self.spanned.source.get_unchecked(start..self.offset) };
        let kind = self.name_kind(name);

        // The file that an `include` or `include_relative` tag names comes
        // after the tag's name, and can be a path in Jekyll's [`include`].
        //
        // [`include`]: https://jekyllrb.com/docs/includes/
        if self.dialect.include_takes_paths()
            && matches!(kind, TokenKind::Keyword(Keyword::Include | Keyword::IncludeRelative))
            && self.at_tag_name()
        {
            self.flags.insert(LexerFlags::PathNext);
        }

        kind
    }

    /// What the name `name` is: one of the dialect's keywords, a keyword that
    /// is only one as the name of a tag, or a name. A tag named `verbatim` is
    /// noted, see [LexerFlags::VerbatimTag].
    fn name_kind(&mut self, name: &str) -> TokenKind {
        if let Some(keyword) = self.dialect.keyword(name) {
            return TokenKind::Keyword(keyword);
        }

        // Some keywords are only keywords as the name of a tag, so that they are
        // still names elsewhere, e.g. in `{{ liquid }}`: Liquid's [`liquid`]
        // tag, the tags of Twig's [`guard`] blocks, those of the `verbatim`
        // blocks of [Django], [Nunjucks] and [Twig], and Jekyll's
        // [`include_relative`]. None of them is one of the dialect's other
        // keywords, which most tags are named by, so they are looked for after.
        //
        // [`liquid`]: https://shopify.github.io/liquid/tags/template/#liquid
        // [`guard`]: https://twig.symfony.com/doc/3.x/tags/guard.html
        // [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#verbatim
        // [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#verbatim
        // [Twig]: https://twig.symfony.com/doc/3.x/tags/verbatim.html
        // [`include_relative`]: https://jekyllrb.com/docs/includes/#including-files-relative-to-another-file
        if self.at_tag_name() {
            let tag_keyword = match name {
                "liquid" if self.dialect.has_liquid_tag() => Some(Keyword::Liquid),
                "guard" if self.dialect.has_guard_blocks() => Some(Keyword::Guard),
                "endguard" if self.dialect.has_guard_blocks() => Some(Keyword::EndGuard),
                "verbatim" if self.dialect.has_verbatim_blocks() => {
                    self.flags.insert(LexerFlags::VerbatimTag);
                    Some(Keyword::Verbatim)
                }
                "endverbatim" if self.dialect.has_verbatim_blocks() => Some(Keyword::EndVerbatim),
                "include_relative" if self.dialect.include_takes_paths() => {
                    Some(Keyword::IncludeRelative)
                }
                _ => None,
            };

            if let Some(keyword) = tag_keyword {
                return TokenKind::Keyword(keyword);
            }
        }

        TokenKind::Ident
    }

    /// The contents of the `{% %}` tag that starts at the next `%`, after its
    /// whitespace control marker and whitespace.
    fn tag_contents(&self) -> &'lex str {
        let slice = unsafe { self.as_slice() };
        self.strip_trim_marker(&slice[1..]).trim_start()
    }

    /// `text` without the whitespace control marker that it starts with, if
    /// it has one, as in [Jinja], [Liquid], [Nunjucks] and [Twig].
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#whitespace-control
    /// [Liquid]: https://shopify.github.io/liquid/basics/whitespace/
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#whitespace-control
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#whitespace-control
    fn strip_trim_marker<'s>(&self, text: &'s str) -> &'s str {
        text.strip_prefix(self.dialect.trim_markers()).unwrap_or(text)
    }

    /// Whether the `{% %}` tag that starts at the next `%` is an
    /// [inline comment], e.g. `{% # note %}`.
    ///
    /// [inline comment]: https://shopify.github.io/liquid/tags/template/#inline-comments
    fn at_inline_comment(&self) -> bool {
        self.dialect.has_inline_comments() && self.tag_contents().starts_with('#')
    }

    /// Whether the token being lexed is the first in a `{% %}` tree, i.e. the
    /// name of the tag.
    fn at_tag_name(&self) -> bool {
        self.tree.is_some_and(|info| {
            info.start == self.tokens.len()
                && matches!(
                    self.tokens[info.start - 1].kind,
                    TokenKind::Tree(Delimiter::Percent, _)
                )
        })
    }

    /// Whether the file that an `include` or `include_relative` tag names,
    /// which is next, is a path rather than a string. Jekyll's [`include`]
    /// names it with a path in Liquid, e.g. `{% include nav/links.html %}`,
    /// and Shopify's with a string, e.g. `{% include 'product' %}`, which is
    /// lexed as usual.
    ///
    /// [`include`]: https://jekyllrb.com/docs/includes/
    fn at_include_path(&self) -> bool {
        !self.is_eof()
            && !matches!(self.peek(), '"' | '\'')
            && !self.at_closing_delimiter(0)
            && !(self.is_trim_marker(self.peek()) && self.at_closing_delimiter(1))
    }

    /// Lex the path that Jekyll's `include` names a file with, up to the
    /// whitespace or the end of the tag after it. A `{{ }}` in it is part of
    /// it, spaces and all, e.g. `{{ page.lang }}/head.html`, as
    /// [Jekyll's source] reads it.
    ///
    /// [Jekyll's source]: https://github.com/jekyll/jekyll/blob/v4.4.1/lib/jekyll/tags/include.rb#L10-L28
    fn include_path(&mut self) -> TokenKind {
        let rest = unsafe { self.as_slice() };
        let mut len = 0;

        while let Some(c) = rest[len..].chars().next() {
            let ahead = &rest[len..];

            // A variable runs up to its `}}`. A `{{` without one before the
            // end of the tag is a character of the path, as it is in Jekyll.
            if let Some(inner) = ahead.strip_prefix("{{")
                && let Some(close) = inner.find("}}")
                && inner.find("%}").is_none_or(|end| close < end)
            {
                len += "{{".len() + close + "}}".len();
                continue;
            }

            // A comma ends it too, since Jekyll's [file names] have none, and
            // it starts Shopify's arguments, e.g. `{% include card, a: 1 %}`.
            //
            // [file names]: https://github.com/jekyll/jekyll/blob/v4.4.1/lib/jekyll/tags/include.rb#L16
            if c.is_whitespace() || c == ',' || self.strip_trim_marker(ahead).starts_with("%}") {
                break;
            }

            len += c.len_utf8();
        }

        self.offset += len;
        TokenKind::Path
    }

    /// Whether the token being lexed is the name of a tag, as in
    /// [Lexer::at_tag_name], or of a line of a `liquid` tag, which is a tag
    /// without its delimiters.
    fn at_any_tag_name(&self) -> bool {
        self.tree.is_some_and(|info| info.start == self.tokens.len() && info.opener.is_tag())
    }

    /// Whether a line of a `liquid` tag starts here, i.e. the tree is a `{% %}`
    /// tree whose first token is `liquid`, and its `%}` isn't next.
    fn at_liquid_line(&self, info: TreeInfo) -> bool {
        matches!(
            self.tokens[info.start - 1..],
            [
                Token { kind: TokenKind::Tree(Delimiter::Percent, _), .. },
                Token { kind: TokenKind::Keyword(Keyword::Liquid), .. },
                ..
            ]
        ) && !self.is_eof()
            && !self.strip_trim_marker(unsafe { self.as_slice() }).starts_with("%}")
    }

    /// The end of the line of a [`liquid` tag] that starts here. It ends at
    /// its newline, or at the `%}` of the tag and its [whitespace control]
    /// marker, without the whitespace before it.
    ///
    /// [`liquid` tag]: https://shopify.github.io/liquid/tags/template/#liquid
    /// [whitespace control]: https://shopify.github.io/liquid/basics/whitespace/
    fn line_end(&self) -> usize {
        let rest = unsafe { self.as_slice() };
        let line = &rest[..rest.find('\n').unwrap_or(rest.len())];
        let line = match line.find("%}") {
            Some(close) => {
                line[..close].strip_suffix(self.dialect.trim_markers()).unwrap_or(&line[..close])
            }
            None => line,
        };

        self.offset + line.trim_end().len()
    }

    /// Lex a Liquid inline comment, i.e. `{% # note %}`, from its `%` up to its
    /// `%}`.
    fn inline_comment(&mut self) -> TokenKind {
        let start = self.offset - 1;
        let slice = unsafe { self.as_slice() };

        match slice[1..].find("%}") {
            Some(index) => {
                self.offset += index + 3;
                TokenKind::Comment
            }
            None => {
                self.offset = self.end;
                self.emit_error(
                    LexerErrorKind::Unclosed(Delimiter::Percent),
                    ByteRange::singleton(start),
                )
            }
        }
    }

    /// Whether the last token is a `.`, so that a number after it is the index
    /// in an access like `items.0`.
    fn after_dot(&self) -> bool {
        matches!(self.tokens.last(), Some(tok!(Dot)))
    }

    /// Whether a `-` here subtracts, because the dialect has a binary `-`, as
    /// [Jinja], [Nunjucks] and [Twig] do, and the last token ends an operand,
    /// e.g. in `a -1` or `10-1`. Otherwise a `-` right before a digit starts a
    /// negative number, e.g. in `x > -1`.
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#math
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#math
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#math
    fn minus_subtracts(&self) -> bool {
        self.dialect.infix_binding_power(BinOp::Sub).is_some()
            && self
                .tokens
                .last()
                .is_some_and(|token| token.kind.is_ident_like() || token.kind.is_lit())
    }

    /// Lex the contents of the `{% verbatim %}` block that the tag `tree` opens
    /// as text, if it opens one, see [Lexer::verbatim_end]. Few tags are
    /// `verbatim`, so this is out of line, away from the check in
    /// [Lexer::open_tree].
    #[cold]
    #[inline(never)]
    fn hunk_verbatim(&mut self, tree: usize) {
        let [opening, _, rest @ ..] = &self.tokens[tree..] else { return };
        if let Some(end) = self.verbatim_end(opening.span, rest.is_empty()) {
            self.hunk(&end);
        }
    }

    /// The end tag of the `{% verbatim %}` block that the tag at `span` opens,
    /// if it opens one, which is `endverbatim` when the tag is `bare`, with
    /// nothing after its name. A [Django] block can be named, and ends at the
    /// tag that repeats the opening tag after `end`, e.g. `{% endverbatim a %}`
    /// after `{% verbatim a %}`, see [Dialect::has_named_verbatim_blocks]. Any
    /// other tag that holds more than `verbatim` opens no block, as in
    /// Django, which needs a space after the name, and in [Nunjucks] and
    /// [Twig], where it is an error.
    ///
    /// [Django]: https://github.com/django/django/blob/6.1.2/django/template/base.py#L445-L456
    /// [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L666
    /// [Twig]: https://github.com/twigphp/Twig/blob/v3.30.0/src/Lexer.php#L173-L183
    fn verbatim_end(&self, span: ByteRange, bare: bool) -> Option<String> {
        if bare {
            return Some("endverbatim".to_string());
        }

        if !self.dialect.has_named_verbatim_blocks() {
            return None;
        }

        // Django has no whitespace control markers, so the tag's contents are
        // all that is between its delimiters.
        let tag = &self.spanned.source[span.start()..=span.end()];
        let contents = tag.strip_prefix("{%")?.strip_suffix("%}")?.trim();
        contents.starts_with("verbatim ").then(|| format!("end{contents}"))
    }

    /// Lex the contents of a Liquid `{% comment %}` block as text, up to the
    /// tag that ends it, or the end of the source if it has none. One that
    /// a line of a `{% liquid %}` tag opens ends at another of its lines,
    /// or at the end of the tag.
    fn hunk_comment(&mut self, delimiter: Delimiter) {
        let slice = unsafe { self.as_slice() };
        let len = if delimiter == Delimiter::Line {
            let lines = &slice[..slice.find("%}").unwrap_or(slice.len())];
            let lines = lines.strip_suffix(self.dialect.trim_markers()).unwrap_or(lines);
            find_comment_end_line(lines).unwrap_or(lines.len())
        } else {
            find_comment_end(slice, self.dialect).unwrap_or(slice.len())
        };

        self.eat_text(len);
    }

    /// Lex the contents of a block as text, up to its `end` tag, e.g. `endraw`,
    /// or the end of the source if it has none.
    fn hunk(&mut self, end: &str) {
        let slice = unsafe { self.as_slice() };
        self.eat_text(find_end_tag(slice, end, self.dialect).unwrap_or(slice.len()));
    }

    /// Lex the next `len` bytes as text, if there are any.
    fn eat_text(&mut self, len: usize) {
        let start = self.offset;

        if len > 0 {
            self.offset += len;
            self.tokens.push(Token::new(TokenKind::Text, ByteRange::new(start, start + len - 1)));
        }
    }

    /// Whether `c` controls the whitespace around a tag when it is written
    /// next to one of the tag's delimiters, e.g. the `-` in `{%-`, as in
    /// [Jinja], [Liquid], [Nunjucks] and [Twig].
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#whitespace-control
    /// [Liquid]: https://shopify.github.io/liquid/basics/whitespace/
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#whitespace-control
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#whitespace-control
    fn is_trim_marker(&self, c: char) -> bool {
        self.dialect.trim_markers().contains(&c)
    }

    /// Whether the `n`th character from here starts a `%}` or `}}` delimiter.
    fn at_closing_delimiter(&self, n: usize) -> bool {
        matches!((self.nth_char(n), self.nth_char(n + 1)), ('%' | '}', '}'))
    }

    fn comment(&mut self) -> TokenKind {
        // The comment ends at the first `#}`, which is ASCII, so the bytes can
        // be searched for it, as in [Lexer::text].
        let rest = unsafe { self.as_slice() }.as_bytes();
        let len = memchr::memchr_iter(b'#', rest)
            .find(|&index| rest.get(index + 1) == Some(&b'}'))
            .map_or(rest.len(), |index| index + "#}".len());

        self.offset += len;
        TokenKind::Comment
    }
}

/// The offset of the `{% end %}` tag in `source` that ends a block, e.g.
/// `{% endraw %}`, if there is one: the first, which can have any of the
/// whitespace control markers of `dialect`, e.g. `{%- endraw -%}`, or in
/// Nunjucks the one that closes the block, see [Dialect::raw_blocks_nest].
fn find_end_tag(source: &str, end: &str, dialect: Dialect) -> Option<usize> {
    // A block in [Nunjucks] ends at the end tag that closes it, counting the
    // tags in it that open and close another of its kind, none of which take
    // whitespace control markers.
    //
    // [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L659-L680
    if dialect.raw_blocks_nest()
        && let Some(name) = end.strip_prefix("end")
    {
        let mut depth = 0usize;
        return source.match_indices("{%").find_map(|(index, _)| {
            let tag = source[index + 2..].trim_start();
            let (rest, closes) = match tag.strip_prefix(end) {
                Some(rest) => (rest, true),
                None => (tag.strip_prefix(name)?, false),
            };

            if !rest.trim_start().starts_with("%}") {
                return None;
            } else if !closes {
                depth += 1;
                return None;
            }

            let closed = depth == 0;
            depth = depth.saturating_sub(1);
            closed.then_some(index)
        });
    }

    let markers = dialect.trim_markers();

    source.match_indices("{%").find_map(|(index, _)| {
        let tag = &source[index + 2..];
        let tag = tag.strip_prefix(markers).unwrap_or(tag).trim_start();
        let rest = tag.strip_prefix(end)?;

        // Liquid's [`raw`] and [`doc`] end at the tag whose name, which is
        // `\w+`, is `end`, whatever comes after the name, e.g. `{% endraw x %}`.
        //
        // [`raw`]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/raw.rb#L27
        // [`doc`]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/doc.rb#L42-L46
        if dialect.else_and_end_tags_ignore_markup() {
            let word = rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
            return (!word).then_some(index);
        }

        let rest = rest.trim_start();
        rest.strip_prefix(markers).unwrap_or(rest).starts_with("%}").then_some(index)
    })
}

/// The offset of the `{% endcomment %}` in `source` that ends the [comment]
/// whose contents it starts with, if there is one. Liquid splits the contents
/// into [tags and variables], without reading what is in them: a tag ends at
/// the next `%}`, whatever is before it, and a `{{` at the next `}`, or at the
/// end of a tag that opens before that. Each `{% comment %}` in them has its
/// own end tag, and a `{% raw %}` hides the tags up to its `{% endraw %}`.
///
/// [comment]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/comment.rb#L31-L86
/// [tags and variables]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tokenizer.rb#L72-L159
fn find_comment_end(source: &str, dialect: Dialect) -> Option<usize> {
    let tag_end = |from: usize| source[from..].find("%}").map(|len| from + len + "%}".len());
    let mut depth = 1usize;
    let mut offset = 0;

    loop {
        let opening = |pair: &[u8]| matches!(pair, b"{{" | b"{%");
        let start = offset + source.as_bytes()[offset..].windows(2).position(opening)?;
        offset = start + "{%".len();

        if source[start..].starts_with("{{") {
            let close = offset + source[offset..].find('}')?;
            offset = match source[offset..close].find("{%") {
                Some(tag) => tag_end(offset + tag + "{%".len())?,
                None => close + 1,
            };
            continue;
        }

        let end = tag_end(offset)?;
        let tag = &source[offset..end];
        match liquid_tag_name(tag.strip_prefix(dialect.trim_markers()).unwrap_or(tag)) {
            "raw" => {
                offset = end + find_end_tag(&source[end..], "endraw", dialect)?;
                continue;
            }
            "comment" => depth += 1,
            "endcomment" => depth -= 1,
            _ => {}
        }

        if depth == 0 {
            return Some(start);
        }
        offset = end;
    }
}

/// The offset of the line in `lines`, of a `{% liquid %}` tag, that ends the
/// [comment] whose contents they start with, if there is one, as in
/// [find_comment_end].
///
/// [comment]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/comment.rb#L44-L51
fn find_comment_end_line(lines: &str) -> Option<usize> {
    let mut depth = 1usize;
    let mut offset = 0;

    lines.split_inclusive('\n').find_map(|line| {
        let start = offset + (line.len() - line.trim_start().len());
        offset += line.len();

        match liquid_tag_name(line) {
            "comment" => depth += 1,
            "endcomment" => depth -= 1,
            _ => {}
        }
        (depth == 0).then_some(start)
    })
}

/// The name of the Liquid tag whose contents `tag` starts with, after any
/// whitespace, which is only word characters, see
/// [Dialect::tag_names_are_word_characters].
fn liquid_tag_name(tag: &str) -> &str {
    let tag = tag.trim_start();
    let len = tag.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(tag.len());
    &tag[..len]
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

/// Whether each byte is valid as a non-first character of an identifier,
/// apart from a `-`, which is in some places, see [Lexer::ident].
///
/// ##Note: Looking a byte up is one load, where checking which range it is in
/// takes several branches, for each byte of each name.
static ID_CONTINUE: [bool; 256] = byte_table!(|byte| byte.is_ascii_alphanumeric() || byte == b'_');

/// Whether each byte is an ASCII character that [char::is_whitespace] accepts,
/// which include the vertical tab that [u8::is_ascii_whitespace] leaves out.
static WHITESPACE: [bool; 256] =
    byte_table!(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\x0B' | b'\x0C' | b'\r'));

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use bl_ast::{Dialect, LineRanges, SourceId, SpannedSource};

    use crate::{Lexer, tok, token::Token, tree};

    /// The tokens that `source` lexes to in `dialect`.
    pub(crate) fn lex(source: &str, dialect: Dialect) -> Vec<Token> {
        let path = PathBuf::new();
        let line_ranges = LineRanges::new_from_str(source);
        let spanned = SpannedSource::new(source, &path, &line_ranges);

        Lexer::new(spanned, SourceId::default(), dialect).tokenise().tokens
    }

    #[test]
    fn doubled_operators_are_one_token() {
        assert!(matches!(
            lex("{% a ** b * c // d / e %}", Dialect::Jinja)[..],
            tree!(
                Percent,
                [
                    tok!(Ident),
                    tok!(StarStar),
                    tok!(Ident),
                    tok!(Star),
                    tok!(Ident),
                    tok!(SlashSlash),
                    tok!(Ident),
                    tok!(Slash),
                    tok!(Ident),
                ]
            )
        ));
    }

    #[test]
    fn percent_only_closes_a_tag_before_a_brace() {
        for source in ["{% a % 2 %}", "{% a%2%}"] {
            assert!(
                matches!(
                    lex(source, Dialect::Jinja)[..],
                    tree!(Percent, [tok!(Ident), tok!(Percent), tok!(Number(_))])
                ),
                "{source}"
            );
        }
    }

    #[test]
    fn operators_inside_a_tag_with_trim_markers() {
        for (dialect, source) in [
            (Dialect::Twig, "{{~ a ~ b ~}}"),
            (Dialect::Twig, "{{- a ~ b -}}"),
            (Dialect::Jinja, "{{- a ~ b -}}"),
        ] {
            assert!(
                matches!(
                    lex(source, dialect)[..],
                    tree!(Brace, [tok!(Ident), tok!(Tilde), tok!(Ident)])
                ),
                "{source} in {dialect}"
            );
        }

        assert!(matches!(
            lex("{%~ a~b~%}", Dialect::Twig)[..],
            tree!(Percent, [tok!(Ident), tok!(Tilde), tok!(Ident)])
        ));

        for (dialect, source) in
            [(Dialect::Jinja, "{%- a - b-%}"), (Dialect::Liquid, "{%- a - b -%}")]
        {
            assert!(
                matches!(
                    lex(source, dialect)[..],
                    tree!(Percent, [tok!(Ident), tok!(Minus), tok!(Ident)])
                ),
                "{source} in {dialect}"
            );
        }

        assert!(matches!(
            lex("{%+ a + b +%}", Dialect::Jinja)[..],
            tree!(Percent, [tok!(Ident), tok!(Plus), tok!(Ident)])
        ));
    }

    #[test]
    fn minus_before_a_digit_subtracts_after_an_operand() {
        for dialect in [Dialect::Jinja, Dialect::Twig] {
            assert!(
                matches!(
                    lex("{% a -1 %}", dialect)[..],
                    tree!(Percent, [tok!(Ident), tok!(Minus), tok!(Number(_))])
                ),
                "{dialect}"
            );
            assert!(
                matches!(
                    lex("{% 10-1 %}", dialect)[..],
                    tree!(Percent, [tok!(Number(_)), tok!(Minus), tok!(Number(_))])
                ),
                "{dialect}"
            );
        }

        // After an operator or a delimiter, `-1` is a negative number.
        assert!(matches!(
            lex("{% a - -1 %}", Dialect::Jinja)[..],
            tree!(Percent, [tok!(Ident), tok!(Minus), tok!(Number(_))])
        ));
        assert!(matches!(
            lex("{% (-1) %}", Dialect::Jinja)[..],
            tree!(Percent, [tok!(Tree(crate::token::Delimiter::Paren, 1)), tok!(Number(_))])
        ));

        // Django and Liquid have no binary `-`.
        for dialect in [Dialect::Django, Dialect::Liquid] {
            assert!(
                matches!(
                    lex("{% a -1 %}", dialect)[..],
                    tree!(Percent, [tok!(Ident), tok!(Number(_))])
                ),
                "{dialect}"
            );
        }
    }

    #[test]
    fn braces_hold_a_mapping_in_jinja_and_twig() {
        use crate::token::Delimiter::{Brace, Curly};

        // Each `}` closes a mapping before `}}` can close the tag, so the tag
        // here ends at the last two.
        for dialect in [Dialect::Jinja, Dialect::Twig] {
            assert!(
                matches!(
                    lex("{{ {a: {b: 1}}}}", dialect)[..],
                    tree!(
                        Brace,
                        [
                            tok!(Tree(Curly, 6)),
                            tok!(Ident),
                            tok!(Colon),
                            tok!(Tree(Curly, 3)),
                            tok!(Ident),
                            tok!(Colon),
                            tok!(Number(_)),
                        ]
                    )
                ),
                "{dialect}"
            );
        }

        // Django and Liquid have no mappings.
        for dialect in [Dialect::Django, Dialect::Liquid] {
            assert!(
                matches!(
                    lex("{{ {a} }}", dialect)[..],
                    tree!(Brace, [tok!(Unexpected('{')), tok!(Ident), tok!(RightDelim(Brace))])
                ),
                "{dialect}"
            );
        }
    }

    #[test]
    fn guard_is_only_a_keyword_as_a_tag_name_in_twig() {
        use crate::kw;

        assert!(matches!(
            lex("{%- guard function guard %}{% endguard -%}", Dialect::Twig)[..],
            [
                tok!(Tree(crate::token::Delimiter::Percent, 3)),
                kw!(Guard),
                tok!(Ident),
                tok!(Ident),
                tok!(Tree(crate::token::Delimiter::Percent, 1)),
                kw!(EndGuard),
            ]
        ));
        assert!(matches!(lex("{{ guard }}", Dialect::Twig)[..], tree!(Brace, [tok!(Ident)])));

        // The other dialects have no `guard` blocks.
        assert!(matches!(lex("{% guard %}", Dialect::Jinja)[..], tree!(Percent, [tok!(Ident)])));
    }

    #[test]
    fn verbatim_is_only_a_keyword_as_a_tag_name() {
        use crate::{
            kw,
            token::Delimiter::{Paren, Percent},
        };

        for dialect in [Dialect::Django, Dialect::Nunjucks, Dialect::Twig] {
            assert!(matches!(
                lex("{% verbatim %}{{ x }}{% endverbatim %}", dialect)[..],
                [
                    tok!(Tree(Percent, 1)),
                    kw!(Verbatim),
                    tok!(Text),
                    tok!(Tree(Percent, 1)),
                    kw!(EndVerbatim),
                ]
            ));
            assert!(matches!(lex("{{ verbatim }}", dialect)[..], tree!(Brace, [tok!(Ident)])));
            assert!(matches!(
                lex("{% set verbatim = 1 %}", dialect)[..],
                [_, tok!(Ident), tok!(Ident), ..]
            ));
            assert!(matches!(
                lex("{% for verbatim in xs %}", dialect)[..],
                tree!(Percent, [kw!(For), tok!(Ident), kw!(In), tok!(Ident)])
            ));
            assert!(matches!(
                lex("{% if verbatim %}", dialect)[..],
                tree!(Percent, [kw!(If), tok!(Ident)])
            ));
        }

        // A Django block can be named, and ends at the end tag that names it.
        assert!(matches!(
            lex("{% verbatim a %}{% endverbatim %}{% endverbatim a %}", Dialect::Django)[..],
            [
                tok!(Tree(Percent, 2)),
                kw!(Verbatim),
                tok!(Ident),
                tok!(Text),
                tok!(Tree(Percent, 2)),
                kw!(EndVerbatim),
                tok!(Ident),
            ]
        ));

        // A tree in the tag, e.g. `(b)`, leaves the block to the tag's own.
        assert!(matches!(
            lex("{% verbatim a(b) %}{{ x }}{% endverbatim a(b) %}", Dialect::Django)[..],
            [
                tok!(Tree(Percent, _)),
                kw!(Verbatim),
                tok!(Ident),
                tok!(Tree(Paren, 1)),
                tok!(Ident),
                tok!(Text),
                tok!(Tree(Percent, _)),
                kw!(EndVerbatim),
                ..
            ]
        ));

        // A Nunjucks block ends at the end tag that closes it.
        assert!(matches!(
            lex("{% raw %}{% raw %}{% endraw %}{%- endraw %}{% endraw %}", Dialect::Nunjucks)[..],
            [tok!(Tree(Percent, 1)), kw!(Raw), tok!(Text), tok!(Tree(Percent, 1)), kw!(EndRaw)]
        ));

        // Jinja and Liquid have no `verbatim` blocks.
        assert!(matches!(lex("{% verbatim %}", Dialect::Jinja)[..], tree!(Percent, [tok!(Ident)])));
    }

    #[test]
    fn include_names_a_path_in_liquid() {
        use crate::kw;

        // The path is one token, up to the whitespace or the end of the tag
        // after it, with the spaces in its `{{ }}`.
        for source in [
            "{% include /nav/links.html %}",
            "{%- include {{ page.lang }}/head.html -%}",
            "{% include icons/{{ icon | append: '.svg' }}%}",
        ] {
            assert!(
                matches!(
                    lex(source, Dialect::Liquid)[..],
                    tree!(Percent, [kw!(Include), tok!(Path)])
                ),
                "{source}"
            );
        }

        assert!(matches!(
            lex("{% include_relative a.md title=\"A\" -%}", Dialect::Liquid)[..],
            tree!(Percent, [kw!(IncludeRelative), tok!(Path), tok!(Ident), tok!(Eq), tok!(Str)])
        ));

        // A `{{` without its `}}` before the end of the tag is part of a word.
        assert!(matches!(
            lex("{% include {{ file %}", Dialect::Liquid)[..],
            tree!(Percent, [kw!(Include), tok!(Path), tok!(Ident)])
        ));

        // A file named with a string is lexed as usual, as Shopify names it.
        assert!(matches!(
            lex("{% include 'product' with p %}", Dialect::Liquid)[..],
            tree!(Percent, [kw!(Include), tok!(Str), kw!(With), tok!(Ident)])
        ));

        // A comma ends the path, and starts Shopify's arguments.
        assert!(matches!(
            lex("{% include card, a: 1 %}", Dialect::Liquid)[..],
            tree!(
                Percent,
                [kw!(Include), tok!(Path), tok!(Comma), tok!(Ident), tok!(Colon), tok!(Number(_))]
            )
        ));

        // `include_relative` is a name elsewhere, and the other dialects have
        // no paths.
        assert!(matches!(
            lex("{{ include_relative }}", Dialect::Liquid)[..],
            tree!(Brace, [tok!(Ident)])
        ));
        assert!(matches!(
            lex("{% include nav/links.html %}", Dialect::Jinja)[..],
            tree!(
                Percent,
                [kw!(Include), tok!(Ident), tok!(Slash), tok!(Ident), tok!(Dot), tok!(Ident)]
            )
        ));
    }

    #[test]
    fn a_tag_name_ends_at_a_dash_in_liquid() {
        use crate::{kw, token::Delimiter};

        // The `-` after the name isn't a whitespace control marker, unless it
        // is next to the `%}`.
        assert!(matches!(
            lex("{%- endfor- %}", Dialect::Liquid)[..],
            tree!(Percent, [kw!(EndFor), tok!(Minus)])
        ));
        assert!(matches!(lex("{% endfor-%}", Dialect::Liquid)[..], tree!(Percent, [kw!(EndFor)])));
        assert!(matches!(
            lex("{% endif? %}", Dialect::Liquid)[..],
            tree!(Percent, [kw!(EndIf), tok!(Unexpected('?'))])
        ));

        // The name of a line of a `liquid` tag too.
        assert!(matches!(
            lex("{% liquid\nendfor-\n%}", Dialect::Liquid)[..],
            [
                tok!(Tree(Delimiter::Percent, 4)),
                kw!(Liquid),
                tok!(Tree(Delimiter::Line, 2)),
                kw!(EndFor),
                tok!(Minus),
            ]
        ));

        // A name elsewhere can have a `-`, and end with a `?`.
        assert!(matches!(
            lex("{% if gift-card? %}", Dialect::Liquid)[..],
            tree!(Percent, [kw!(If), tok!(Ident)])
        ));

        // The other dialects read the name with its `-`.
        assert!(matches!(lex("{% endfor- %}", Dialect::Jinja)[..], tree!(Percent, [tok!(Ident)])));
    }

    #[test]
    fn raw_ends_at_its_end_tag_whatever_follows_its_name_in_liquid() {
        use crate::{kw, token::Delimiter};

        assert!(matches!(
            lex("{% raw %}{{ x }}{% endraw x %}", Dialect::Liquid)[..],
            [
                tok!(Tree(Delimiter::Percent, 1)),
                kw!(Raw),
                tok!(Text),
                tok!(Tree(Delimiter::Percent, 2)),
                kw!(EndRaw),
                tok!(Ident),
            ]
        ));

        // A tag whose name only starts with `endraw` isn't the end tag.
        assert!(matches!(
            lex("{% raw %}{% endraws %}{% endraw %}", Dialect::Liquid)[..],
            [
                tok!(Tree(Delimiter::Percent, 1)),
                kw!(Raw),
                tok!(Text),
                tok!(Tree(Delimiter::Percent, 1)),
                kw!(EndRaw),
            ]
        ));

        // Jinja's `raw` only ends at `{% endraw %}`, so the rest is its text.
        assert!(matches!(
            lex("{% raw %}{{ x }}{% endraw x %}", Dialect::Jinja)[..],
            [tok!(Tree(Delimiter::Percent, 1)), kw!(Raw), tok!(Text)]
        ));
    }

    #[test]
    fn a_comment_after_text_holds_the_tags_in_it() {
        let source = "<p>{# {% if a %} #}</p>";
        for dialect in [Dialect::Django, Dialect::Jinja, Dialect::Nunjucks, Dialect::Twig] {
            assert!(
                matches!(lex(source, dialect)[..], [tok!(Text), tok!(Comment), tok!(Text)]),
                "{dialect}"
            );
        }

        // `{# #}` is text in Liquid, so the tag in it is a tag.
        assert!(matches!(
            lex(source, Dialect::Liquid)[..],
            [tok!(Text), tok!(Tree(crate::token::Delimiter::Percent, _)), .., tok!(Text)]
        ));
    }

    #[test]
    fn a_comment_block_ends_where_liquid_ends_it() {
        use crate::{kw, token::Delimiter::Percent};

        // The contents of a comment are one piece of text, and what is after
        // its end tag is text too.
        for contents in [
            "{{ x }",
            "{{ 'x }}",
            "{% if a %}",
            "don't",
            "{{ x {% endcomment %}",
            "{% x {% endcomment %}",
            "{{{%}{% endcomment %}",
            "{% x 'a %}",
            "{% endcommentx %}",
            "{% comment %}{%- endcomment -%}",
            "{%- comment %}{% comment %}{% endcomment %}{% endcomment x %}",
            "{% raw %}{% endcomment %}{{ {%- endraw %}",
        ] {
            let source = format!("{{% comment %}}{contents}{{% endcomment %}}b");
            assert!(
                matches!(
                    lex(&source, Dialect::Liquid)[..],
                    [
                        tok!(Tree(Percent, 1)),
                        kw!(Comment),
                        tok!(Text),
                        tok!(Tree(Percent, 1)),
                        kw!(EndComment),
                        tok!(Text),
                    ]
                ),
                "{contents}"
            );
        }

        // One that nothing ends holds the rest of the source.
        for contents in ["", "{% comment %}{% endcomment %}", "{% raw %}{% endcomment %}", "{%"] {
            let source = format!("{{% comment %}}{contents} b");
            assert!(
                matches!(
                    lex(&source, Dialect::Liquid)[..],
                    [tok!(Tree(Percent, 1)), kw!(Comment), tok!(Text)]
                ),
                "{contents}"
            );
        }
    }

    #[test]
    fn a_comment_in_a_liquid_tag_ends_at_a_line() {
        use crate::{
            kw,
            token::Delimiter::{Line, Percent},
        };

        for contents in ["don't", "a endcomment", "endcommentx", "comment\n  endcomment", "{{ x"] {
            let source =
                format!("{{% liquid\n  comment x\n  {contents}\n  endcomment y\n  break -%}}");
            assert!(
                matches!(
                    lex(&source, Dialect::Liquid)[..],
                    [
                        tok!(Tree(Percent, _)),
                        kw!(Liquid),
                        tok!(Tree(Line, 2)),
                        kw!(Comment),
                        tok!(Ident),
                        tok!(Text),
                        tok!(Tree(Line, 2)),
                        kw!(EndComment),
                        tok!(Ident),
                        tok!(Tree(Line, 1)),
                        kw!(Break),
                    ]
                ),
                "{contents}"
            );
        }

        // One that no line ends holds the rest of the tag.
        assert!(matches!(
            lex("{% liquid\ncomment\n{% endcomment -%}b", Dialect::Liquid)[..],
            [
                tok!(Tree(Percent, 4)),
                kw!(Liquid),
                tok!(Tree(Line, 1)),
                kw!(Comment),
                tok!(Text),
                tok!(Text),
            ]
        ));
    }

    #[test]
    fn tilde_is_only_a_trim_marker_in_twig() {
        assert!(matches!(lex("{{ a ~}}", Dialect::Twig)[..], tree!(Brace, [tok!(Ident)])));
        assert!(matches!(
            lex("{{ a ~}}", Dialect::Jinja)[..],
            tree!(Brace, [tok!(Ident), tok!(Tilde)])
        ));
    }
}
