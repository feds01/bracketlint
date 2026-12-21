<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# unused-macro

A macro that only its own template can call, and doesn't.

Category: suspicious. Default level: `warn`.

## What it does
Checks for a macro that only its own template can call, and doesn't.

## Why is this bad?
A macro that nothing calls is likely left over, or its name is misspelt
where it is called.

Other templates can import a macro, so this rule only checks those that
Jinja and Nunjucks don't export: one in a block, and one whose name
starts with `_` in a template without blocks. It doesn't check a macro
where an `{% include %}` may call it.

## Example
```jinja
{% block content %}
{% macro field(name) %}<input name="{{ name }}">{% endmacro %}
<input name="email">
{% endblock %}
```

Use instead:
```jinja
{% block content %}
{% macro field(name) %}<input name="{{ name }}">{% endmacro %}
{{ field("email") }}
{% endblock %}
```

## References
- [Jinja: macros](https://jinja.palletsprojects.com/en/stable/templates/#macros)
- [Nunjucks: `macro`](https://mozilla.github.io/nunjucks/templating.html#macro)
