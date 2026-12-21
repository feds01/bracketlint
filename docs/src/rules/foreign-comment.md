<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# foreign-comment

A `{# #}` in a dialect without such comments.

Category: suspicious. Default level: `warn`.

## What it does
Checks for `{# #}` in Liquid templates, which have no such comments.

## Why is this bad?
Liquid outputs a `{# #}` as it is written, so the comment shows on the
page. Liquid writes a comment as an inline `{% # %}` tag, or a
`{% comment %}` block.

## Example
```liquid
{# the product's title #}
{{ product.title }}
```

Use instead:
```liquid
{% # the product's title %}
{{ product.title }}
```

## References
- [Liquid: inline comments](https://shopify.github.io/liquid/tags/template/#inline-comments)
