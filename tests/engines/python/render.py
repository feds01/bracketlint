"""Renders the templates in the JSON on stdin, as tests/engines/mod.rs sends
them, in Django and in Jinja."""

import json
import sys
from typing import Any, Literal, TypedDict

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

type Dialect = Literal["django", "jinja"]


class Request(TypedDict):
    """A template to render with `data`, as `Request` in mod.rs sends it."""

    dialect: Dialect
    template: str
    data: dict[str, Any]


class Outputs(TypedDict):
    """What the template outputs, with each set of options that the engine is
    run with."""

    outputs: list[str]


class Error(TypedDict):
    """Why the template didn't render."""

    error: str


def render(dialect: Dialect, template: str, data: dict[str, Any]) -> list[str]:
    if dialect == "django":
        context = django.template.Context(data, autoescape=False)
        return [django_engine.from_string(template).render(context)]

    return [environment.from_string(template).render(data) for environment in jinja_environments]


def rendered(request: Request) -> Outputs | Error:
    # Any error is what the template does, whether the engine raises it or the
    # Python that the template calls, so the test compares it like an output.
    try:
        return {"outputs": render(**request)}
    except Exception as error:  # noqa: BLE001
        return {"error": str(error)}


requests: list[Request] = json.load(sys.stdin)
json.dump([rendered(request) for request in requests], sys.stdout)
