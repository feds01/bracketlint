# Configuration

A project's settings go in a `bracketlint.toml`, which bracketlint reads from
the current directory, or else the closest of its parents that has one. Each
setting is optional, and a setting or a value that bracketlint doesn't know is
an error.

```toml
dialect = "jinja"
markup = "text"
layout = "blocks"

[liquid]
tags = ["schema", "section"]
filters = ["json", "slugify"]

[rules]
unknown-filter = "error"
```

## `dialect`

The dialect of the templates whose extension doesn't name one, such as
`.html`: `django`, `jinja`, `liquid`, `nunjucks` or `twig`. Without it, they are
read as Django. A file whose extension names a dialect is read in that one:
`.jinja` is Jinja, `.liquid` is Liquid, `.njk` is Nunjucks and `.twig` is Twig.
[`--dialect`](command-line.md#options) reads every file in the dialect that it
names instead.

## `markup`

What the templates output: `html`, the default, or `text`, such as Markdown,
plain-text emails or prompts for a language model. It decides what
`bracketlint fmt` can change between their tags; see
[Formatting](formatting.md).

## `layout`

Where the tags of blocks, such as `if` and `endfor`, go in templates that
output `text`: as in the `source`, the default, or `blocks`, which puts each on
a line of its own; see [Text](formatting.md#text). It has no effect on `html`
templates, whose blocks `bracketlint fmt` lays out itself.

## `[django]`, `[jinja]`, `[liquid]`, `[nunjucks]` and `[twig]`

The tags and filters that the templates of a dialect have besides the
dialect's own, which the project or its engine registers:

- `tags`, such as Shopify's `schema`. A tag's end tag, such as `endschema`, is
  known too.
- `filters`, such as Jekyll's `slugify`.

A tag or a filter that the template's dialect doesn't have, such as a
misspelled one, is reported with [`unknown-tag`](rules.md#unknown-tag) or
[`unknown-filter`](rules.md#unknown-filter), which for a filter names the one
that was likely meant, such as `upcase` for `upcse`. One listed in `tags` or
`filters` is known. A Django template also has the tags and filters of the
libraries that it loads from Django, such as `{% load i18n %}`. Its tags and
filters aren't checked after it loads any other library, whose names
bracketlint doesn't know.

## `[rules]`

The level of each [rule](rules.md) that the project reports at another level
than its default: `error`, `warn`, or `off`, which doesn't report it at all. An
error fails `bracketlint check`, and a warning fails it only with
[`--deny-warnings`](command-line.md#options).

```toml
[rules]
unknown-filter = "error"
foreign-comment = "off"
```

A comment in a template can turn a rule off where it is; see
[Suppression comments](checking.md#suppression-comments).
