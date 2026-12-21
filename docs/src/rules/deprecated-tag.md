<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# deprecated-tag

A tag that the template's dialect has deprecated.

Category: suspicious. Default level: `warn`.

## What it does
Checks for a tag that the template's dialect has deprecated: Liquid's
`{% include %}`, and Twig's `{% sandbox %}`.

## Why is this bad?
A later version of the engine can remove the tag. Liquid deprecated
`{% include %}` because the template that it renders can read and
change all the variables of its parent, which makes both hard to follow.

Jekyll has its own `{% include %}`, which isn't deprecated, and names a
file without quotes, so this rule only checks one whose file is in
quotes.

## Example
```liquid
{% include "card" %}
```

Use instead:
```liquid
{% render "card", product: product %}
```

## References
- [Liquid: `include`](https://shopify.github.io/liquid/tags/template/#include)
- [Twig: `sandbox`](https://twig.symfony.com/doc/3.x/tags/sandbox.html)
