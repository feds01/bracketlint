//! The lexer token package, contains all of the utilities for working with
//! tokens, including the definitions of the tokens themselves.

pub mod cursor;
mod patterns;

use core::fmt;

use bl_ast::{ByteRange, Keyword};
use derive_more::Constructor;

#[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
pub enum Delimiter {
    /// Parenthesis, `(` or `)`
    Paren,

    /// Percent braces `{%` or `%}`
    Percent,

    /// Braces, `{{` or `}}`
    Brace,

    /// Bracket, `[` or `]`
    Bracket,

    /// Curly braces, `{` or `}`, around a mapping in Jinja, Nunjucks and Twig,
    /// e.g. `{'a': 1}`.
    Curly,

    /// A line of a Liquid `{% liquid %}` tag, which is a tag without
    /// delimiters. It holds the line's tokens, up to the end of the line.
    Line,
}

impl Delimiter {
    /// Get the left hand side of the delimiter.
    pub const fn left(&self) -> &'static str {
        match self {
            Delimiter::Paren => "(",
            Delimiter::Percent => "{%",
            Delimiter::Brace => "{{",
            Delimiter::Bracket => "[",
            Delimiter::Curly => "{",
            Delimiter::Line => "",
        }
    }

    /// Get the right hand side of the delimiter.
    pub const fn right(&self) -> &'static str {
        match self {
            Delimiter::Paren => ")",
            Delimiter::Percent => "%}",
            Delimiter::Brace => "}}",
            Delimiter::Bracket => "]",
            Delimiter::Curly => "}",
            Delimiter::Line => "",
        }
    }

    /// Get the width of the delimiter.
    pub const fn width(&self) -> usize {
        match self {
            // `(`, `)`, `{`, `}`, `[`, `]`
            Delimiter::Paren | Delimiter::Bracket | Delimiter::Curly => 1,
            // `{%`, `%}`, `{{`, `}}`
            Delimiter::Percent | Delimiter::Brace => 2,
            Delimiter::Line => 0,
        }
    }

    /// Whether a tree with this delimiter is a tag, i.e. a `{% %}` tree or a
    /// line of a `liquid` tag.
    pub const fn is_tag(&self) -> bool {
        matches!(self, Delimiter::Percent | Delimiter::Line)
    }
}

impl TryFrom<char> for Delimiter {
    type Error = ();

    fn try_from(c: char) -> Result<Delimiter, Self::Error> {
        match c {
            '(' | ')' => Ok(Delimiter::Paren),
            '{' | '}' => Ok(Delimiter::Brace),
            '[' | ']' => Ok(Delimiter::Bracket),
            _ => Err(()),
        }
    }
}

/// Flags for the number token.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum NumberFlags {
    /// A floating point number.
    Float,
    /// An integer number.
    Int,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TokenKind {
    /// Colon, `:`
    Colon,

    /// Comma, `,`
    Comma,

    /// Question mark, `?`, of a conditional in Twig, e.g. `a ? b : c`
    Question,

    /// Two question marks, `??`, in Twig, e.g. `a ?? b`
    QuestionQuestion,

    /// The arrow, `=>`, of an arrow function in Twig, e.g. `x => x.name`
    Arrow,

    /// Dot, `.`
    Dot,

    /// Two dots, `..`, as in a Liquid range like `(1..5)`
    DotDot,

    /// Three dots, `...`, the spread operator in Twig, e.g. `{...defaults}`
    DotDotDot,

    /// Assignment, `=`
    Eq,

    /// Equal to, `==`
    EqEq,

    /// Not equal to, `!=`
    NotEq,

    /// Equal to without converting either side, `===`, in Nunjucks
    EqEqEq,

    /// Not equal to without converting either side, `!==`, in Nunjucks
    NotEqEq,

    /// Greater than, `>`
    Gt,

    /// Greater than or equal to, `>=`
    GtEq,

    /// Less than, `<`
    Lt,

    /// Less than or equal to, `<=`
    LtEq,

    /// The spaceship operator, `<=>`, in Twig
    Spaceship,

    /// Minus, `-`
    Minus,

    /// Plus, `+`
    Plus,

    /// Star, `*`
    Star,

    /// Two stars, `**`, the power operator
    StarStar,

    /// Slash, `/`
    Slash,

    /// Two slashes, `//`, the floor division operator
    SlashSlash,

    /// Tilde, `~`, the string concatenation operator in Jinja, Nunjucks and
    /// Twig
    Tilde,

    /// Exclamation, `!`
    Exclamation,

    /// Pound, `#`
    Pound,

    /// Pipe, `|`
    Pipe,

    /// Percent, `%`
    Percent,

    /// An identifier.
    Ident,

    /// A number literal.
    Number(NumberFlags),

    /// A string literal.
    ///
    /// This is a token that represents a string literal, e.g. `"hello world"`.
    /// A backslash escapes the character after it, e.g. `"say \"hi\""`.
    Str,

    /// Effectively a hunk of text within the source that isn't tokenised from
    /// the context of the template.
    Text,

    /// A path that names a file without quotes, e.g. `nav/links.html` in
    /// Jekyll's `{% include nav/links.html %}`, which can have `{{ }}`
    /// variables in it.
    Path,

    /// A comment token, a hunk of text that should be structurally
    /// ignored, but preserved when rendering the template.
    Comment,

    /// Tree a token indicating the start of a token tree, i.e. some
    /// delimited block of tokens. The `u32` is the length of the tokens
    /// within the tree excluding the delimiters.
    Tree(Delimiter, u32),

    /// Keyword
    Keyword(Keyword),

    /// Delimiters `(`, `{`, `[`, doesn't include `<`.
    LeftDelim(Delimiter),

    /// Delimiters `)`, `}`, `]`, doesn't include `>`.
    RightDelim(Delimiter),

    /// A token that was unexpected by the lexer, e.g. a unicode symbol not
    /// within string literal.
    Unexpected(char),

    /// Error token within the tokenisation process, essentially aiding deferred
    /// error reporting
    Err,
}

