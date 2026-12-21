//! Definitions of the template dialects that bracketlint understands.

use std::path::Path;

use serde::Deserialize;
use strum::{Display, EnumString, IntoStaticStr, VariantArray};

use crate::{
    BinOp, UnaryOp,
    keywords::{Keyword, KeywordTable},
    names::NameSet,
};

/// A list of names, written as words, e.g. `names![else endif if]`, so that a
/// long list of them takes a few lines. The names are sorted, so that a name is
/// found in them by a binary search.
macro_rules! names {
    ($($name:tt)*) => {
        &[$(stringify!($name)),*]
    };
}

/// The template language that a file is written in. It is either given with
/// `--dialect`, or picked from the file extension, see [Dialect::from_path].
///
/// The lowercase name of a dialect, e.g. `liquid`, is what `--dialect` accepts.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Default,
    Display,
    EnumString,
    IntoStaticStr,
    VariantArray,
    Deserialize,
)]
#[strum(serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum Dialect {
    /// [Django] templates, used when nothing else identifies the dialect.
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/language/
    #[default]
    Django,
    /// [Jinja] templates.
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/
    Jinja,
    /// [Liquid] templates.
    ///
    /// [Liquid]: https://shopify.github.io/liquid/
    Liquid,
    /// [Nunjucks] templates, which are close to Jinja's.
    ///
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html
    Nunjucks,
    /// [Twig] templates.
    ///
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html
    Twig,
}

impl Dialect {
    /// All of the dialects.
    pub const ALL: &'static [Dialect] = <Dialect as VariantArray>::VARIANTS;

