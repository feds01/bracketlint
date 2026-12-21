<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# clause-after-else

A clause after the `{% else %}` of an `if`, `unless` or `case` block.

Category: suspicious. Default level: `warn`.

## What it does
Checks for clauses after the `{% else %}` of an `if`, `unless` or
`case` block in Liquid, which takes them.

## Why is this bad?
The clauses after the `else` of an `if` or `unless` never render, since
the `else` renders before them whenever the conditions before it are
false. A `case` renders each `when` that matches, and each `else` that
no match comes before, so a `when` after an `else` renders along with
it.

## Example
```liquid
{% if user %}Hello{% else %}Sign in{% elsif guest %}Welcome{% endif %}
```

Use instead:
```liquid
{% if user %}Hello{% elsif guest %}Welcome{% else %}Sign in{% endif %}
```
