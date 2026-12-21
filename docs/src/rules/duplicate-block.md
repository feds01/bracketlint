<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# duplicate-block

Two blocks with the same name in one template.

Category: correctness. Default level: `error`.

## What it does
Checks for blocks with the same name in one template.

## Why is this bad?
Django, Jinja, Nunjucks and Twig reject a template that defines a block
twice, since a template that extends it couldn't tell which one it
overrides. The blocks in a Twig `{% embed %}` override those of the
template that it embeds, so they only clash with each other.

## Example
```jinja
{% block content %}{% endblock %}
{% block content %}{% endblock %}
```

Use instead:
```jinja
{% block content %}{% endblock %}
{% block sidebar %}{% endblock %}
```

## References
- [Django: template inheritance](https://docs.djangoproject.com/en/stable/ref/templates/language/#template-inheritance)
- [Jinja: child template](https://jinja.palletsprojects.com/en/stable/templates/#child-template)
- [Twig: `extends`](https://twig.symfony.com/doc/3.x/tags/extends.html#child-template)
