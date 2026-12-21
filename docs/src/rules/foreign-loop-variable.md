<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# foreign-loop-variable

A read of another dialect's loop variable in a `for` loop.

Category: suspicious. Default level: `warn`.

## What it does
Checks for reads, in a `for` loop, of another dialect's loop variable,
such as Jinja's `loop.index` in Liquid, or of an attribute that only
another dialect's has, such as Django's `forloop.counter` in Liquid.

## Why is this bad?
Each dialect names the variable that tells a loop's iteration, and its
attributes, its own way: `forloop` in Django and Liquid, and `loop` in
Jinja, Nunjucks and Twig. Another dialect's is likely undefined, so it
renders as nothing.

## Example
```liquid
{% for item in items %}{{ loop.index }}. {{ item }}{% endfor %}
```

Use instead:
```liquid
{% for item in items %}{{ forloop.index }}. {{ item }}{% endfor %}
```

## References
- [Liquid: `forloop`](https://shopify.github.io/liquid/tags/iteration/#forloop-object)