    /// The name of the dialect, as accepted by `--dialect`.
    pub fn name(self) -> &'static str {
        self.into()
    }

    /// The name of the dialect as it is written in prose, e.g. `Liquid`.
    pub const fn title(self) -> &'static str {
        match self {
            Dialect::Django => "Django",
            Dialect::Jinja => "Jinja",
            Dialect::Liquid => "Liquid",
            Dialect::Nunjucks => "Nunjucks",
            Dialect::Twig => "Twig",
        }
    }

    /// The file extension that identifies the dialect, if it has its own.
    /// Django templates use `.html`, which every dialect uses. [Nunjucks]
    /// templates use `.njk`.
    ///
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#file-extensions
    pub const fn extension(self) -> Option<&'static str> {
        match self {
            Dialect::Django => None,
            Dialect::Jinja => Some("jinja"),
            Dialect::Liquid => Some("liquid"),
            Dialect::Nunjucks => Some("njk"),
            Dialect::Twig => Some("twig"),
        }
    }

    /// The dialect that the extension of `path` identifies, if any.
    pub fn from_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?;
        Self::ALL.iter().copied().find(|dialect| dialect.extension() == Some(extension))
    }

    /// Whether `{# ... #}` is a comment, as in [Django], [Jinja], [Nunjucks]
    /// and [Twig]. Liquid has no such comment, so it is text there.
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/language/#comments
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#comments
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#comments
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#comments
    pub fn has_hash_comments(self) -> bool {
        matches!(self, Dialect::Django | Dialect::Jinja | Dialect::Nunjucks | Dialect::Twig)
    }

    /// Whether `{% raw %}` blocks exist, as in [Jinja], [Liquid] and
    /// [Nunjucks], whose contents are output as they are written. [Django] and
    /// [Twig] have `{% verbatim %}` instead, which Nunjucks has too, see
    /// [Dialect::has_verbatim_blocks].
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#escaping
    /// [Liquid]: https://shopify.github.io/liquid/tags/template/#raw
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#raw
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#verbatim
    /// [Twig]: https://twig.symfony.com/doc/3.x/tags/verbatim.html
    pub fn has_raw_blocks(self) -> bool {
        matches!(self, Dialect::Jinja | Dialect::Liquid | Dialect::Nunjucks)
    }

    /// Whether `{% verbatim %}` blocks exist, as in [Django], [Nunjucks] and
    /// [Twig], whose contents are output as they are written, as a
    /// `{% raw %}` block's are, see [Dialect::has_raw_blocks]. A Django block
    /// can be named, see [Dialect::has_named_verbatim_blocks].
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#verbatim
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#verbatim
    /// [Twig]: https://twig.symfony.com/doc/3.x/tags/verbatim.html
    pub fn has_verbatim_blocks(self) -> bool {
        matches!(self, Dialect::Django | Dialect::Nunjucks | Dialect::Twig)
    }

    /// Whether a `{% verbatim %}` block can be named, as in [Django], e.g.
    /// `{% verbatim a %}`, so that it can hold an `{% endverbatim %}`. Its
    /// [lexer] ends the block only at the tag that repeats the opening one's
    /// contents after `end`, e.g. `{% endverbatim a %}`, and reads a tag as
    /// one that opens a block only when it is `verbatim` alone or followed by
    /// a space.
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#verbatim
    /// [lexer]: https://github.com/django/django/blob/6.1.2/django/template/base.py#L445-L456
    pub fn has_named_verbatim_blocks(self) -> bool {
        matches!(self, Dialect::Django)
    }

    /// Whether a `raw` or `verbatim` block can hold another of its kind, as in
    /// [Nunjucks], e.g. `{% raw %}{% raw %}{% endraw %}{% endraw %}`. The
    /// block ends at the end tag that closes it, counting the tags in it that
    /// open and close another, and only tags without whitespace control
    /// markers count, so `{%- endraw %}` is text.
    ///
    /// [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L659-L680
    pub fn raw_blocks_nest(self) -> bool {
        matches!(self, Dialect::Nunjucks)
    }

    /// The tags that open and close a block whose contents are output as they
    /// are written, as the dialect spells them in messages: `raw` and
    /// `endraw` in [Jinja], [Liquid] and [Nunjucks], and `verbatim` and
    /// `endverbatim` in [Django] and [Twig], see [Dialect::has_raw_blocks].
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#escaping
    /// [Liquid]: https://shopify.github.io/liquid/tags/template/#raw
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#raw
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#verbatim
    /// [Twig]: https://twig.symfony.com/doc/3.x/tags/verbatim.html
    pub fn raw_tags(self) -> (&'static str, &'static str) {
        if self.has_raw_blocks() { ("raw", "endraw") } else { ("verbatim", "endverbatim") }
    }

    /// The tags that open and close a block of text to translate, whose
    /// contents are the message as they are written, with the whitespace in
    /// them, unless the block is `trimmed`: `blocktranslate` in [Django], or
    /// `blocktrans`, which it still [registers], and `trans` in [Jinja], and in
    /// Twig as [Symfony] defines it.
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/topics/i18n/translation/#blocktranslate-template-tag
    /// [registers]: https://github.com/django/django/blob/6.1.2/django/templatetags/i18n.py#L456-L457
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#i18n
    /// [Symfony]: https://github.com/symfony/symfony/blob/v7.3.0/src/Symfony/Bridge/Twig/Node/TransNode.php#L109-L129
    pub fn translation_tags(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Dialect::Django => {
                &[("blocktranslate", "endblocktranslate"), ("blocktrans", "endblocktrans")]
            }
            Dialect::Jinja | Dialect::Twig => &[("trans", "endtrans")],
            Dialect::Liquid | Dialect::Nunjucks => &[],
        }
    }

    /// Whether `{% doc %}` blocks exist, as in [Liquid], whose contents are
    /// documentation that is neither rendered nor run. Liquid reads them as
    /// text up to `{% enddoc %}`, so they needn't be valid Liquid.
    ///
    /// [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/doc.rb#L38-L55
    pub fn has_doc_blocks(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether the contents of a `{% comment %}` block are text, which needn't
    /// be valid, as in [Liquid], e.g. the `{{ x }` in
    /// `{% comment %}{{ x }{% endcomment %}`. A `comment` or a `raw` block in
    /// it must still be closed, so the first `{% endcomment %}` may not be the
    /// one that ends it.
    ///
    /// [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/comment.rb#L31-L86
    pub fn comment_blocks_hold_text(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether a `{% %}` tag that starts with `#` is a comment, as in
    /// [Liquid], e.g. `{% # note %}`.
    ///
    /// [Liquid]: https://shopify.github.io/liquid/tags/template/#inline-comments
    pub fn has_inline_comments(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether the `{% liquid %}` tag exists, as in [Liquid], which holds a
    /// tag on each of its lines, without their delimiters.
    ///
    /// [Liquid]: https://shopify.github.io/liquid/tags/template/#liquid
    pub fn has_liquid_tag(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether a name can end with a `?`, as Shopify's properties do, e.g.
    /// `product.gift_card?`. [Liquid's lexer] reads a name as
    /// `[a-zA-Z_][\w-]*\??`.
    ///
    /// [Liquid's lexer]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/lexer.rb#L23
    pub fn names_can_end_with_question_mark(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether the markup of a tag or a `{{ }}` that doesn't parse is kept as
    /// it is written, with a warning, as in [Liquid]'s `warn` error mode. It
    /// parses the markup strictly, and if that fails, records a warning and
    /// parses it again with its lax parser, which takes nearly any markup,
    /// e.g. `{% if (a == b) or c %}`. [Jekyll] parses in this mode by default,
    /// and [prints] each warning. Shopify's own formatter also keeps the markup
    /// of a [tag] or an [output] that doesn't parse as it is written. The other
    /// dialects have no lax parser.
    ///
    /// [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/parser_switching.rb#L38-L44
    /// [Jekyll]: https://github.com/jekyll/jekyll/blob/v4.4.1/lib/jekyll/configuration.rb#L61-L65
    /// [prints]: https://github.com/jekyll/jekyll/blob/v4.4.1/lib/jekyll/renderer.rb#L125-L126
    /// [tag]: https://github.com/Shopify/theme-tools/blob/%40shopify/liquid-html-parser%402.9.2/packages/liquid-html-parser/grammar/liquid-html.ohm#L68-L94
    /// [output]: https://github.com/Shopify/theme-tools/blob/%40shopify/liquid-html-parser%402.9.2/packages/liquid-html-parser/grammar/liquid-html.ohm#L200-L201
    pub fn markup_can_be_lax(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether a tag's name is only word characters, as [Liquid] reads it as
    /// [`TagName`], i.e. `\w+`, so that a `-` or `?` ends it, which a name
    /// can have elsewhere. E.g. `{% endfor- %}` is `endfor` followed by `-`,
    /// which Liquid ignores, see [Dialect::else_and_end_tags_ignore_markup].
    ///
    /// [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/block_body.rb#L7-L8
    /// [`TagName`]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid.rb#L34
    pub fn tag_names_are_word_characters(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// The markers that control the whitespace around a tag when they are
    /// written next to its delimiters, e.g. the `-` in `{%- if x -%}`, as in
    /// [Jinja], [Liquid], [Nunjucks] and [Twig]. Django has none.
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#whitespace-control
    /// [Liquid]: https://shopify.github.io/liquid/basics/whitespace/
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#whitespace-control
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#whitespace-control
    pub fn trim_markers(self) -> &'static [char] {
        match self {
            Dialect::Django => &[],
            Dialect::Jinja => &['-', '+'],
            Dialect::Liquid | Dialect::Nunjucks => &['-'],
            Dialect::Twig => &['-', '~'],
        }
    }

    /// Whether a filter takes a list of arguments, which can be positional or
    /// keyword, e.g. `f: a, b, key: c`, as in [Liquid]. [Django] takes a single
    /// argument, e.g. `f:a`, and Jinja, Nunjucks and Twig take theirs in
    /// parentheses, see
    /// [Dialect::filter_args_in_parentheses].
    ///
    /// [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/variable.rb#L17
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/language/#filters
    pub fn filter_supports_arg_list(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether whitespace can come after a filter's `:` and around the `,`
    /// between its arguments, e.g. `f: a, b`, as [Liquid's docs] write them,
    /// since [Liquid's lexer] skips the whitespace between tokens. [Django]
    /// reads a filter's argument right after its `:`, so `f: a` is an error
    /// there. Jinja, Nunjucks and Twig take a filter's arguments in
    /// parentheses, see [Dialect::filter_args_in_parentheses].
    ///
    /// [Liquid's docs]: https://shopify.github.io/liquid/filters/replace/
    /// [Liquid's lexer]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/lexer.rb#L107
    /// [Django]: https://github.com/django/django/blob/6.1.2/django/template/base.py#L718-L734
    pub fn filter_args_can_be_spaced(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether `{{ }}` takes binary operators, as a tag's condition does, e.g.
    /// `{{ a == b }}`. Jinja's [`Parser.subparse`], Nunjucks'
    /// [`Parser.parseNodes`] and Twig's [`Parser::subparse`] parse it as any
    /// expression. Django's [`FilterExpression`] and Liquid's
    /// [`Variable#strict_parse`] read a single value with its filters.
    ///
    /// [`Parser.subparse`]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L1019-L1022
    /// [`Parser.parseNodes`]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L1317-L1318
    /// [`Parser::subparse`]: https://github.com/twigphp/Twig/blob/v3.30.0/src/Parser.php#L187-L190
    /// [`FilterExpression`]: https://github.com/django/django/blob/6.1.2/django/template/base.py#L739-L752
    /// [`Variable#strict_parse`]: https://github.com/Shopify/liquid/blob/v5.13.0/lib/liquid/variable.rb#L66-L79
    pub fn variable_supports_operators(self) -> bool {
        matches!(self, Dialect::Jinja | Dialect::Nunjucks | Dialect::Twig)
    }

    /// Whether a tag's arguments are separated by commas, as in Liquid's
    /// [`cycle`] and [`render`], e.g. `{% cycle "a", "b" %}` or
    /// `{% include "card", product: product %}`.
    ///
    /// [`cycle`]: https://shopify.github.io/liquid/tags/iteration/#cycle
    /// [`render`]: https://shopify.github.io/liquid/tags/template/#render-parameters
    pub fn requires_comma_separated_args(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether a tag's named arguments are written `name: value`, as in
    /// [Liquid], rather than `name=value`, as in [Django].
    ///
    /// [Liquid]: https://shopify.github.io/liquid/tags/template/#render-parameters
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#include
    pub fn named_args_use_colon(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether a range of integers can be written `(1..n)`, as in [Liquid].
    ///
    /// [Liquid]: https://shopify.github.io/liquid/tags/iteration/#range
    pub fn has_ranges(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether a value can be called with arguments in parentheses, e.g.
    /// `range(3)` or `post.render(user, full=true)`, as in [Jinja], [Nunjucks]
    /// and [Twig].
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#other-operators
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#function-calls
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#functions
    pub fn has_calls(self) -> bool {
        matches!(self, Dialect::Jinja | Dialect::Nunjucks | Dialect::Twig)
    }

    /// Whether a named argument of a call can be written `name: value`, as in
    /// [Twig], e.g. `date(format: 'r')`, as well as `name=value`.
    ///
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#named-arguments
    pub fn call_args_named_with_colon(self) -> bool {
        matches!(self, Dialect::Twig)
    }

    /// Whether `keyword` can name an argument of a call, e.g. the `for` in
    /// `label(for="name")`. In [Jinja], any name before a `=` does. [Nunjucks]
    /// and [Twig] read an expression before it, which any keyword other than
    /// their operators is a name in.
    ///
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L908-L917
    /// [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L1238-L1246
    /// [Twig]: https://github.com/twigphp/Twig/blob/v3.30.0/src/ExpressionParser/Infix/ArgumentsTrait.php#L55-L72
    pub fn keyword_names_call_arg(self, keyword: Keyword) -> bool {
        use Keyword::*;
        match self {
            Dialect::Jinja => true,
            Dialect::Nunjucks => !matches!(keyword, Not),
            Dialect::Twig => !matches!(keyword, And | Or | Not | In | Is),
            Dialect::Django | Dialect::Liquid => false,
        }
    }

    /// Whether an argument of a call can be unpacked into several, as in
    /// [Jinja]: the items of `*args` into positional arguments, and the pairs of
    /// `**kwargs` into named ones, e.g. `url_for('.export', **request.args)`.
    ///
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L899-L906
    pub fn call_args_can_be_unpacked(self) -> bool {
        matches!(self, Dialect::Jinja)
    }

    /// Whether a filter takes its arguments in parentheses, as a call does,
    /// e.g. `join(', ')`, as in [Jinja], [Nunjucks] and [Twig]. Django and
    /// Liquid write them after a `:` instead, see
    /// [Dialect::filter_supports_arg_list].
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#filters
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#filters
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#filters
    pub fn filter_args_in_parentheses(self) -> bool {
        matches!(self, Dialect::Jinja | Dialect::Nunjucks | Dialect::Twig)
    }

    /// Whether parentheses group an expression, e.g. `(a or b) and c`, as in
    /// [Jinja], [Nunjucks] and [Twig]. Django has no grouping, and Liquid's
    /// parentheses hold a range, see [Dialect::has_ranges].
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#logic
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#logic
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#logic
    pub fn has_grouping(self) -> bool {
        matches!(self, Dialect::Jinja | Dialect::Nunjucks | Dialect::Twig)
    }

    /// Whether items separated by commas in parentheses are a tuple, e.g.
    /// `('a', 'b')`, as in [Jinja], which a `for` loop can also unpack into,
    /// e.g. `{% for (a, b), c in items %}`.
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#literals
    pub fn has_tuples(self) -> bool {
        matches!(self, Dialect::Jinja)
    }

    /// Whether items separated by commas in `{{ }}` are a tuple without its
    /// parentheses, e.g. `{{ a, b }}`, as in [Jinja].
    ///
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L1019-L1022
    pub fn variables_take_bare_tuples(self) -> bool {
        matches!(self, Dialect::Jinja)
    }

    /// Whether strings written one after another are one string, as Python's
    /// are, e.g. `"a" "b"` is `"ab"`, as in [Jinja].
    ///
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L662-L669
    pub fn adjacent_strings_concatenate(self) -> bool {
        matches!(self, Dialect::Jinja)
    }

    /// Whether items separated by commas in parentheses are a group of several
    /// expressions, e.g. `(rows.unshift(row), rows)`, as in [Nunjucks], which
    /// [compiles] it to JavaScript's, whose value is the last item's. Jinja's
    /// are a tuple, see [Dialect::has_tuples].
    ///
    /// [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L1147-L1176
    /// [compiles]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/compiler.js#L302-L304
    pub fn has_comma_groups(self) -> bool {
        matches!(self, Dialect::Nunjucks)
    }

    /// Whether items separated by commas in brackets are a list, e.g.
    /// `['a', 'b']`, as in [Jinja], an array in [Nunjucks], and a sequence in
    /// [Twig].
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#literals
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#expressions
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#literals
    pub fn has_lists(self) -> bool {
        matches!(self, Dialect::Jinja | Dialect::Nunjucks | Dialect::Twig)
    }

    /// Whether a value in brackets on its own looks up the variable that the
    /// value names, e.g. `{{ ["product"].title }}` or `{{ [name] }}`, as in
    /// [Liquid], unless it runs in its [strictest mode].
    ///
    /// [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/parser.rb#L56-L63
    /// [strictest mode]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/parse_context.rb#L41
    pub fn has_bare_lookups(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether pairs of keys and values in braces are a mapping, e.g.
    /// `{'a': 1}`, as in [Jinja] and [Nunjucks], where it is a dict, and
    /// [Twig].
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#literals
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#expressions
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#literals
    pub fn has_mappings(self) -> bool {
        matches!(self, Dialect::Jinja | Dialect::Nunjucks | Dialect::Twig)
    }

    /// Whether a key of a mapping can be a name, which is the name's string
    /// rather than a variable, e.g. `{for: id}`, as in [Nunjucks] and [Twig].
    /// A key is an expression in Jinja, so `{name: 1}` takes the variable's
    /// value.
    ///
    /// [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/compiler.js#L318-L319
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#literals
    pub fn mapping_keys_can_be_names(self) -> bool {
        matches!(self, Dialect::Nunjucks | Dialect::Twig)
    }

    /// Whether the value of a mapping's pair can be left out when it is the
    /// variable that its key names, e.g. `{post}` for `{post: post}`, as in
    /// [Twig], see [Dialect::mapping_keys_can_be_names].
    ///
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#literals
    pub fn mapping_values_can_be_left_out(self) -> bool {
        matches!(self, Dialect::Twig)
    }

    /// Whether `===` and `!==` are comparisons, as in [Nunjucks] and [Twig],
    /// which compare without converting either side.
    ///
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#comparisons
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#comparisons
    pub fn has_strict_comparisons(self) -> bool {
        matches!(self, Dialect::Nunjucks | Dialect::Twig)
    }

    /// Whether `<=>` is an operator, as in [Twig], which compares two values
    /// as `-1`, `0` or `1`.
    ///
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#spaceship-operator
    pub fn has_spaceship_operator(self) -> bool {
        matches!(self, Dialect::Twig)
    }

    /// Whether a keyword is a name in an expression, e.g. `{{ for }}` or the
    /// parameter `for` of a macro, as in [Jinja] and [Twig], whose keywords
    /// are names that only their tags read as keywords. The keywords that
    /// their expressions have, such as `and`, aren't.
    ///
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L648-L661
    /// [Twig]: https://github.com/twigphp/Twig/blob/v3.30.0/src/ExpressionParser/Prefix/LiteralExpressionParser.php#L37-L56
    pub fn keywords_are_names(self) -> bool {
        matches!(self, Dialect::Jinja | Dialect::Twig)
    }

    /// Whether a string is translated when it is written `_("...")`, as in
    /// [Django], e.g. `{{ value|default:_("None") }}`. It is a string, rather
    /// than a call.
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/topics/i18n/translation/#string-literals-passed-to-tags-and-filters
    pub fn has_translated_strings(self) -> bool {
        matches!(self, Dialect::Django)
    }

    /// Whether `then if condition else otherwise` is an expression, as in
    /// [Jinja] and [Nunjucks], whose `else otherwise` can be left out.
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#if-expression
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#if-expression
    pub fn has_inline_if(self) -> bool {
        matches!(self, Dialect::Jinja | Dialect::Nunjucks)
    }

    /// Whether `?` is an operator, as in [Twig]: the conditional
    /// `condition ? then : otherwise`, whose `: otherwise` can be left out,
    /// and the binary `a ?: b` and `a ?? b`.
    ///
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#other-operators
    pub fn has_conditional_operators(self) -> bool {
        matches!(self, Dialect::Twig)
    }

    /// Whether `=` assigns to a variable in an expression, as in [Twig] since
    /// 3.23, e.g. `{{ b = 1 + 3 }}`, which bracketlint doesn't parse. It can
    /// assign to a variable, or to a sequence or a mapping, which destructures
    /// the value, but not to anything else, see [`AssignmentExpressionParser`].
    ///
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#templates-assignment-operator
    /// [`AssignmentExpressionParser`]: https://github.com/twigphp/Twig/blob/v3.30.0/src/ExpressionParser/Infix/AssignmentExpressionParser.php#L44-L46
    pub fn has_assignment_operator(self) -> bool {
        matches!(self, Dialect::Twig)
    }

    /// Whether a subscript is an expression, which can have operators, e.g.
    /// `items[i + 1]`, as in [Jinja], [Nunjucks] and [Twig], rather than a
    /// value, as in Django and Liquid. Jinja and Twig also take a slice there,
    /// see [Dialect::has_slices].
    ///
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L840-L870
    /// [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L711-L721
    /// [Twig]: https://github.com/twigphp/Twig/blob/v3.30.0/src/ExpressionParser/Infix/SquareBracketExpressionParser.php#L38-L45
    pub fn subscripts_take_operators(self) -> bool {
        matches!(self, Dialect::Jinja | Dialect::Nunjucks | Dialect::Twig)
    }

    /// Whether a subscript can be a slice, e.g. `items[1:]`, as in [Jinja],
    /// whose slices can also have a step, e.g. `items[::2]`, and [Twig].
    ///
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L840-L870
    /// [Twig]: https://twig.symfony.com/doc/3.x/filters/slice.html
    pub fn has_slices(self) -> bool {
        matches!(self, Dialect::Jinja | Dialect::Twig)
    }

    /// Whether the template that `extends`, `include` and `import` name is an
    /// expression, which can have operators, e.g.
    /// `{% include "icons/" ~ icon ~ ".svg" %}`, as in [Jinja], [Nunjucks] and
    /// Twig's [`include`], [`extends`] and [`import`], which can also name
    /// `_self`. Django and Liquid read a value with its filters.
    ///
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L328-L366
    /// [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L285-L437
    /// [`include`]: https://twig.symfony.com/doc/3.x/tags/include.html
    /// [`extends`]: https://twig.symfony.com/doc/3.x/tags/extends.html#conditional-inheritance
    /// [`import`]: https://github.com/twigphp/Twig/blob/v3.30.0/src/TokenParser/ImportTokenParser.php#L31
    pub fn template_names_take_operators(self) -> bool {
        matches!(self, Dialect::Jinja | Dialect::Nunjucks | Dialect::Twig)
    }

    /// Whether `import` can end with `with context` or `without context`, which
    /// decides whether the template that it imports sees this one's variables,
    /// as in [Jinja] and [Nunjucks], e.g.
    /// `{% import "forms.html" as forms with context %}`. Jinja's `include`
    /// takes them too, see [Dialect::include_takes_context].
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#import-context-behavior
    /// [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L263-L302
    pub fn import_takes_context(self) -> bool {
        matches!(self, Dialect::Jinja | Dialect::Nunjucks)
    }

    /// Whether `include` can end with `with context` or `without context`, as
    /// in [Jinja], e.g. `{% include "header.html" without context %}`. Twig's
    /// `with` takes the variables to pass instead, so `with context` passes
    /// the variable `context` there.
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#import-context-behavior
    pub fn include_takes_context(self) -> bool {
        matches!(self, Dialect::Jinja)
    }

    /// Whether `include` can name its file with a path rather than a string,
    /// as Jekyll's [`include`] does in Liquid, and take parameters written
    /// `name=value`, e.g. `{% include nav.html title="Docs" all=true %}`. The
    /// path can have [variables] in it, e.g. `{{ page.lang }}/head.html`.
    /// Jekyll's [`include_relative`] takes the same, for a file relative to
    /// the template. [Jekyll's source] reads the file as the first word of the
    /// tag, or the part with its `{{ }}`, as [LiquidJS] does with its
    /// `jekyllInclude` option. A file named with a string is read as Shopify's
    /// `include` names it.
    ///
    /// [`include`]: https://jekyllrb.com/docs/includes/#passing-parameters-to-includes
    /// [variables]: https://jekyllrb.com/docs/includes/#using-variables-names-for-the-include-file
    /// [`include_relative`]: https://jekyllrb.com/docs/includes/#including-files-relative-to-another-file
    /// [Jekyll's source]: https://github.com/jekyll/jekyll/blob/v4.4.1/lib/jekyll/tags/include.rb#L6-L30
    /// [LiquidJS]: https://liquidjs.com/tutorials/options.html#Jekyll-include
    pub fn include_takes_paths(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether a block's name is any word, up to a space, e.g.
    /// `{% block table.caption %}`, as in [Django], which splits its tag on
    /// spaces. The other dialects take a name.
    ///
    /// [Django]: https://github.com/django/django/blob/6.1.2/django/template/loader_tags.py#L221-L224
    pub fn block_names_are_words(self) -> bool {
        matches!(self, Dialect::Django)
    }

    /// Whether a block can be `scoped`, which gives it the variables of the
    /// scope that it is in, or `required`, which a child template has to
    /// override, as in [Jinja], e.g. `{% block item scoped required %}`.
    ///
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L296-L300
    pub fn has_block_modifiers(self) -> bool {
        matches!(self, Dialect::Jinja)
    }

    /// Whether `...` unpacks a value into the sequence, mapping or call that
    /// it is in, as in [Twig], e.g. `{...defaults, size: 2}` or
    /// `max(...sizes)`. It is a prefix [operator] there, so it can start
    /// any expression, as in `{{ ...attributes }}`, which a [component]
    /// takes its attributes from.
    ///
    /// [Twig]: https://twig.symfony.com/doc/3.x/templates.html#other-operators
    /// [operator]: https://github.com/twigphp/Twig/blob/v3.30.0/src/Extension/CoreExtension.php#L344
    /// [component]: https://github.com/symfony/ux-twig-component/blob/v2.31.0/src/Twig/TwigPreLexer.php#L224-L227
    pub fn has_spread_operator(self) -> bool {
        matches!(self, Dialect::Twig)
    }

    /// Whether a value can be an arrow function, as in [Twig], e.g.
    /// `x => x.name` or `(a, b) => a + b`, which filters such as `map` take.
    ///
    /// [Twig]: https://github.com/twigphp/Twig/blob/v3.30.0/src/ExpressionParser/Infix/ArrowExpressionParser.php#L28-L32
    pub fn has_arrow_functions(self) -> bool {
        matches!(self, Dialect::Twig)
    }

    /// Whether a test's argument can be written after it without parentheses,
    /// e.g. `loop.index is divisibleby 3`, as in [Jinja], which takes a single
    /// value there.
    ///
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L971-L986
    pub fn test_arg_needs_no_parentheses(self) -> bool {
        matches!(self, Dialect::Jinja)
    }

    /// Whether the name of a test can be two words, as Twig's [`same as`] and
    /// [`divisible by`] are, e.g. `x is same as(false)`, and as those that a
    /// project registers can be, e.g. Craft's `instance of`. Twig's
    /// [`Parser::getTest`] reads a second name after a test's as part of it.
    ///
    /// [`same as`]: https://twig.symfony.com/doc/3.x/tests/sameas.html
    /// [`divisible by`]: https://twig.symfony.com/doc/3.x/tests/divisibleby.html
    /// [`Parser::getTest`]: https://github.com/twigphp/Twig/blob/v3.30.0/src/Parser.php#L541-L569
    pub fn has_two_word_tests(self) -> bool {
        matches!(self, Dialect::Twig)
    }

    /// Whether the iterator of a `for` loop is an expression, which can have
    /// operators, e.g. `{% for i in 1..n %}`, as in [Jinja], [Nunjucks] and
    /// [Twig]. Django and Liquid read a value with its filters.
    ///
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L240-L243
    /// [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L191
    /// [Twig]: https://github.com/twigphp/Twig/blob/v3.30.0/src/TokenParser/ForTokenParser.php#L39-L40
    pub fn loop_iterator_takes_operators(self) -> bool {
        matches!(self, Dialect::Jinja | Dialect::Nunjucks | Dialect::Twig)
    }

    /// Whether the iterator of a `for` loop can be a conditional expression,
    /// e.g. `{% for x in a ? b : c %}`, as in [Nunjucks], whose
    /// [`parseExpression`] reads an inline `if`, and [Twig], whose
    /// [`Parser::parseExpression`] reads `? :` at the precedence it starts at.
    /// [Jinja] reads it without one, since an `if` after it is the loop's
    /// filter.
    ///
    /// [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L191
    /// [`parseExpression`]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L753-L756
    /// [Twig]: https://github.com/twigphp/Twig/blob/v3.30.0/src/TokenParser/ForTokenParser.php#L40
    /// [`Parser::parseExpression`]: https://github.com/twigphp/Twig/blob/v3.30.0/src/Parser.php#L414
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L240-L243
    pub fn loop_iterator_takes_conditionals(self) -> bool {
        matches!(self, Dialect::Nunjucks | Dialect::Twig)
    }

    /// Whether the filter of a `for` loop is an expression, which can have
    /// operators, e.g. `{% for e in errors if e is string %}`, as in [Jinja].
    ///
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L245-L246
    pub fn loop_filter_takes_operators(self) -> bool {
        matches!(self, Dialect::Jinja)
    }

    /// Whether a `for` loop can be `recursive`, as in [Jinja], whose body then
    /// calls `loop` to loop over the children of an item, e.g.
    /// `{% for item in menu recursive %}`. The word comes after the loop's
    /// [filter], if it has one.
    ///
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#for
    /// [filter]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L245-L247
    pub fn has_recursive_loops(self) -> bool {
        matches!(self, Dialect::Jinja)
    }

    /// Whether the assignments of a `{% with %}` block are separated by
    /// commas, and their values are expressions, which can have operators,
    /// e.g. `{% with classes = classes or [], level = 1 %}`, as in [Jinja].
    /// Django's are separated by spaces, and their values are a value with
    /// its filters.
    ///
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L273-L284
    pub fn with_assignments_take_operators(self) -> bool {
        matches!(self, Dialect::Jinja)
    }

    /// Whether a block can be written as a single tag whose content is the
    /// value of an expression, e.g. `{% block title page_title|title %}`, as
    /// in [Twig].
    ///
    /// [Twig]: https://twig.symfony.com/doc/3.x/tags/extends.html#block-shortcuts
    pub fn has_block_shortcuts(self) -> bool {
        matches!(self, Dialect::Twig)
    }

    /// Whether `{% embed %}` blocks exist, as in [Twig], whose blocks override
    /// those of the template that it embeds, rather than those of the
    /// template that they are written in.
    ///
    /// [Twig]: https://twig.symfony.com/doc/3.x/tags/embed.html
    pub fn has_embed_blocks(self) -> bool {
        matches!(self, Dialect::Twig)
    }

    /// Whether `{% extends %}` has to be the first tag of a template, as in
    /// [Django], which rejects a template with a tag, a `{{ }}` or a
    /// `{% comment %}` block before it, though it takes text and `{# #}`
    /// comments. The other dialects take tags before it.
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/language/#template-inheritance
    pub fn extends_must_be_first_tag(self) -> bool {
        matches!(self, Dialect::Django)
    }

    /// Whether the output of a template before its `{% extends %}` is
    /// rendered, before the template that it extends, as in [Django], which
    /// takes only text there, and [Jinja]. [Nunjucks] renders only the
    /// template that it extends, and [Twig] rejects output outside blocks, see
    /// [Dialect::rejects_output_outside_blocks].
    ///
    /// [Django]: https://github.com/django/django/blob/6.1.4/django/template/base.py#L617-L629
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#child-template
    /// [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/compiler.js#L1127-L1133
    /// [Twig]: https://github.com/twigphp/Twig/blob/v3.32.0/src/NodeVisitor/CorrectnessNodeVisitor.php#L102-L105
    pub fn renders_output_before_extends(self) -> bool {
        matches!(self, Dialect::Django | Dialect::Jinja)
    }

    /// Whether a template that extends another is rejected if it has output
    /// outside its blocks, before or after its `{% extends %}`, as in [Twig].
    /// The other dialects don't render it, see
    /// [Dialect::renders_output_before_extends].
    ///
    /// [Twig]: https://github.com/twigphp/Twig/blob/v3.32.0/src/NodeVisitor/CorrectnessNodeVisitor.php#L102-L105
    pub fn rejects_output_outside_blocks(self) -> bool {
        matches!(self, Dialect::Twig)
    }

    /// Whether a `{% with %}` block takes an expression whose value is a
    /// mapping of its variables, e.g. `{% with {a: 1} only %}`, as in [Twig],
    /// rather than assignments, as in Django and Jinja.
    ///
    /// [Twig]: https://twig.symfony.com/doc/3.x/tags/with.html
    pub fn with_takes_an_expression(self) -> bool {
        matches!(self, Dialect::Twig)
    }

    /// Whether `{% guard %}` blocks exist, as in Twig's [`guard`], which
    /// renders its body if the function, filter or test that it names
    /// exists, and else the part after its `{% else %}`, e.g.
    /// `{% guard function importmap %}`. Twig's [`GuardTokenParser`] reads a
    /// second name after a test's as part of it, e.g. `same as`.
    ///
    /// [`guard`]: https://twig.symfony.com/doc/3.x/tags/guard.html
    /// [`GuardTokenParser`]: https://github.com/twigphp/Twig/blob/v3.30.0/src/TokenParser/GuardTokenParser.php#L36-L40
    pub fn has_guard_blocks(self) -> bool {
        matches!(self, Dialect::Twig)
    }

    /// Whether [`nil`], `null`, `blank` and [`empty`] are literals, along with
    /// `true` and `false`, e.g. `{% if items == empty %}`. The other dialects
    /// read them as names like any other.
    ///
    /// [`nil`]: https://shopify.github.io/liquid/basics/types/#nil
    /// [`empty`]: https://shopify.github.io/liquid/basics/types/#emptydrop
    pub fn has_nil_and_empty_literals(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether a loop takes parameters after its iterator, as in [Liquid],
    /// which can be separated by commas, e.g.
    /// `{% for item in items limit: 2, offset: 1 %}`.
    ///
    /// [Liquid]: https://shopify.github.io/liquid/tags/iteration/#for-parameters
    pub fn has_loop_params(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether an assignment can be written `value as name`, as in [Django],
    /// e.g. `{% with business.employees.count as total %}`, as well as
    /// `name=value`.
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#with
    pub fn has_as_assignments(self) -> bool {
        matches!(self, Dialect::Django)
    }

    /// How the dialect spells `elif`, which is `elsif` in [Liquid], `elseif` in
    /// [Twig], and `elif` in [Django], [Jinja] and [Nunjucks]. Nunjucks also
    /// spells it `elseif`, see [Dialect::elif_tags].
    ///
    /// [Liquid]: https://shopify.github.io/liquid/tags/control-flow/#elsif--else
    /// [Twig]: https://twig.symfony.com/doc/3.x/tags/if.html
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#if
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#if
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#if
    pub const fn elif_tag(self) -> &'static str {
        self.elif_tags()[0]
    }

    /// Each way that the dialect spells `elif`, see [Dialect::elif_tag], which
    /// is the first. [Nunjucks] spells it `elseif` too.
    ///
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#if
    pub const fn elif_tags(self) -> &'static [&'static str] {
        match self {
            Dialect::Liquid => &["elsif"],
            Dialect::Twig => &["elseif"],
            Dialect::Django | Dialect::Jinja => &["elif"],
            Dialect::Nunjucks => &["elif", "elseif"],
        }
    }

    /// The tag that starts the body of a loop for when there is nothing to
    /// loop over, which is `empty` in [Django], and `else` in [Jinja],
    /// [Liquid], [Nunjucks] and [Twig].
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#for-empty
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#for
    /// [Liquid]: https://shopify.github.io/liquid/tags/iteration/#else
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#for
    /// [Twig]: https://twig.symfony.com/doc/3.x/tags/for.html#the-else-clause
    pub fn empty_loop_tag(self) -> &'static str {
        if self.is_django() { "empty" } else { "else" }
    }

    /// The variable that the body of a `for` loop reads the loop's state from,
    /// e.g. its index, which is `forloop` in [Django] and [Liquid], and `loop`
    /// in [Jinja], [Nunjucks] and [Twig]. The names of its attributes differ
    /// too, see [Dialect::loop_attribute_name].
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#for
    /// [Liquid]: https://shopify.github.io/liquid/tags/iteration/#forloop-object
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#for
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#for
    /// [Twig]: https://twig.symfony.com/doc/3.x/tags/for.html#the-loop-variable
    pub const fn loop_variable(self) -> &'static str {
        match self {
            Dialect::Django | Dialect::Liquid => "forloop",
            Dialect::Jinja | Dialect::Nunjucks | Dialect::Twig => "loop",
        }
    }

    /// How the dialect names `attribute` of its loop variable, if the variable
    /// has it, see [Dialect::loop_variable]. [Django] names the number of the
    /// iteration `counter`, which is `index` in the others, and the number of
    /// iterations to the end `revcounter`, which is `rindex` in [Liquid], and
    /// `revindex` in [Jinja], [Nunjucks] and [Twig]. Django and Liquid have the
    /// loop around this one, `parentloop`, which Twig reads from the variables
    /// around the loop, `parent`, as `parent.loop`. Only Jinja has `cycle`,
    /// `depth`, `previtem`, `nextitem` and `changed`. Django has `length` since
    /// 6.0.
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#for
    /// [Liquid]: https://shopify.github.io/liquid/tags/iteration/#forloop-object
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#for
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#for
    /// [Twig]: https://twig.symfony.com/doc/3.x/tags/for.html#the-loop-variable
    pub const fn loop_attribute_name(self, attribute: LoopAttribute) -> Option<&'static str> {
        use LoopAttribute::*;

        let name = match (attribute, self) {
            (Index, Dialect::Django) => "counter",
            (Index, _) => "index",
            (Index0, Dialect::Django) => "counter0",
            (Index0, _) => "index0",
            (RevIndex, Dialect::Django) => "revcounter",
            (RevIndex, Dialect::Liquid) => "rindex",
            (RevIndex, _) => "revindex",
            (RevIndex0, Dialect::Django) => "revcounter0",
            (RevIndex0, Dialect::Liquid) => "rindex0",
            (RevIndex0, _) => "revindex0",
            (First, _) => "first",
            (Last, _) => "last",
            (Length, _) => "length",
            (ParentLoop, Dialect::Django | Dialect::Liquid) => "parentloop",
            (ParentLoop, Dialect::Twig) => "parent.loop",
            (Parent, Dialect::Twig) => "parent",
            (Cycle, Dialect::Jinja) => "cycle",
            (Depth, Dialect::Jinja) => "depth",
            (Depth0, Dialect::Jinja) => "depth0",
            (PrevItem, Dialect::Jinja) => "previtem",
            (NextItem, Dialect::Jinja) => "nextitem",
            (Changed, Dialect::Jinja) => "changed",
            (ParentLoop | Parent | Cycle | Depth | Depth0 | PrevItem | NextItem | Changed, _) => {
                return None;
            }
        };

        Some(name)
    }

    /// The attribute of the dialect's loop variable that `name` is, if any, see
    /// [Dialect::loop_attribute_name].
    pub fn loop_attribute(self, name: &str) -> Option<LoopAttribute> {
        LoopAttribute::VARIANTS
            .iter()
            .copied()
            .find(|&attribute| self.loop_attribute_name(attribute) == Some(name))
    }

    /// Whether the text after the name of an `{% else %}` or end tag is
    /// ignored, as in Liquid, e.g. the `if b` in `{% else if b %}`, which is
    /// an `else` whatever `b` is. Liquid's [`if`], and so its [`unless`], and
    /// its [`for`] don't read the text after `else`, though a [`case`] takes
    /// none there. A block ends at the tag that is named as its end tag, in
    /// [`Block#parse_body`], and in [`raw`], [`comment`] and [`doc`], which
    /// find it themselves.
    ///
    /// [`if`]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/if.rb#L73-L78
    /// [`unless`]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/unless.rb#L21
    /// [`for`]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/for.rb#L56-L59
    /// [`case`]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/case.rb#L146-L149
    /// [`Block#parse_body`]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/block.rb#L84
    /// [`raw`]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/raw.rb#L27
    /// [`comment`]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/comment.rb#L53-L54
    /// [`doc`]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/doc.rb#L42-L46
    pub fn else_and_end_tags_ignore_markup(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// Whether an `if`, `unless` or `case` block can have more clauses after
    /// its `{% else %}`, as in Liquid. Those of an [`if`] or an `unless` never
    /// render, since the `else` always does before them. A [`case`] renders
    /// each `when` that matches, and each `else` that no match comes before.
    ///
    /// [`if`]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/if.rb#L45-L65
    /// [`case`]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags/case.rb#L54-L85
    pub fn clauses_can_follow_else(self) -> bool {
        matches!(self, Dialect::Liquid)
    }

    /// The keyword that the identifier `name` is in the dialect, if any.
    /// Liquid has keywords of its own, and spells `elif` as `elsif`.
    pub fn keyword(self, name: &str) -> Option<Keyword> {
        // Each dialect's keywords are in a table of its own, built at compile time.
        static DJANGO: KeywordTable = KeywordTable::of(Dialect::Django);
        static JINJA: KeywordTable = KeywordTable::of(Dialect::Jinja);
        static LIQUID: KeywordTable = KeywordTable::of(Dialect::Liquid);
        static NUNJUCKS: KeywordTable = KeywordTable::of(Dialect::Nunjucks);
        static TWIG: KeywordTable = KeywordTable::of(Dialect::Twig);

        let table = match self {
            Dialect::Django => &DJANGO,
            Dialect::Jinja => &JINJA,
            Dialect::Liquid => &LIQUID,
            Dialect::Nunjucks => &NUNJUCKS,
            Dialect::Twig => &TWIG,
        };
        table.get(name)
    }

    /// The dialect's own tags, sorted, with the tags that end their blocks and
    /// start their clauses, e.g. `endif` and `else`: [Django]'s built-in tags,
    /// [Jinja]'s, with the [`print`] that its parser takes, and those of the
    /// [extensions] that ship with it, such as `trans` and `do`, [Liquid]'s
    /// standard tags and its [`liquid`] tag, [Nunjucks]', with the [`switch`]
    /// and [`ifAsync`] that its parser takes, and [Twig]'s. Their docs leave
    /// out `print`, `switch` and `ifAsync`. A project or its engine can add its
    /// own, and a Django template has those of the libraries that it loads, see
    /// [Dialect::libraries].
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#built-in-tag-reference
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#list-of-control-structures
    /// [`print`]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L20-L33
    /// [extensions]: https://jinja.palletsprojects.com/en/stable/templates/#extensions
    /// [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/tags.rb#L26-L47
    /// [`liquid`]: https://shopify.github.io/liquid/tags/template/#liquid
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#tags
    /// [`switch`]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L532-L535
    /// [`ifAsync`]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L608-L639
    /// [Twig]: https://twig.symfony.com/doc/3.x/tags/index.html
    pub const fn tags(self) -> &'static [&'static str] {
        match self {
            Dialect::Django => names![
                autoescape block comment csp_nonce_attr csrf_token cycle debug elif else empty
                endautoescape endblock endcomment endfilter endfor endif endifchanged endpartialdef
                endspaceless endverbatim endwith extends filter firstof for if ifchanged include
                load lorem now partial partialdef querystring regroup resetcycle spaceless
                templatetag url verbatim widthratio with
            ],
            Dialect::Jinja => names![
                autoescape block break call continue debug do elif else endautoescape endblock
                endcall endfilter endfor endif endmacro endraw endset endtrans endwith extends
                filter for from if import include macro pluralize print raw set trans with
            ],
            Dialect::Liquid => names![
                assign break capture case comment continue cycle decrement doc echo else elsif
                endcapture endcase endcomment enddoc endfor endif endifchanged endraw endtablerow
                endunless for if ifchanged include increment liquid raw render tablerow unless when
            ],
            Dialect::Nunjucks => names![
                asyncAll asyncEach block call case default elif else elseif endall endblock endcall
                endeach endfilter endfor endif endmacro endraw endset endswitch endverbatim extends
                filter for from if ifAsync import include macro raw set switch verbatim
            ],
            Dialect::Twig => names![
                apply autoescape block cache deprecated do else elseif embed endapply endautoescape
                endblock endcache endembed endfor endguard endif endmacro endsandbox endset
                endverbatim endwith extends flush for from guard if import include macro sandbox
                set types use verbatim with
            ],
        }
    }

    /// Whether `name` is one of the dialect's own tags, see [Dialect::tags].
    pub fn has_tag(self, name: &str) -> bool {
        // Each dialect's tags are in a set of their own, built at compile time.
        static DJANGO: NameSet = NameSet::new(Dialect::Django.tags());
        static JINJA: NameSet = NameSet::new(Dialect::Jinja.tags());
        static LIQUID: NameSet = NameSet::new(Dialect::Liquid.tags());
        static NUNJUCKS: NameSet = NameSet::new(Dialect::Nunjucks.tags());
        static TWIG: NameSet = NameSet::new(Dialect::Twig.tags());

        let tags = match self {
            Dialect::Django => &DJANGO,
            Dialect::Jinja => &JINJA,
            Dialect::Liquid => &LIQUID,
            Dialect::Nunjucks => &NUNJUCKS,
            Dialect::Twig => &TWIG,
        };
        tags.contains(name)
    }

    /// The dialect's own filters, sorted: [Django]'s built-in filters,
    /// [Jinja]'s, with their aliases `d`, `e` and `count`, [Liquid]'s standard
    /// filters, [Nunjucks]', with `d` and `e`, and [Twig]'s, with [`e`]. A
    /// project or its engine can add its own, and a Django template has those
    /// of the libraries that it loads, see [Dialect::libraries].
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#built-in-filter-reference
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#list-of-builtin-filters
    /// [Liquid]: https://github.com/Shopify/liquid/blob/v5.14.0/lib/liquid/standardfilters.rb#L63-L1000
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#builtin-filters
    /// [Twig]: https://twig.symfony.com/doc/3.x/filters/index.html
    /// [`e`]: https://twig.symfony.com/doc/3.x/filters/escape.html
    pub const fn filters(self) -> &'static [&'static str] {
        match self {
            Dialect::Django => names![
                add addslashes capfirst center cut date default default_if_none dictsort
                dictsortreversed divisibleby escape escapejs escapeseq filesizeformat first
                floatformat force_escape get_digit iriencode join json_script last length linebreaks
                linebreaksbr linenumbers ljust lower make_list phone2numeric pluralize pprint random
                rjust safe safeseq slice slugify stringformat striptags time timesince timeuntil
                title truncatechars truncatechars_html truncatewords truncatewords_html
                unordered_list upper urlencode urlize urlizetrunc wordcount wordwrap yesno
            ],
            Dialect::Jinja => names![
                abs attr batch capitalize center count d default dictsort e escape filesizeformat
                first float forceescape format groupby indent int items join last length list lower
                map max min pprint random reject rejectattr replace reverse round safe select
                selectattr slice sort string striptags sum title tojson trim truncate unique upper
                urlencode urlize wordcount wordwrap xmlattr
            ],
            Dialect::Liquid => names![
                abs append at_least at_most base64_decode base64_encode base64_url_safe_decode
                base64_url_safe_encode capitalize ceil compact concat date default divided_by
                downcase escape escape_once find find_index first floor h has join last lstrip map
                minus modulo newline_to_br plus prepend reject remove remove_first remove_last
                replace replace_first replace_last reverse round rstrip size slice sort sort_natural
                split squish strip strip_html strip_newlines sum times truncate truncatewords uniq
                upcase url_decode url_encode where
            ],
            Dialect::Nunjucks => names![
                abs batch capitalize center d default dictsort dump e escape first float forceescape
                groupby indent int join last length list lower nl2br random reject rejectattr
                replace reverse round safe select selectattr slice sort string striptags sum title
                trim truncate upper urlencode urlize wordcount
            ],
            Dialect::Twig => names![
                abs batch capitalize column convert_encoding country_name currency_name
                currency_symbol data_uri date date_modify default e escape filter find first format
                format_currency format_date format_datetime format_list format_number format_time
                html_attr_merge html_attr_type html_to_markdown inky_to_html inline_css invoke join
                json_encode keys language_name last length locale_name lower map markdown_to_html
                merge nl2br number_format plural raw reduce replace reverse round shuffle singular
                slice slug sort spaceless split striptags timezone_name title trim u upper
                url_encode
            ],
        }
    }

    /// Whether `name` is one of the dialect's own filters, see
    /// [Dialect::filters].
    pub fn has_filter(self, name: &str) -> bool {
        // Each dialect's filters are in a set of their own, built at compile
        // time.
        static DJANGO: NameSet = NameSet::new(Dialect::Django.filters());
        static JINJA: NameSet = NameSet::new(Dialect::Jinja.filters());
        static LIQUID: NameSet = NameSet::new(Dialect::Liquid.filters());
        static NUNJUCKS: NameSet = NameSet::new(Dialect::Nunjucks.filters());
        static TWIG: NameSet = NameSet::new(Dialect::Twig.filters());

        let filters = match self {
            Dialect::Django => &DJANGO,
            Dialect::Jinja => &JINJA,
            Dialect::Liquid => &LIQUID,
            Dialect::Nunjucks => &NUNJUCKS,
            Dialect::Twig => &TWIG,
        };
        filters.contains(name)
    }

    /// What to use instead of the tag `name`, if the dialect still has it but
    /// has deprecated it: [Liquid]'s `include`, and [Twig]'s `sandbox`.
    ///
    /// [Liquid]: https://shopify.github.io/liquid/tags/template/#include
    /// [Twig]: https://twig.symfony.com/doc/3.x/tags/sandbox.html
    pub fn deprecated_tag(self, name: &str) -> Option<&'static str> {
        match (self, name) {
            (Dialect::Liquid, "include") => {
                Some("use `{% render %}`, and pass it the variables that the template reads")
            }
            (Dialect::Twig, "sandbox") => {
                Some("render the template with the `Twig\\Sandbox\\Sandbox` class in PHP instead")
            }
            _ => None,
        }
    }

    /// What to use instead of the filter `name`, if the dialect still has it
    /// but has deprecated it: [Twig]'s `spaceless`.
    ///
    /// [Twig]: https://twig.symfony.com/doc/3.x/filters/spaceless.html
    pub fn deprecated_filter(self, name: &str) -> Option<&'static str> {
        match (self, name) {
            (Dialect::Twig, "spaceless") => Some(
                "use whitespace control instead, e.g. `{{- name -}}`, though it isn't the same",
            ),
            _ => None,
        }
    }

    /// The filters that mark a value as safe, so that it is output without
    /// being escaped: [`safe`] and [`safeseq`] in Django, `safe` in [Jinja] and
    /// [Nunjucks], and `raw` in [Twig]. Liquid doesn't escape what it outputs.
    ///
    /// [`safe`]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#safe
    /// [`safeseq`]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#safeseq
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#jinja-filters.safe
    /// [Nunjucks]: https://mozilla.github.io/nunjucks/templating.html#safe
    /// [Twig]: https://twig.symfony.com/doc/3.x/filters/raw.html
    pub fn unescaping_filters(self) -> &'static [&'static str] {
        match self {
            Dialect::Django => &["safe", "safeseq"],
            Dialect::Jinja | Dialect::Nunjucks => &["safe"],
            Dialect::Twig => &["raw"],
            Dialect::Liquid => &[],
        }
    }

    /// The argument that makes an `{% autoescape %}` block turn escaping off,
    /// if the dialect has them: `off` in [Django], and `false` in [Jinja] and
    /// [Twig].
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#autoescape
    /// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#autoescape-overrides
    /// [Twig]: https://twig.symfony.com/doc/3.x/tags/autoescape.html
    pub fn autoescape_off(self) -> Option<&'static str> {
        match self {
            Dialect::Django => Some("off"),
            Dialect::Jinja | Dialect::Twig => Some("false"),
            Dialect::Liquid | Dialect::Nunjucks => None,
        }
    }

    /// The libraries of tags and filters that ship with the dialect's engine,
    /// if its templates load libraries, as [Django]'s do with `{% load %}`,
    /// e.g. `{% load humanize %}`, or `{% load intcomma from humanize %}` for
    /// some of a library's names. A template only has a library's tags and
    /// filters once it loads it. The other dialects have all of their tags and
    /// filters without loading them.
    ///
    /// Django's are [`cache`], [`i18n`], [`l10n`], [`static`] and [`tz`], and
    /// those of its contrib apps: [`humanize`], [`flatpages`], the admin's
    /// [`admin_filters`], [`admin_list`], [`admin_modify`], [`admin_urls`] and
    /// [`log`], and [`auth`].
    ///
    /// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#load
    /// [`cache`]: https://docs.djangoproject.com/en/stable/topics/cache/#template-fragment-caching
    /// [`i18n`]: https://docs.djangoproject.com/en/stable/topics/i18n/translation/#internationalization-in-template-code
    /// [`l10n`]: https://docs.djangoproject.com/en/stable/topics/i18n/formatting/#controlling-localization-in-templates
    /// [`static`]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#static
    /// [`tz`]: https://docs.djangoproject.com/en/stable/topics/i18n/timezones/#time-zone-aware-output-in-templates
    /// [`humanize`]: https://docs.djangoproject.com/en/stable/ref/contrib/humanize/
    /// [`flatpages`]: https://docs.djangoproject.com/en/stable/ref/contrib/flatpages/#getting-a-list-of-flatpage-objects-in-your-templates
    /// [`admin_filters`]: https://github.com/django/django/blob/6.1.2/django/contrib/admin/templatetags/admin_filters.py#L12-L19
    /// [`admin_list`]: https://github.com/django/django/blob/6.1.2/django/contrib/admin/templatetags/admin_list.py#L37-L552
    /// [`admin_modify`]: https://github.com/django/django/blob/6.1.2/django/contrib/admin/templatetags/admin_modify.py#L51-L156
    /// [`admin_urls`]: https://github.com/django/django/blob/6.1.2/django/contrib/admin/templatetags/admin_urls.py#L11-L22
    /// [`log`]: https://github.com/django/django/blob/6.1.2/django/contrib/admin/templatetags/log.py#L26-L27
    /// [`auth`]: https://github.com/django/django/blob/6.1.2/django/contrib/auth/templatetags/auth.py#L9-L10
    pub fn libraries(self) -> Option<&'static [Library]> {
        match self {
            Dialect::Django => Some(DJANGO_LIBRARIES),
            Dialect::Jinja | Dialect::Liquid | Dialect::Nunjucks | Dialect::Twig => None,
        }
    }

    /// How tightly the binary operator `op` binds, as the binding powers of
    /// its left and right side, or `None` if the dialect has no such operator.
    /// An operator with a higher binding power groups first, so `a or b and c`
    /// is `a or (b and c)`.
    ///
    /// Each dialect follows its own engine, see the comment on each arm. Only
    /// Jinja, Nunjucks and Twig have arithmetic and `~`, and only Liquid has
    /// `contains`.
    pub fn infix_binding_power(self, op: BinOp) -> Option<(u8, u8)> {
        let power = match self {
            // Django's own precedences, from [`smartif.py`]. `in` and `not in`
            // bind looser than the other comparisons, so `a in b == c` is
            // `a in (b == c)`.
            //
            // [`smartif.py`]: https://github.com/django/django/blob/5.2.18/django/template/smartif.py#L97-L111
            Dialect::Django => match op {
                BinOp::Or => left_assoc(6),
                BinOp::And => left_assoc(7),
                BinOp::In | BinOp::NotIn => left_assoc(9),
                BinOp::Eq
                | BinOp::NotEq
                | BinOp::Lt
                | BinOp::LtEq
                | BinOp::Gt
                | BinOp::GtEq
                | BinOp::Is
                | BinOp::IsNot => left_assoc(10),
                BinOp::Contains
                | BinOp::Add
                | BinOp::Sub
                | BinOp::Mul
                | BinOp::Div
                | BinOp::FloorDiv
                | BinOp::Mod
                | BinOp::Pow
                | BinOp::Concat
                | BinOp::Coalesce
                | BinOp::Elvis
                | BinOp::Range
                | BinOp::Matches
                | BinOp::StartsWith
                | BinOp::EndsWith
                | BinOp::StrictEq
                | BinOp::StrictNotEq
                | BinOp::Spaceship
                | BinOp::Xor
                | BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::BitXor
                | BinOp::HasSome
                | BinOp::HasEvery => return None,
            },

            // [Jinja's parser] has a function for each level, from `parse_or`
            // to `parse_pow`, rather than numbers, so these go up in tens.
            // Jinja chains comparisons like Python, so `a == b > c` means
            // `a == b and b > c`, which is `(a == b) > c` here. Unlike in
            // Python, `**` is left-associative, so `a ** b ** c` is
            // `(a ** b) ** c`. A test binds tighter than any operator.
            //
            // [Jinja's parser]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L536-L624
            Dialect::Jinja => match op {
                BinOp::Or => left_assoc(10),
                BinOp::And => left_assoc(20),
                BinOp::Eq
                | BinOp::NotEq
                | BinOp::Lt
                | BinOp::LtEq
                | BinOp::Gt
                | BinOp::GtEq
                | BinOp::In
                | BinOp::NotIn => left_assoc(40),
                BinOp::Add | BinOp::Sub => left_assoc(50),
                BinOp::Concat => left_assoc(60),
                BinOp::Mul | BinOp::Div | BinOp::FloorDiv | BinOp::Mod => left_assoc(70),
                BinOp::Pow => left_assoc(80),
                BinOp::Is | BinOp::IsNot => left_assoc(100),
                BinOp::Contains
                | BinOp::Coalesce
                | BinOp::Elvis
                | BinOp::Range
                | BinOp::Matches
                | BinOp::StartsWith
                | BinOp::EndsWith
                | BinOp::StrictEq
                | BinOp::StrictNotEq
                | BinOp::Spaceship
                | BinOp::Xor
                | BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::BitXor
                | BinOp::HasSome
                | BinOp::HasEvery => return None,
            },

            // Liquid has no precedence between `and` and `or`, and evaluates
            // them from right to left, so `a and b or c` is `a and (b or c)`,
            // see its [order of operations]. Liquid does arithmetic with
            // filters such as `plus` instead.
            //
            // [order of operations]: https://shopify.github.io/liquid/basics/operators/#order-of-operations
            Dialect::Liquid => match op {
                BinOp::And | BinOp::Or => right_assoc(2),
                BinOp::In | BinOp::NotIn => left_assoc(8),
                BinOp::Eq | BinOp::NotEq | BinOp::Is | BinOp::IsNot => right_assoc(8),
                BinOp::Gt | BinOp::GtEq | BinOp::Lt | BinOp::LtEq | BinOp::Contains => {
                    left_assoc(9)
                }
                BinOp::Add
                | BinOp::Sub
                | BinOp::Mul
                | BinOp::Div
                | BinOp::FloorDiv
                | BinOp::Mod
                | BinOp::Pow
                | BinOp::Concat
                | BinOp::Coalesce
                | BinOp::Elvis
                | BinOp::Range
                | BinOp::Matches
                | BinOp::StartsWith
                | BinOp::EndsWith
                | BinOp::StrictEq
                | BinOp::StrictNotEq
                | BinOp::Spaceship
                | BinOp::Xor
                | BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::BitXor
                | BinOp::HasSome
                | BinOp::HasEvery => return None,
            },

            // [Nunjucks' parser] has a function for each level too, from
            // `parseOr` to `parsePow`, but orders them differently: `in` and
            // then `is` bind looser than the comparisons, and each arithmetic
            // operator has a level of its own, so `a - b + c` is
            // `(a - b) + c`, but `a + b - c` is `a + (b - c)`. Every level is
            // left-associative, `**` too.
            //
            // [Nunjucks' parser]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/parser.js#L776-L992
            Dialect::Nunjucks => match op {
                BinOp::Or => left_assoc(10),
                BinOp::And => left_assoc(20),
                BinOp::In | BinOp::NotIn => left_assoc(40),
                BinOp::Is | BinOp::IsNot => left_assoc(50),
                BinOp::Eq
                | BinOp::NotEq
                | BinOp::StrictEq
                | BinOp::StrictNotEq
                | BinOp::Lt
                | BinOp::LtEq
                | BinOp::Gt
                | BinOp::GtEq => left_assoc(60),
                BinOp::Concat => left_assoc(70),
                BinOp::Add => left_assoc(80),
                BinOp::Sub => left_assoc(90),
                BinOp::Mul => left_assoc(100),
                BinOp::Div => left_assoc(110),
                BinOp::FloorDiv => left_assoc(120),
                BinOp::Mod => left_assoc(130),
                BinOp::Pow => left_assoc(140),
                BinOp::Contains
                | BinOp::Coalesce
                | BinOp::Elvis
                | BinOp::Range
                | BinOp::Matches
                | BinOp::StartsWith
                | BinOp::EndsWith
                | BinOp::Spaceship
                | BinOp::Xor
                | BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::BitXor
                | BinOp::HasSome
                | BinOp::HasEvery => return None,
            },

            // Twig's own precedences, from [`CoreExtension`]. A test binds
            // tighter than the comparisons, `not` and the arithmetic below
            // `**`. Twig 3.15 deprecates `~` at 40 in favour of 27, below `+`
            // and `-`, but 40 is what it still parses with. It does the same
            // with `??` at 300, which is more than a `u8` holds, so it is 250
            // here, which still binds tighter than `**` and looser than `-`.
            //
            // [`CoreExtension`]: https://github.com/twigphp/Twig/blob/v3.30.0/src/Extension/CoreExtension.php#L343-L391
            Dialect::Twig => match op {
                BinOp::Elvis => right_assoc(5),
                BinOp::Or => left_assoc(10),
                BinOp::Xor => left_assoc(12),
                BinOp::And => left_assoc(15),
                BinOp::BitOr => left_assoc(16),
                BinOp::BitXor => left_assoc(17),
                BinOp::BitAnd => left_assoc(18),
                BinOp::Eq
                | BinOp::NotEq
                | BinOp::StrictEq
                | BinOp::StrictNotEq
                | BinOp::Spaceship
                | BinOp::HasSome
                | BinOp::HasEvery
                | BinOp::Lt
                | BinOp::LtEq
                | BinOp::Gt
                | BinOp::GtEq
                | BinOp::In
                | BinOp::NotIn
                | BinOp::Matches
                | BinOp::StartsWith
                | BinOp::EndsWith => left_assoc(20),
                BinOp::Range => left_assoc(25),
                BinOp::Add | BinOp::Sub => left_assoc(30),
                BinOp::Concat => left_assoc(40),
                BinOp::Mul | BinOp::Div | BinOp::FloorDiv | BinOp::Mod => left_assoc(60),
                BinOp::Is | BinOp::IsNot => left_assoc(100),
                BinOp::Pow => right_assoc(200),
                BinOp::Coalesce => right_assoc(250),
                BinOp::Contains => return None,
            },
        };

        Some(power)
    }

    /// How tightly a conditional expression binds, e.g. [Jinja]'s
    /// `a if b else c` and [Twig]'s `b ? a : c`: looser than any binary
    /// operator, so `a or b if c` is `(a or b) if c`, see
    /// [Dialect::infix_binding_power].
    ///
    /// [Jinja]: https://github.com/pallets/jinja/blob/3.1.6/src/jinja2/parser.py#L521-L534
    /// [Twig]: https://github.com/twigphp/Twig/blob/v3.30.0/src/ExpressionParser/Infix/ConditionalTernaryExpressionParser.php#L53-L56
    pub const CONDITIONAL_BINDING_POWER: u8 = 0;

    /// How tightly the prefix operator `op` binds: its operand takes every
    /// binary operator whose left binding power is at least this, see
    /// [Dialect::infix_binding_power]. `-` binds tighter than any binary
    /// operator, including `**`, so `-a ** b` is `(-a) ** b`.
    ///
    /// `not` binds tighter than `and` and `or` in every dialect. In Twig it
    /// also binds tighter than the comparisons, `+`, `-` and `~`, so
    /// `not a == b` is `(not a) == b` there and `not (a == b)` in the other
    /// dialects. The powers follow the same sources as
    /// [Dialect::infix_binding_power].
    ///
    /// The operand of [Twig]'s `...` is the rest of the expression, with any
    /// operator, so `...a ?? b` is `...(a ?? b)`.
    ///
    /// [Twig]: https://github.com/twigphp/Twig/blob/v3.30.0/src/Extension/CoreExtension.php#L344
    pub fn prefix_binding_power(self, op: UnaryOp) -> u8 {
        match op {
            UnaryOp::Spread => Dialect::CONDITIONAL_BINDING_POWER,
            UnaryOp::Neg => u8::MAX,
            UnaryOp::Not => match self {
                Dialect::Django => 8,
                Dialect::Jinja | Dialect::Nunjucks => 30,
                Dialect::Liquid => 6,
                Dialect::Twig => 50,
            },
        }
    }

    /// Whether the dialect has `syntax`, by the rule that decides it.
    ///
    /// ##Note: The parser checks some syntax on each token or text, e.g. `{# #}`
    /// comments, so this is inlined, and a check of a known syntax is then a
    /// check of its rule.
    #[inline]
    pub fn has(self, syntax: Syntax) -> bool {
        match syntax {
            Syntax::ArgCommas => self.requires_comma_separated_args(),
            Syntax::ColonArgs => self.named_args_use_colon(),
            Syntax::FilterArgLists => self.filter_supports_arg_list(),
            Syntax::HashComments => self.has_hash_comments(),
            Syntax::TrimMarker(marker) => self.trim_markers().contains(&char::from(marker)),
            Syntax::ElifTag(_) => {
                syntax.tag_name().is_some_and(|tag| self.elif_tags().contains(&tag))
            }
            Syntax::EmptyLoopTag(_) => syntax.spelling(self) == syntax.tag_name(),
            // Nunjucks has both `raw` and `verbatim` blocks.
            Syntax::RawTag(spelling) | Syntax::EndRawTag(spelling) => {
                if spelling.has_raw_blocks() {
                    self.has_raw_blocks()
                } else {
                    self.has_verbatim_blocks()
                }
            }
            Syntax::LoopRead(..) => syntax.loop_read_spelling(self) == syntax.loop_read_name(),
        }
    }

    /// `syntax` in a template of this dialect, if the dialect doesn't have it
    /// and another one does, e.g. Liquid's commas between a tag's arguments in
    /// Jinja. The template is then likely written in one of the dialects that
    /// have it.
    #[inline]
    pub fn foreign(self, syntax: Syntax) -> Option<ForeignSyntax> {
        let foreign = !self.has(syntax) && syntax.dialects().next().is_some();
        foreign.then_some(ForeignSyntax { syntax, dialect: self })
    }

    /// Check if its currently Django dialect.
    #[inline]
    pub fn is_django(self) -> bool {
        self == Dialect::Django
    }

    /// Check if its currently Liquid dialect.
    #[inline]
    pub const fn is_liquid(self) -> bool {
        matches!(self, Dialect::Liquid)
    }
}

/// An attribute of the variable that the body of a `for` loop reads the loop's
/// state from, by what it holds, since the dialects name some of them
/// differently, see [Dialect::loop_attribute_name].
#[derive(Debug, Clone, Copy, PartialEq, Eq, VariantArray)]
pub enum LoopAttribute {
    /// The number of the iteration, counted from 1.
    Index,

    /// The number of the iteration, counted from 0.
    Index0,

    /// The number of iterations to the end of the loop, counted from 1.
    RevIndex,

    /// The number of iterations to the end of the loop, counted from 0.
    RevIndex0,

    /// Whether the iteration is the first.
    First,

    /// Whether the iteration is the last.
    Last,

    /// The number of items that the loop iterates over.
    Length,

    /// The loop variable of the loop around this one.
    ParentLoop,

    /// The variables of the template around the loop.
    Parent,

    /// A function that returns each of its arguments in turn, one for each
    /// iteration.
    Cycle,

    /// How deep a recursive loop is, counted from 1.
    Depth,

    /// How deep a recursive loop is, counted from 0.
    Depth0,

    /// The item of the previous iteration.
    PrevItem,

    /// The item of the next iteration.
    NextItem,

    /// A function that says whether its arguments differ from those of its
    /// last call.
    Changed,
}

/// A read of an attribute of the loop variable, as a dialect names both, see
/// [Syntax::LoopRead].
///
/// ##Note: The read is held in one byte, the dialect's position in its high
/// half and the attribute's in its low half. Were they two fields, a [Syntax]
/// would keep its tag in a niche of the dialect, which each match on a syntax,
/// or on a type that holds one, then decodes: the parser retired up to 4% more
/// instructions, on templates with loops or without.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopRead(u8);

const _: () = assert!(Dialect::ALL.len() <= 16 && LoopAttribute::VARIANTS.len() <= 16);

impl LoopRead {
    /// The read of `attribute` of the loop variable of `dialect`.
    pub const fn new(dialect: Dialect, attribute: LoopAttribute) -> Self {
        Self((dialect as u8) << 4 | attribute as u8)
    }

    /// The dialect whose loop variable is read.
    pub const fn dialect(self) -> Dialect {
        Dialect::ALL[(self.0 >> 4) as usize]
    }

    /// The attribute that is read.
    pub const fn attribute(self) -> LoopAttribute {
        LoopAttribute::VARIANTS[(self.0 & 0xf) as usize]
    }
}

/// Syntax that only some dialects have, which a rule on [Dialect] decides. A
/// template that uses it in a dialect without it is likely written in one of
/// those, so a diagnostic at it names them, see [Dialect::foreign].
///
/// ##Note: A parse error holds the syntax that it is at, so the syntax is kept
/// to a few bytes: a tag is held as the dialect whose spelling it is, rather
/// than as a string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    /// Commas between a tag's arguments, see
    /// [Dialect::requires_comma_separated_args].
    ArgCommas,

    /// Named arguments that are written `name: value`, see
    /// [Dialect::named_args_use_colon].
    ColonArgs,

    /// A filter's list of arguments, which can be positional or keyword, e.g.
    /// `f: a, key: b`, see [Dialect::filter_supports_arg_list].
    FilterArgLists,

    /// `{# #}` comments, see [Dialect::has_hash_comments].
    HashComments,

    /// A whitespace control marker, which is an ASCII character, e.g. the `~`
    /// in `{%~ if x %}`, see [Dialect::trim_markers].
    TrimMarker(u8),

    /// The tag that starts an `elif` clause, as the dialect spells it, e.g.
    /// `elsif` in Liquid, see [Dialect::elif_tag].
    ElifTag(Dialect),

    /// The tag that starts the body of a loop for when there is nothing to
    /// loop over, as the dialect spells it, e.g. `empty` in Django, see
    /// [Dialect::empty_loop_tag].
    EmptyLoopTag(Dialect),

    /// The tag that opens a block whose contents are output as they are
    /// written, as the dialect spells it, e.g. `verbatim` in Django, see
    /// [Dialect::raw_tags].
    RawTag(Dialect),

    /// The tag that closes a block whose contents are output as they are
    /// written, as the dialect spells it, e.g. `endverbatim` in Django.
    EndRawTag(Dialect),

    /// A read of an attribute of the loop variable, as the dialect names both,
    /// e.g. `forloop.counter` in Django, see [Dialect::loop_variable] and
    /// [Dialect::loop_attribute_name].
    LoopRead(LoopRead),
}

impl Syntax {
    /// The tag that `name` is in some dialect, e.g. `elsif`, which starts an
    /// `elif` clause in Liquid.
    ///
    /// ##Note: The parser looks up the name of each tag that isn't a keyword,
    /// so the syntaxes are looped over directly, which costs less than an
    /// iterator that chains them.
    pub fn tag(name: &str) -> Option<Self> {
        for &dialect in Dialect::ALL {
            for syntax in [
                Syntax::ElifTag(dialect),
                Syntax::EmptyLoopTag(dialect),
                Syntax::RawTag(dialect),
                Syntax::EndRawTag(dialect),
            ] {
                if syntax.tag_name() == Some(name) {
                    return Some(syntax);
                }
            }
        }

        None
    }

    /// The read of a loop variable's attribute that `variable.attribute` is in
    /// some dialect, e.g. `forloop.counter`, which is the number of the
    /// iteration in Django.
    pub fn loop_read(variable: &str, attribute: &str) -> Option<Self> {
        for &dialect in Dialect::ALL {
            if dialect.loop_variable() == variable
                && let Some(attribute) = dialect.loop_attribute(attribute)
            {
                return Some(Syntax::LoopRead(LoopRead::new(dialect, attribute)));
            }
        }

        None
    }

    /// Whether a name of `len` bytes could be the loop variable of some
    /// dialect, and whether `name` is one, e.g. `forloop`.
    ///
    /// ##Note: The parser checks each name whose attribute is read in a loop,
    /// and most names aren't a loop variable, so these are inlined, and the
    /// length is checked before the name is read from the source.
    #[inline]
    pub fn is_loop_variable_len(len: usize) -> bool {
        Dialect::ALL.iter().any(|dialect| dialect.loop_variable().len() == len)
    }

    /// See [Syntax::is_loop_variable_len].
    #[inline]
    pub fn is_loop_variable(name: &str) -> bool {
        Dialect::ALL.iter().any(|dialect| dialect.loop_variable() == name)
    }

    /// The name of the tag, as the dialect that it is held with spells it, if
    /// the syntax is a tag.
    pub fn tag_name(self) -> Option<&'static str> {
        match self {
            Syntax::ElifTag(dialect)
            | Syntax::EmptyLoopTag(dialect)
            | Syntax::RawTag(dialect)
            | Syntax::EndRawTag(dialect) => self.spelling(dialect),
            Syntax::ArgCommas
            | Syntax::ColonArgs
            | Syntax::FilterArgLists
            | Syntax::HashComments
            | Syntax::TrimMarker(_)
            | Syntax::LoopRead(..) => None,
        }
    }

    /// The loop variable and its attribute, as the dialect that the syntax is
    /// held with names them, e.g. `("forloop", "counter")`, if the syntax is a
    /// read of one.
    pub fn loop_read_name(self) -> Option<(&'static str, &'static str)> {
        match self {
            Syntax::LoopRead(read) => self.loop_read_spelling(read.dialect()),
            Syntax::ArgCommas
            | Syntax::ColonArgs
            | Syntax::FilterArgLists
            | Syntax::HashComments
            | Syntax::TrimMarker(_)
            | Syntax::ElifTag(_)
            | Syntax::EmptyLoopTag(_)
            | Syntax::RawTag(_)
            | Syntax::EndRawTag(_) => None,
        }
    }

    /// How `dialect` spells the tag, if the syntax is a tag.
    fn spelling(self, dialect: Dialect) -> Option<&'static str> {
        match self {
            Syntax::ElifTag(_) => Some(dialect.elif_tag()),
            Syntax::EmptyLoopTag(_) => Some(dialect.empty_loop_tag()),
            Syntax::RawTag(_) => Some(dialect.raw_tags().0),
            Syntax::EndRawTag(_) => Some(dialect.raw_tags().1),
            Syntax::ArgCommas
            | Syntax::ColonArgs
            | Syntax::FilterArgLists
            | Syntax::HashComments
            | Syntax::TrimMarker(_)
            | Syntax::LoopRead(..) => None,
        }
    }

    /// How `dialect` names the loop variable and the attribute of it that the
    /// syntax reads, if the syntax is a read of one, and the loop variable of
    /// `dialect` has the attribute.
    fn loop_read_spelling(self, dialect: Dialect) -> Option<(&'static str, &'static str)> {
        match self {
            Syntax::LoopRead(read) => {
                Some((dialect.loop_variable(), dialect.loop_attribute_name(read.attribute())?))
            }
            Syntax::ArgCommas
            | Syntax::ColonArgs
            | Syntax::FilterArgLists
            | Syntax::HashComments
            | Syntax::TrimMarker(_)
            | Syntax::ElifTag(_)
            | Syntax::EmptyLoopTag(_)
            | Syntax::RawTag(_)
            | Syntax::EndRawTag(_) => None,
        }
    }

    /// The dialects that have the syntax.
    pub fn dialects(self) -> impl Iterator<Item = Dialect> {
        Dialect::ALL.iter().copied().filter(move |dialect| dialect.has(self))
    }
}

