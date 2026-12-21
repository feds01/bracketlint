# Checking

`bracketlint check` reads the templates in the given files or directories, and
reports what is wrong with them: the syntax errors that their engine would
reject, and what its [rules](rules.md) find, such as a filter that the
template's dialect doesn't have, or a block defined twice. See the
[command line](command-line.md#bracketlint-check).

```text
error[duplicate-block]: the block `content` is defined twice
 --> templates/page.html:2:10
  |
2 | {% block content %}{% endblock %}
  |          ------- defined again here
  |
 ::: templates/page.html:1:10
  |
1 | {% block content %}{% endblock %}
  |          ------- first defined here
  |
  = help: a template can define a block only once, so rename or remove one
```

Each report of a rule names the rule, here `duplicate-block`, and
`bracketlint rule <name>` prints what it finds, and why. An error fails the
run, and a warning fails it only with
[`--deny-warnings`](command-line.md#options). A syntax error has no rule, and
can't be turned off: what follows it can't be read, and the rules don't check a
template that has one.

## Levels

Each rule reports at its default level: `error`, `warn`, or `off`, which
doesn't report it at all. The [`[rules]`](configuration.md#rules) of the
project's `bracketlint.toml` set the level of a rule for all of its templates:

```toml
[rules]
unknown-filter = "error"
foreign-comment = "off"
```

`bracketlint fmt` reports what the rules find as it reads a template too, but
only as warnings, so that it fails only on what it can't format.

## Suppression comments

A comment in a template turns rules off where it is. `ignore[...]` turns off
the rules that it names on the line after the comment:

```jinja
{# bracketlint: ignore[unknown-filter] the engine registers `markdown` #}
{{ post.body|markdown }}
```

and `ignore-file[...]` in the whole template:

```jinja
{# bracketlint: ignore-file[content-outside-blocks] #}
```

The names are separated by commas, as in
`ignore[unknown-tag, unknown-filter]`. Anything after the `]` is a note on why,
which bracketlint doesn't read. A comment that starts with `bracketlint:` and
can't be read, such as one that names a rule that doesn't exist, is reported
with [`invalid-suppression`](rules.md#invalid-suppression).

Liquid has no `{# #}` comments, so a Liquid template writes them as
`{% # bracketlint: ignore[...] %}`, or in a `{% comment %}` block.
