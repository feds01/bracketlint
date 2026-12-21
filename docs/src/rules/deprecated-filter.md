<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# deprecated-filter

A filter that the template's dialect has deprecated.

Category: suspicious. Default level: `warn`.

## What it does
Checks for a filter that the template's dialect has deprecated: Twig's
`spaceless`.

## Why is this bad?
A later version of the engine can remove the filter. Twig 4.0 removes
`spaceless`.

## Example
```twig
{% apply spaceless %}
    <b>{{ name }}</b>
{% endapply %}
```

Use instead:
```twig
<b>
    {{- name -}}
</b>
```

## References
- [Twig: `spaceless`](https://twig.symfony.com/doc/3.x/filters/spaceless.html)
- [Twig: whitespace control](https://twig.symfony.com/doc/3.x/templates.html#whitespace-control)