/// [Syntax] in a template of a dialect that doesn't have it, see
/// [Dialect::foreign].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForeignSyntax {
    /// The syntax that the template uses.
    pub syntax: Syntax,

    /// The dialect that the template is parsed in.
    pub dialect: Dialect,
}

impl ForeignSyntax {
    /// A help message that names the dialects that have the syntax, and how to
    /// parse the template in one of them, e.g. "commas between a tag's
    /// arguments are Liquid syntax, pass `--dialect liquid` if this is a Liquid
    /// template".
    pub fn help(self) -> String {
        let dialects: Vec<_> = self.syntax.dialects().collect();
        let names = titles(&dialects);
        let write = if dialects.len() == 1 { "writes" } else { "write" };

        let syntax = match self.syntax {
            Syntax::ArgCommas => format!("commas between a tag's arguments are {names} syntax"),
            Syntax::ColonArgs => format!("`name: value` arguments are {names} syntax"),
            Syntax::FilterArgLists => {
                format!("a filter's list of arguments, e.g. `f: a, key: b`, is {names} syntax")
            }
            Syntax::HashComments => format!("`{{# #}}` comments are {names} syntax"),
            Syntax::TrimMarker(marker) => {
                let marker = char::from(marker);
                format!("the whitespace control marker `{marker}` is {names} syntax")
            }
            Syntax::ElifTag(_)
            | Syntax::EmptyLoopTag(_)
            | Syntax::RawTag(_)
            | Syntax::EndRawTag(_) => {
                let tag = self.syntax.tag_name().unwrap_or_default();
                let ours = self.syntax.spelling(self.dialect).unwrap_or_default();
                let in_loop =
                    if matches!(self.syntax, Syntax::EmptyLoopTag(_)) { " in a loop" } else { "" };
                format!("`{{% {tag} %}}`{in_loop} is how {names} {write} `{{% {ours} %}}`")
            }
            Syntax::LoopRead(..) => {
                let (variable, name) = self.syntax.loop_read_name().unwrap_or_default();
                match self.syntax.loop_read_spelling(self.dialect) {
                    Some((ours, our_name)) => {
                        format!("`{variable}.{name}` is how {names} {write} `{ours}.{our_name}`")
                    }
                    None => format!(
                        "`{variable}.{name}` is {names} syntax, and {}'s `{}` has no `{name}`",
                        self.dialect.title(),
                        self.dialect.loop_variable()
                    ),
                }
            }
        };

        let switch = match dialects.as_slice() {
            [dialect] => format!(
                "pass `--dialect {}` if this is a {} template",
                dialect.name(),
                dialect.title()
            ),
            _ => "pass `--dialect` with the template's dialect if it is one of them".to_string(),
        };

        format!("{syntax}, {switch}")
    }
}

