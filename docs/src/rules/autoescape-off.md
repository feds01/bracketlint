<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# autoescape-off

An `{% autoescape %}` block that turns escaping off.

Category: restriction. Default level: `off`.

## What it does
Checks for an `{% autoescape %}` block that turns escaping off.

## Why restrict this?
Nothing in the block is escaped, including what is added to it later, so
if any of it comes from a user, they can put a script in the page.

A template that isn't HTML, such as a plain-text email, needs escaping
off, so this rule is off by default. Turn it on to have each block
looked at, and suppress it where escaping has to be off.

## Example
```django
{% autoescape off %}{{ comment.body }}{% endautoescape %}
```

Use instead:
```django
{{ comment.body }}
```

## References
- [Django: `autoescape`](https://docs.djangoproject.com/en/stable/ref/templates/builtins/#autoescape)
- [Jinja: autoescape overrides](https://jinja.palletsprojects.com/en/stable/templates/#autoescape-overrides)
- [Twig: `autoescape`](https://twig.symfony.com/doc/3.x/tags/autoescape.html)
