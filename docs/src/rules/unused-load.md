<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# unused-load

A `{% load %}` of tags and filters that a Django template never uses.

Category: suspicious. Default level: `warn`.

## What it does
Checks for a `{% load %}` of a library that ships with Django, or of a
tag or filter from any library, that the template never uses.

## Why is this bad?
A `{% load %}` only gives its own template the library's tags and
filters, not those that it extends or includes, so one that the template
doesn't use does nothing.

bracketlint doesn't know the tags and filters of a project's own
libraries, so this rule doesn't check a `{% load %}` of one.

## Example
```django
{% load i18n static %}
<img src="{% static 'logo.png' %}">
```

Use instead:
```django
{% load static %}
<img src="{% static 'logo.png' %}">
```

## References
- [Django: `load`](https://docs.djangoproject.com/en/stable/ref/templates/builtins/#load)
- [Django: custom libraries and template inheritance](https://docs.djangoproject.com/en/stable/ref/templates/language/#custom-libraries-and-template-inheritance)