/// A library of tags and filters that a template loads, see
/// [Dialect::libraries].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Library {
    /// The name that a template loads the library by, e.g. `humanize`.
    pub name: &'static str,

    /// The tags of the library, sorted, with the tags that end their blocks.
    pub tags: &'static [&'static str],

    /// The filters of the library, sorted.
    pub filters: &'static [&'static str],
}

/// A set of the libraries that ship with Django, the only dialect that has any,
/// with a bit for each by its position in [Dialect::libraries].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LibrarySet(u16);

const _: () = assert!(DJANGO_LIBRARIES.len() <= u16::BITS as usize);

impl LibrarySet {
    /// Add the library that is loaded by `name`, e.g. `humanize`. Returns
    /// whether Django has such a library.
    pub fn insert(&mut self, name: &str) -> bool {
        let position = DJANGO_LIBRARIES.iter().position(|library| library.name == name);
        self.0 |= position.map_or(0, |position| 1 << position);
        position.is_some()
    }

    /// Iterate over the libraries in the set.
    pub fn iter(self) -> impl Iterator<Item = &'static Library> {
        let mut left = self.0;
        std::iter::from_fn(move || {
            // Take the lowest bit that is left, so that this ends right away
            // for the many templates that load no library.
            let position = (left != 0).then(|| left.trailing_zeros() as usize)?;
            left &= left - 1;
            Some(&DJANGO_LIBRARIES[position])
        })
    }
}