impl TokenKind {
    /// Check if a token is a literal value.
    pub fn is_lit(&self) -> bool {
        matches!(
            self,
            TokenKind::Str
                | TokenKind::Number(_)
                | TokenKind::Keyword(Keyword::True | Keyword::False)
        )
    }

    /// Check if a token is a tree token.
    pub fn is_tree(&self) -> bool {
        matches!(self, TokenKind::Tree(_, _))
    }

    /// Check if a token is the tree of a tag, see [Delimiter::is_tag].
    pub fn is_tag_tree(&self) -> bool {
        matches!(self, TokenKind::Tree(delimiter, _) if delimiter.is_tag())
    }

    pub fn is_soft_keyword(&self) -> bool {
        matches!(self, TokenKind::Keyword(Keyword::True | Keyword::False | Keyword::Load))
    }

    /// This function is used to create an error message representing when a
    /// token was unexpectedly encountered or was expected in a particular
    /// context.
    pub fn as_error_string(&self) -> String {
        match self {
            TokenKind::Unexpected(atom) => format!("an unknown character `{atom}`"),
            TokenKind::Str => "a string literal".to_string(),
            TokenKind::Number(_) => "a number".to_string(),
            TokenKind::Text => "text".to_string(),
            TokenKind::Path => "a path".to_string(),
            TokenKind::Keyword(kwd) => format!("the keyword `{kwd}`"),
            TokenKind::Ident => "an identifier".to_string(),
            kind => format!("a `{kind}`"),
        }
    }

    pub fn is_unary_op(&self) -> bool {
        matches!(self, TokenKind::Keyword(Keyword::Not) | TokenKind::Minus | TokenKind::DotDotDot)
    }

    /// Check if a token starts an expression.
    pub fn starts_expr(&self) -> bool {
        match self {
            kind if kind.is_lit() => true,
            TokenKind::Ident => true,
            TokenKind::Keyword(keyword) if keyword.identifier_like() => true,
            TokenKind::LeftDelim(Delimiter::Paren | Delimiter::Bracket | Delimiter::Brace) => true,
            _ => false,
        }
    }

    pub fn is_ident_like(&self) -> bool {
        match self {
            TokenKind::Ident => true,
            TokenKind::Keyword(kwd) => kwd.identifier_like(),
            _ => false,
        }
    }
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TokenKind::Eq => write!(f, "="),
            TokenKind::EqEq => write!(f, "=="),
            TokenKind::NotEq => write!(f, "!="),
            TokenKind::EqEqEq => write!(f, "==="),
            TokenKind::NotEqEq => write!(f, "!=="),
            TokenKind::Lt => write!(f, "<"),
            TokenKind::LtEq => write!(f, "<="),
            TokenKind::Spaceship => write!(f, "<=>"),
            TokenKind::Gt => write!(f, ">"),
            TokenKind::GtEq => write!(f, ">="),
            TokenKind::Minus => write!(f, "-"),
            TokenKind::Plus => write!(f, "+"),
            TokenKind::Star => write!(f, "*"),
            TokenKind::StarStar => write!(f, "**"),
            TokenKind::Slash => write!(f, "/"),
            TokenKind::SlashSlash => write!(f, "//"),
            TokenKind::Tilde => write!(f, "~"),
            TokenKind::Percent => write!(f, "%"),
            TokenKind::Exclamation => write!(f, "!"),
            TokenKind::Dot => write!(f, "."),
            TokenKind::DotDot => write!(f, ".."),
            TokenKind::DotDotDot => write!(f, "..."),
            TokenKind::Colon => write!(f, ":"),
            TokenKind::Pound => write!(f, "#"),
            TokenKind::Comma => write!(f, ","),
            TokenKind::Question => write!(f, "?"),
            TokenKind::QuestionQuestion => write!(f, "??"),
            TokenKind::Arrow => write!(f, "=>"),
            TokenKind::Pipe => write!(f, "|"),
            TokenKind::LeftDelim(delim) => write!(f, "{}", delim.left()),
            TokenKind::RightDelim(delim) => write!(f, "{}", delim.right()),
            TokenKind::Tree(delim, _) => write!(f, "{}...{}", delim.left(), delim.right()),
            TokenKind::Str => write!(f, "<string>"),
            TokenKind::Keyword(kwd) => kwd.fmt(f),
            TokenKind::Ident => write!(f, "<identifier>"),
            TokenKind::Number(_) => write!(f, "<number>"),
            TokenKind::Text => write!(f, "<text>"),
            TokenKind::Path => write!(f, "<path>"),
            TokenKind::Comment => write!(f, "<comment>"),

            TokenKind::Unexpected(atom) => write!(f, "{atom}"),
            TokenKind::Err => write!(f, "<error>"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Constructor)]
pub struct Token {
    /// The kind of token.
    pub kind: TokenKind,

    /// The [ByteRange] of the token within the source.
    pub span: ByteRange,
}
