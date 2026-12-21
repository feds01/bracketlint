<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# ignored-markup

Text after the name of an `{% else %}` or end tag, which the dialect ignores.

Category: suspicious. Default level: `warn`.

## What it does
Checks for text after the name of an `{% else %}` or an end tag in
Liquid, which ignores it.

## Why is this bad?
The text looks like it does something, but Liquid ignores it: the
`if b` of `{% else if b %}` is never checked, so the `else` renders
whenever the `if` before it doesn't.

## Example
```liquid
{% if user %}Hello{% else if guest %}Welcome{% endif %}
```

Use instead:
```liquid
{% if user %}Hello{% elsif guest %}Welcome{% endif %}
```

## References
- [Liquid: `if`](https://shopify.github.io/liquid/tags/control-flow/#if)