/// The libraries that ship with Django, see [Dialect::libraries].
const DJANGO_LIBRARIES: &[Library] = &[
    Library {
        name: "admin_filters",
        tags: names![],
        filters: names![to_object_display_value truncated_unordered_list],
    },
    Library {
        name: "admin_list",
        tags: names![
            admin_actions admin_list_filter change_list_object_tools date_hierarchy pagination
            paginator_number result_list search_form
        ],
        filters: names![],
    },
    Library {
        name: "admin_modify",
        tags: names![
            change_form_admin_actions change_form_object_tools prepopulated_fields_js submit_row
        ],
        filters: names![cell_count],
    },
    Library {
        name: "admin_urls",
        tags: names![add_preserved_filters],
        filters: names![admin_urlname admin_urlquote],
    },
    Library { name: "auth", tags: names![render_password_as_hash], filters: names![] },
    Library { name: "cache", tags: names![cache endcache], filters: names![] },
    Library { name: "flatpages", tags: names![get_flatpages], filters: names![] },
    Library {
        name: "humanize",
        tags: names![],
        filters: names![apnumber intcomma intword naturalday naturaltime ordinal],
    },
    Library {
        name: "i18n",
        tags: names![
            blocktrans blocktranslate endblocktrans endblocktranslate endlanguage
            get_available_languages get_current_language get_current_language_bidi
            get_language_info get_language_info_list language plural trans translate
        ],
        filters: names![language_bidi language_name language_name_local language_name_translated],
    },
    Library {
        name: "l10n",
        tags: names![endlocalize localize],
        filters: names![localize unlocalize],
    },
    Library { name: "log", tags: names![get_admin_log], filters: names![] },
    Library {
        name: "static",
        tags: names![get_media_prefix get_static_prefix static],
        filters: names![],
    },
    Library {
        name: "tz",
        tags: names![endlocaltime endtimezone get_current_timezone localtime timezone],
        filters: names![localtime timezone utc],
    },
];

