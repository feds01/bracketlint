<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# unused-import

A name that is imported and never used.

Category: suspicious. Default level: `warn`.

## What it does
Checks for a name that an `{% import %}` or a `{% from %}` imports, and
that the template never uses.

## Why is this bad?
The engine loads and runs the template that it imports for nothing, and
a reader looks for where it is used.

An `{% include %}` can use the names that are imported around it, so
this rule doesn't check them.

## Example
```jinja
{% from "forms.html" import field, label %}
{{ field("email") }}
```

Use instead:
```jinja
{% from "forms.html" import field %}
{{ field("email") }}
```

## References
- [Jinja: import](https://jinja.palletsprojects.com/en/stable/templates/#import)
- [Nunjucks: `import`](https://mozilla.github.io/nunjucks/templating.html#import)
- [Twig: `import`](https://twig.symfony.com/doc/3.x/tags/import.html)
