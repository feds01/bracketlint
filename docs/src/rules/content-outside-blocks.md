<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# content-outside-blocks

Output outside blocks in a template that extends another.

Category: correctness. Default level: `error`.

## What it does
Checks for output outside blocks in a template that extends another,
such as text, or a `{{ }}`, between its blocks.

## Why is this bad?
A template that extends another renders the other, with its own blocks
in place of the other's blocks of the same names, so it only renders
what is in its blocks. Django, Jinja and Nunjucks don't render its
output outside them, and Twig rejects the template. Django and Jinja
render the output before its `{% extends %}`, before the template that
it extends, so this rule leaves it to them.

## Example
```jinja
{% extends "base.html" %}
<h1>{{ title }}</h1>
{% block content %}{{ body }}{% endblock %}
```

Use instead:
```jinja
{% extends "base.html" %}
{% block content %}<h1>{{ title }}</h1>{{ body }}{% endblock %}
```

## References
- [Jinja: child template](https://jinja.palletsprojects.com/en/stable/templates/#child-template)
- [Twig: `extends`](https://twig.symfony.com/doc/3.x/tags/extends.html#child-template)