/// The names of `dialects` in prose, e.g. `Django, Jinja and Twig`.
fn titles(dialects: &[Dialect]) -> String {
    let titles: Vec<_> = dialects.iter().map(|dialect| dialect.title()).collect();

    match titles.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => titles.concat(),
    }
}

/// The binding powers of a left-associative operator that binds with `power`:
/// its right side only takes operators that bind tighter, so `a == b == c` is
/// `(a == b) == c`.
const fn left_assoc(power: u8) -> (u8, u8) {
    (power, power + 1)
}

/// The binding powers of a right-associative operator that binds with `power`:
/// its right side also takes operators that bind as tightly, so `a or b or c`
/// is `a or (b or c)`.
const fn right_assoc(power: u8) -> (u8, u8) {
    (power, power)
}

#[cfg(test)]
mod test_super {
    use super::*;

    #[test]
    fn test_from_path() {
        assert_eq!(Dialect::from_path(Path::new("product.liquid")), Some(Dialect::Liquid));
        assert_eq!(Dialect::from_path(Path::new("base.twig")), Some(Dialect::Twig));
        assert_eq!(Dialect::from_path(Path::new("templates/page.jinja")), Some(Dialect::Jinja));
        assert_eq!(Dialect::from_path(Path::new("template.njk")), Some(Dialect::Nunjucks));
        assert_eq!(Dialect::from_path(Path::new("index.html")), None);
        assert_eq!(Dialect::from_path(Path::new("Makefile")), None);
    }

