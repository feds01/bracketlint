<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# foreign-tag

A tag that is spelled as another dialect spells it.

Category: suspicious. Default level: `warn`.

## What it does
Checks for tags that are spelled as another dialect spells one of its
tags, such as Liquid's `elsif` in Jinja, which spells it `elif`, or
Django's `{% empty %}` in Jinja, whose loops take an `{% else %}`
instead.

## Why is this bad?
The template is likely written for the other dialect, and its engine
rejects the tag, or reads it as a tag of its own.

## Example
```jinja
{% if user %}Hello{% elsif guest %}Welcome{% endif %}
```

Use instead:
```jinja
{% if user %}Hello{% elif guest %}Welcome{% endif %}
```
