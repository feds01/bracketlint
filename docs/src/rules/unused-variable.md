<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# unused-variable

A variable that is set and never read.

Category: suspicious. Default level: `warn`.

## What it does
Checks for a variable that a template sets and never reads.

## Why is this bad?
A variable that nothing reads is likely left over, or its name is
misspelt where it is set or read.

Other templates can read a variable that is set at the top of a Jinja,
Nunjucks or Twig template, such as the one that it extends, so this rule
only checks those set in a block, a loop or a macro. It doesn't check a
variable where an `{% include %}`, or a block inside, may read it, nor
one whose name starts with `_`, which says that it isn't read.

A Liquid snippet can set a variable for the template that renders it
with `{% include %}`. Suppress the rule there.

## Example
```jinja
{% block content %}
{% set heading = page.title %}
<h1>{{ page.title }}</h1>
{% endblock %}
```

Use instead:
```jinja
{% block content %}
{% set heading = page.title %}
<h1>{{ heading }}</h1>
{% endblock %}
```

## References
- [Jinja: assignments](https://jinja.palletsprojects.com/en/stable/templates/#assignments)
- [Liquid: `assign`](https://shopify.github.io/liquid/tags/variable/#assign)