    #[test]
    fn test_name_round_trip() {
        for &dialect in Dialect::ALL {
            assert_eq!(dialect.name().parse::<Dialect>(), Ok(dialect));
            assert_eq!(dialect.to_string(), dialect.name());
        }

        assert_eq!(Dialect::Liquid.name(), "liquid");
        assert_eq!("nunjucks".parse::<Dialect>(), Ok(Dialect::Nunjucks));
        assert!("mustache".parse::<Dialect>().is_err());
    }

    #[test]
    fn test_keyword() {
        assert_eq!(Dialect::Django.keyword("for"), Some(Keyword::For));
        assert_eq!(Dialect::Liquid.keyword("for"), Some(Keyword::For));
        assert_eq!(Dialect::Twig.keyword("user"), None);

        assert_eq!(Dialect::Jinja.keyword("elif"), Some(Keyword::Elif));
        assert_eq!(Dialect::Jinja.keyword("elsif"), None);
        assert_eq!(Dialect::Liquid.keyword("elsif"), Some(Keyword::Elif));
        assert_eq!(Dialect::Liquid.keyword("elif"), None);
        assert_eq!(Dialect::Twig.keyword("elseif"), Some(Keyword::Elif));
        assert_eq!(Dialect::Twig.keyword("elif"), None);

        assert_eq!(Dialect::Liquid.keyword("unless"), Some(Keyword::Unless));
        assert_eq!(Dialect::Django.keyword("unless"), None);
    }

    #[test]
    fn test_names_are_sorted() {
        let sorted = |names: &[&str]| names.is_sorted_by(|a, b| a < b);

        for &dialect in Dialect::ALL {
            assert!(sorted(dialect.tags()), "the tags of {dialect}");
            assert!(sorted(dialect.filters()), "the filters of {dialect}");
        }

        for library in Dialect::Django.libraries().unwrap() {
            assert!(sorted(library.tags), "the tags of `{}`", library.name);
            assert!(sorted(library.filters), "the filters of `{}`", library.name);
        }
        assert_eq!(Dialect::Liquid.libraries(), None);

        let mut loaded = LibrarySet::default();
        assert!(loaded.insert("tz") && loaded.insert("humanize") && loaded.insert("tz"));
        assert!(!loaded.insert("wagtailcore_tags"));
        assert!(loaded.iter().map(|library| library.name).eq(["humanize", "tz"]));
    }

