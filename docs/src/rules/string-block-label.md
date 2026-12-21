<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# string-block-label

A block whose name is a string.

Category: suspicious. Default level: `warn`.

## What it does
Checks for blocks whose name is written as a string, in quotes.

## Why is this bad?
Jinja, Nunjucks and Twig reject it. Django takes the quotes as part of
the name, so the block doesn't override the block of the template that
it extends whose name has no quotes.

## Example
```django
{% block "content" %}{% endblock %}
```

Use instead:
```django
{% block content %}{% endblock %}
```
