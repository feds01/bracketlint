<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# lax-markup

The markup of a Liquid tag or `{{ }}` that only Liquid's lax parser reads.

Category: suspicious. Default level: `warn`.

## What it does
Checks for the markup of Liquid tags and `{{ }}` that only Liquid's lax
parser reads, such as parentheses in a condition.

## Why is this bad?
Liquid's strict parser, which Shopify uses, rejects it. Jekyll reads
templates with the lax parser, which skips what it can't read, so the
template may not do what it says.

## Example
```liquid
{% if (user == empty) %}Sign in{% endif %}
```

Use instead:
```liquid
{% if user == empty %}Sign in{% endif %}
```
