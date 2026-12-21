<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# extends-not-first

An `{% extends %}` after another tag in a Django template.

Category: correctness. Default level: `error`.

## What it does
Checks for an `{% extends %}` after another tag in a Django template.

## Why is this bad?
Django rejects a template whose `{% extends %}` comes after a tag, a
`{{ }}` or a `{% comment %}` block, though it takes text and `{# #}`
comments before it. A `{% load %}` can come after it.

## Example
```django
{% load static %}
{% extends "base.html" %}
```

Use instead:
```django
{% extends "base.html" %}
{% load static %}
```

## References
- [Django: template inheritance](https://docs.djangoproject.com/en/stable/ref/templates/language/#template-inheritance)