    #[test]
    fn test_tags() {
        for &dialect in Dialect::ALL {
            for tag in dialect.tags() {
                assert!(dialect.has_tag(tag), "`{tag}` in {dialect}");
            }
        }

        let has = Dialect::has_tag;

        assert!(has(Dialect::Django, "csrf_token"));
        assert!(has(Dialect::Jinja, "trans"));
        assert!(has(Dialect::Liquid, "endtablerow"));
        assert!(has(Dialect::Jinja, "print"));
        assert!(has(Dialect::Nunjucks, "asyncEach"));
        assert!(has(Dialect::Nunjucks, "endswitch"));
        assert!(has(Dialect::Nunjucks, "ifAsync"));
        assert!(has(Dialect::Twig, "endguard"));

        assert!(!has(Dialect::Django, "trans"), "Django's `trans` is in `i18n`");
        assert!(!has(Dialect::Liquid, "schema"), "`schema` is Shopify's");
        assert!(!has(Dialect::Twig, "endinclude"));
    }

    #[test]
    fn test_filters() {
        for &dialect in Dialect::ALL {
            for filter in dialect.filters() {
                assert!(dialect.has_filter(filter), "`{filter}` in {dialect}");
            }
        }

        let has = Dialect::has_filter;

        assert!(has(Dialect::Django, "default_if_none"));
        assert!(has(Dialect::Jinja, "d"));
        assert!(has(Dialect::Liquid, "upcase"));
        assert!(has(Dialect::Nunjucks, "dump"));
        assert!(has(Dialect::Twig, "e"));

        assert!(!has(Dialect::Django, "intcomma"), "`intcomma` is in `humanize`");
        assert!(!has(Dialect::Liquid, "json"), "`json` is Shopify's");
        assert!(!has(Dialect::Twig, "trans"), "`trans` is Symfony's");
    }

    #[test]
    fn test_operators_of_each_dialect() {
        let arithmetic = [
            BinOp::Add,
            BinOp::Sub,
            BinOp::Mul,
            BinOp::Div,
            BinOp::FloorDiv,
            BinOp::Mod,
            BinOp::Pow,
            BinOp::Concat,
        ];

        for &dialect in Dialect::ALL {
            let has_arithmetic =
                matches!(dialect, Dialect::Jinja | Dialect::Nunjucks | Dialect::Twig);
            for op in arithmetic {
                let power = dialect.infix_binding_power(op);
                assert_eq!(power.is_some(), has_arithmetic, "`{op}` in {dialect}");
            }

            let power = dialect.infix_binding_power(BinOp::Contains);
            assert_eq!(power.is_some(), dialect.is_liquid(), "`contains` in {dialect}");

            let twig = [
                BinOp::Spaceship,
                BinOp::Xor,
                BinOp::BitAnd,
                BinOp::BitOr,
                BinOp::BitXor,
                BinOp::HasSome,
                BinOp::HasEvery,
                BinOp::Coalesce,
                BinOp::Elvis,
                BinOp::Range,
                BinOp::Matches,
                BinOp::StartsWith,
                BinOp::EndsWith,
            ];
            for op in twig {
                let power = dialect.infix_binding_power(op);
                assert_eq!(power.is_some(), dialect == Dialect::Twig, "`{op}` in {dialect}");
            }

            for op in [BinOp::StrictEq, BinOp::StrictNotEq] {
                let power = dialect.infix_binding_power(op);
                let strict = matches!(dialect, Dialect::Nunjucks | Dialect::Twig);
                assert_eq!(power.is_some(), strict, "`{op}` in {dialect}");
            }
        }
    }

    #[test]
    fn test_syntax_tag() {
        assert_eq!(Syntax::tag("elsif"), Some(Syntax::ElifTag(Dialect::Liquid)));
        assert_eq!(Syntax::tag("elseif"), Some(Syntax::ElifTag(Dialect::Twig)));
        assert_eq!(Syntax::tag("empty"), Some(Syntax::EmptyLoopTag(Dialect::Django)));
        assert_eq!(Syntax::tag("verbatim"), Some(Syntax::RawTag(Dialect::Django)));
        assert_eq!(Syntax::tag("endraw"), Some(Syntax::EndRawTag(Dialect::Jinja)));
        assert_eq!(Syntax::tag("cycle"), None);

        assert_eq!(Syntax::tag("elif").and_then(Syntax::tag_name), Some("elif"));
        assert_eq!(Syntax::ArgCommas.tag_name(), None);
    }

    #[test]
    fn test_foreign() {
        // Each dialect has its own spelling, and not the others'.
        assert!(Dialect::Jinja.foreign(Syntax::ElifTag(Dialect::Liquid)).is_some());
        assert!(Dialect::Liquid.foreign(Syntax::ElifTag(Dialect::Liquid)).is_none());
        assert!(Dialect::Liquid.foreign(Syntax::ElifTag(Dialect::Jinja)).is_some());
        assert!(Dialect::Django.foreign(Syntax::ElifTag(Dialect::Jinja)).is_none());
        assert!(Dialect::Django.foreign(Syntax::EndRawTag(Dialect::Twig)).is_none());
        assert!(Dialect::Twig.foreign(Syntax::RawTag(Dialect::Jinja)).is_some());

        // Nunjucks has both `raw` and `verbatim` blocks.
        assert!(Dialect::Nunjucks.foreign(Syntax::RawTag(Dialect::Jinja)).is_none());
        assert!(Dialect::Nunjucks.foreign(Syntax::EndRawTag(Dialect::Django)).is_none());
        assert!(Dialect::Jinja.foreign(Syntax::RawTag(Dialect::Django)).is_some());

        // Nunjucks spells `elif` as Twig does too.
        assert!(Dialect::Nunjucks.foreign(Syntax::ElifTag(Dialect::Twig)).is_none());
        assert!(Dialect::Nunjucks.foreign(Syntax::ElifTag(Dialect::Jinja)).is_none());
        assert!(Dialect::Nunjucks.foreign(Syntax::ElifTag(Dialect::Liquid)).is_some());

        assert!(Dialect::Django.foreign(Syntax::ArgCommas).is_some());
        assert!(Dialect::Liquid.foreign(Syntax::ArgCommas).is_none());
        assert!(Dialect::Liquid.foreign(Syntax::HashComments).is_some());
        assert!(Dialect::Jinja.foreign(Syntax::TrimMarker(b'~')).is_some());
        assert!(Dialect::Twig.foreign(Syntax::TrimMarker(b'~')).is_none());

        // Syntax that no dialect has isn't another dialect's.
        assert!(Dialect::Jinja.foreign(Syntax::TrimMarker(b'*')).is_none());
    }

    #[test]
    fn test_foreign_help() {
        let help = |dialect: Dialect, syntax| dialect.foreign(syntax).unwrap().help();

        assert_eq!(
            help(Dialect::Jinja, Syntax::ArgCommas),
            "commas between a tag's arguments are Liquid syntax, pass `--dialect liquid` if this \
             is a Liquid template"
        );
        assert_eq!(
            help(Dialect::Jinja, Syntax::ElifTag(Dialect::Liquid)),
            "`{% elsif %}` is how Liquid writes `{% elif %}`, pass `--dialect liquid` if this is \
             a Liquid template"
        );
        assert_eq!(
            help(Dialect::Liquid, Syntax::ElifTag(Dialect::Jinja)),
            "`{% elif %}` is how Django, Jinja and Nunjucks write `{% elsif %}`, pass \
             `--dialect` with the template's dialect if it is one of them"
        );
        assert_eq!(
            help(Dialect::Jinja, Syntax::ElifTag(Dialect::Twig)),
            "`{% elseif %}` is how Nunjucks and Twig write `{% elif %}`, pass `--dialect` \
             with the template's dialect if it is one of them"
        );
        assert_eq!(
            help(Dialect::Jinja, Syntax::EndRawTag(Dialect::Django)),
            "`{% endverbatim %}` is how Django, Nunjucks and Twig write `{% endraw %}`, pass \
             `--dialect` with the template's dialect if it is one of them"
        );
    }

    #[test]
    fn test_loop_read() {
        let read = |dialect, attribute| Syntax::LoopRead(LoopRead::new(dialect, attribute));

        // Each read is held with the first dialect that names it so.
        assert_eq!(
            Syntax::loop_read("loop", "index"),
            Some(read(Dialect::Jinja, LoopAttribute::Index))
        );
        assert_eq!(
            Syntax::loop_read("forloop", "counter"),
            Some(read(Dialect::Django, LoopAttribute::Index))
        );
        assert_eq!(
            Syntax::loop_read("forloop", "index"),
            Some(read(Dialect::Liquid, LoopAttribute::Index))
        );
        assert_eq!(
            Syntax::loop_read("forloop", "rindex0"),
            Some(read(Dialect::Liquid, LoopAttribute::RevIndex0))
        );
        assert_eq!(
            Syntax::loop_read("loop", "parent"),
            Some(read(Dialect::Twig, LoopAttribute::Parent))
        );
        assert_eq!(Syntax::loop_read("loop", "counter"), None);
        assert_eq!(Syntax::loop_read("item", "index"), None);

        assert!(Syntax::is_loop_variable("forloop"));
        assert!(!Syntax::is_loop_variable("item"));
        assert!(Syntax::is_loop_variable_len("loop".len()));
        assert!(!Syntax::is_loop_variable_len("items".len()));

        assert_eq!(Dialect::Django.loop_attribute("counter"), Some(LoopAttribute::Index));
        assert_eq!(Dialect::Liquid.loop_attribute("counter"), None);
        assert_eq!(
            Dialect::Twig.loop_attribute_name(LoopAttribute::ParentLoop),
            Some("parent.loop")
        );

        assert_eq!(
            read(Dialect::Django, LoopAttribute::Index).loop_read_name(),
            Some(("forloop", "counter"))
        );
        assert_eq!(Syntax::ArgCommas.loop_read_name(), None);

        // A read is held in a byte, which gives back what it was made from.
        for &dialect in Dialect::ALL {
            for &attribute in LoopAttribute::VARIANTS {
                let read = LoopRead::new(dialect, attribute);
                assert_eq!((read.dialect(), read.attribute()), (dialect, attribute));
            }
        }
    }

    #[test]
    fn test_foreign_loop_read() {
        let foreign = |dialect: Dialect, variable, attribute| {
            dialect.foreign(Syntax::loop_read(variable, attribute).unwrap())
        };

        // A dialect has the reads that it names as another does.
        assert!(foreign(Dialect::Twig, "loop", "index").is_none());
        assert!(foreign(Dialect::Twig, "loop", "parent").is_none());
        assert!(foreign(Dialect::Django, "forloop", "first").is_none());
        assert!(foreign(Dialect::Liquid, "forloop", "parentloop").is_none());

        assert!(foreign(Dialect::Liquid, "loop", "index").is_some());
        assert!(foreign(Dialect::Jinja, "forloop", "index").is_some());
        assert!(foreign(Dialect::Liquid, "forloop", "counter").is_some());
        assert!(foreign(Dialect::Django, "forloop", "index").is_some());
        assert!(foreign(Dialect::Twig, "loop", "depth").is_some());
        assert!(foreign(Dialect::Twig, "forloop", "parentloop").is_some());

        let help =
            |dialect, variable, attribute| foreign(dialect, variable, attribute).unwrap().help();

        assert_eq!(
            help(Dialect::Liquid, "loop", "last"),
            "`loop.last` is how Jinja, Nunjucks and Twig write `forloop.last`, pass `--dialect` \
             with the template's dialect if it is one of them"
        );
        assert_eq!(
            help(Dialect::Liquid, "forloop", "counter"),
            "`forloop.counter` is how Django writes `forloop.index`, pass `--dialect django` if \
             this is a Django template"
        );
        assert_eq!(
            help(Dialect::Twig, "forloop", "parentloop"),
            "`forloop.parentloop` is how Django and Liquid write `loop.parent.loop`, pass \
             `--dialect` with the template's dialect if it is one of them"
        );
        assert_eq!(
            help(Dialect::Liquid, "loop", "depth"),
            "`loop.depth` is Jinja syntax, and Liquid's `forloop` has no `depth`, pass \
             `--dialect jinja` if this is a Jinja template"
        );
        assert_eq!(
            help(Dialect::Jinja, "forloop", "parentloop"),
            "`forloop.parentloop` is Django and Liquid syntax, and Jinja's `loop` has no \
             `parentloop`, pass `--dialect` with the template's dialect if it is one of them"
        );
    }
}
