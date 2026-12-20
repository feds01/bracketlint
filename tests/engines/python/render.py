"""Renders the templates in the JSON on stdin, as tests/engines/mod.rs sends
them, in Django and in Jinja."""

import json
import sys

import django
import django.conf
import django.template
import jinja2

django.conf.settings.configure()
django.setup()
django_engine = django.template.Engine()

# Projects often set the options that trim the lines of tags, so a template is
# rendered without them and with them.
jinja_environments = [
    jinja2.Environment(),
    jinja2.Environment(trim_blocks=True, lstrip_blocks=True),
]


def render(dialect, template, data):
    if dialect == "django":
        context = django.template.Context(data, autoescape=False)
        return [django_engine.from_string(template).render(context)]

    return [environment.from_string(template).render(data) for environment in jinja_environments]


def rendered(request):
    try:
        return {"outputs": render(**request)}
    except Exception as error:
        return {"error": str(error)}


json.dump([rendered(request) for request in json.load(sys.stdin)], sys.stdout)
