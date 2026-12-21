# Rules

<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

`bracketlint check` checks templates with these rules. Each report names the
rule that it is of, e.g. `warning[unknown-filter]`. A rule reports at its
default level, unless the project sets another in the
[`[rules]`](configuration.md#rules) of its `bracketlint.toml`, or a
[suppression comment](checking.md#suppression-comments) in the template turns
it off where it is. `bracketlint rule <name>` prints the docs of a rule.

The rules are in categories, by how sure they are that what they find is
wrong.

| Rule | Category | Default level | What it finds |
| --- | --- | --- | --- |
| [`duplicate-block`](#duplicate-block) | correctness | error | two blocks with the same name in one template |
| [`extends-not-first`](#extends-not-first) | correctness | error | an `{% extends %}` after another tag in a Django template |
| [`content-outside-blocks`](#content-outside-blocks) | correctness | error | output outside blocks in a template that extends another |
| [`unknown-tag`](#unknown-tag) | suspicious | warn | a tag that the template's dialect doesn't have |
| [`unknown-filter`](#unknown-filter) | suspicious | warn | a filter that the template's dialect doesn't have |
| [`foreign-tag`](#foreign-tag) | suspicious | warn | a tag that is spelled as another dialect spells it |
| [`foreign-comment`](#foreign-comment) | suspicious | warn | a `{# #}` in a dialect without such comments |
| [`foreign-loop-variable`](#foreign-loop-variable) | suspicious | warn | a read of another dialect's loop variable in a `for` loop |
| [`lax-markup`](#lax-markup) | suspicious | warn | the markup of a Liquid tag or `{{ }}` that only Liquid's lax parser reads |
| [`ignored-markup`](#ignored-markup) | suspicious | warn | text after the name of an `{% else %}` or end tag, which the dialect ignores |
| [`clause-after-else`](#clause-after-else) | suspicious | warn | a clause after the `{% else %}` of an `if`, `unless` or `case` block |
| [`string-block-label`](#string-block-label) | suspicious | warn | a block whose name is a string |
| [`unused-variable`](#unused-variable) | suspicious | warn | a variable that is set and never read |
| [`unused-macro`](#unused-macro) | suspicious | warn | a macro that only its own template can call, and doesn't |
| [`unused-import`](#unused-import) | suspicious | warn | a name that is imported and never used |
| [`unused-load`](#unused-load) | suspicious | warn | a `{% load %}` of tags and filters that a Django template never uses |
| [`invalid-suppression`](#invalid-suppression) | suspicious | warn | a suppression comment that can't be read |

## Correctness

The rules that find what is wrong for certain: what the engine rejects, or doesn't render as it is written. They report errors, unless the project sets another level.

### `duplicate-block`

Two blocks with the same name in one template.

Category: correctness. Default level: `error`.

#### What it does
Checks for blocks with the same name in one template.

#### Why is this bad?
Django, Jinja, Nunjucks and Twig reject a template that defines a block
twice, since a template that extends it couldn't tell which one it
overrides. The blocks in a Twig `{% embed %}` override those of the
template that it embeds, so they only clash with each other.

#### Example
```jinja
{% block content %}{% endblock %}
{% block content %}{% endblock %}
```

Use instead:
```jinja
{% block content %}{% endblock %}
{% block sidebar %}{% endblock %}
```

#### References
- [Django: template inheritance](https://docs.djangoproject.com/en/stable/ref/templates/language/#template-inheritance)
- [Jinja: child template](https://jinja.palletsprojects.com/en/stable/templates/#child-template)
- [Twig: `extends`](https://twig.symfony.com/doc/3.x/tags/extends.html#child-template)

### `extends-not-first`

An `{% extends %}` after another tag in a Django template.

Category: correctness. Default level: `error`.

#### What it does
Checks for an `{% extends %}` after another tag in a Django template.

#### Why is this bad?
Django rejects a template whose `{% extends %}` comes after a tag, a
`{{ }}` or a `{% comment %}` block, though it takes text and `{# #}`
comments before it. A `{% load %}` can come after it.

#### Example
```django
{% load static %}
{% extends "base.html" %}
```

Use instead:
```django
{% extends "base.html" %}
{% load static %}
```

#### References
- [Django: template inheritance](https://docs.djangoproject.com/en/stable/ref/templates/language/#template-inheritance)

### `content-outside-blocks`

Output outside blocks in a template that extends another.

Category: correctness. Default level: `error`.

#### What it does
Checks for output outside blocks in a template that extends another,
such as text, or a `{{ }}`, between its blocks.

#### Why is this bad?
A template that extends another renders the other, with its own blocks
in place of the other's blocks of the same names, so it only renders
what is in its blocks. Django, Jinja and Nunjucks don't render its
output outside them, and Twig rejects the template. Django and Jinja
render the output before its `{% extends %}`, before the template that
it extends, so this rule leaves it to them.

#### Example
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

#### References
- [Jinja: child template](https://jinja.palletsprojects.com/en/stable/templates/#child-template)
- [Twig: `extends`](https://twig.symfony.com/doc/3.x/tags/extends.html#child-template)

## Suspicious

The rules that find what is likely wrong, though the template can be right, e.g. a filter that the engine registers. They report warnings, unless the project sets another level.

### `unknown-tag`

A tag that the template's dialect doesn't have.

Category: suspicious. Default level: `warn`.

#### What it does
Checks for tags that the template's dialect doesn't have, such as a
misspelled one.

#### Why is this bad?
An engine rejects a tag that it doesn't have, so the template doesn't
render. A tag that the project or its engine registers is fine: list it
under `tags` in the dialect's table of `bracketlint.toml`, and neither
it nor its end tag is reported. A Django template also has the tags of
the libraries that it loads from Django, such as `{% load i18n %}`, and
its tags aren't checked once it loads any other library, whose tags
bracketlint doesn't know.

#### Example
```liquid
{% section 'header' %}
```

Use instead, when the engine registers the tag, as Shopify's does:
```toml
[liquid]
tags = ["section"]
```

#### References
- [Configuration: the tags and filters of a dialect](https://feds01.github.io/bracketlint/configuration.html#django-jinja-liquid-nunjucks-and-twig)

### `unknown-filter`

A filter that the template's dialect doesn't have.

Category: suspicious. Default level: `warn`.

#### What it does
Checks for filters that the template's dialect doesn't have, such as a
misspelled one, and names the filter that was likely meant.

#### Why is this bad?
An engine rejects a filter that it doesn't have, so the template doesn't
render. A filter that the project or its engine registers is fine: list
it under `filters` in the dialect's table of `bracketlint.toml`, and it
isn't reported. A Django template also has the filters of the libraries
that it loads from Django, such as `{% load humanize %}`, and its
filters aren't checked once it loads any other library, whose filters
bracketlint doesn't know.

#### Example
```django
{{ value|lenght }}
```

Use instead:
```django
{{ value|length }}
```

#### References
- [Configuration: the tags and filters of a dialect](https://feds01.github.io/bracketlint/configuration.html#django-jinja-liquid-nunjucks-and-twig)

### `foreign-tag`

A tag that is spelled as another dialect spells it.

Category: suspicious. Default level: `warn`.

#### What it does
Checks for tags that are spelled as another dialect spells one of its
tags, such as Liquid's `elsif` in Jinja, which spells it `elif`, or
Django's `{% empty %}` in Jinja, whose loops take an `{% else %}`
instead.

#### Why is this bad?
The template is likely written for the other dialect, and its engine
rejects the tag, or reads it as a tag of its own.

#### Example
```jinja
{% if user %}Hello{% elsif guest %}Welcome{% endif %}
```

Use instead:
```jinja
{% if user %}Hello{% elif guest %}Welcome{% endif %}
```

### `foreign-comment`

A `{# #}` in a dialect without such comments.

Category: suspicious. Default level: `warn`.

#### What it does
Checks for `{# #}` in Liquid templates, which have no such comments.

#### Why is this bad?
Liquid outputs a `{# #}` as it is written, so the comment shows on the
page. Liquid writes a comment as an inline `{% # %}` tag, or a
`{% comment %}` block.

#### Example
```liquid
{# the product's title #}
{{ product.title }}
```

Use instead:
```liquid
{% # the product's title %}
{{ product.title }}
```

#### References
- [Liquid: inline comments](https://shopify.github.io/liquid/tags/template/#inline-comments)

### `foreign-loop-variable`

A read of another dialect's loop variable in a `for` loop.

Category: suspicious. Default level: `warn`.

#### What it does
Checks for reads, in a `for` loop, of another dialect's loop variable,
such as Jinja's `loop.index` in Liquid, or of an attribute that only
another dialect's has, such as Django's `forloop.counter` in Liquid.

#### Why is this bad?
Each dialect names the variable that tells a loop's iteration, and its
attributes, its own way: `forloop` in Django and Liquid, and `loop` in
Jinja, Nunjucks and Twig. Another dialect's is likely undefined, so it
renders as nothing.

#### Example
```liquid
{% for item in items %}{{ loop.index }}. {{ item }}{% endfor %}
```

Use instead:
```liquid
{% for item in items %}{{ forloop.index }}. {{ item }}{% endfor %}
```

#### References
- [Liquid: `forloop`](https://shopify.github.io/liquid/tags/iteration/#forloop-object)

### `lax-markup`

The markup of a Liquid tag or `{{ }}` that only Liquid's lax parser reads.

Category: suspicious. Default level: `warn`.

#### What it does
Checks for the markup of Liquid tags and `{{ }}` that only Liquid's lax
parser reads, such as parentheses in a condition.

#### Why is this bad?
Liquid's strict parser, which Shopify uses, rejects it. Jekyll reads
templates with the lax parser, which skips what it can't read, so the
template may not do what it says.

#### Example
```liquid
{% if (user == empty) %}Sign in{% endif %}
```

Use instead:
```liquid
{% if user == empty %}Sign in{% endif %}
```

### `ignored-markup`

Text after the name of an `{% else %}` or end tag, which the dialect ignores.

Category: suspicious. Default level: `warn`.

#### What it does
Checks for text after the name of an `{% else %}` or an end tag in
Liquid, which ignores it.

#### Why is this bad?
The text looks like it does something, but Liquid ignores it: the
`if b` of `{% else if b %}` is never checked, so the `else` renders
whenever the `if` before it doesn't.

#### Example
```liquid
{% if user %}Hello{% else if guest %}Welcome{% endif %}
```

Use instead:
```liquid
{% if user %}Hello{% elsif guest %}Welcome{% endif %}
```

#### References
- [Liquid: `if`](https://shopify.github.io/liquid/tags/control-flow/#if)

### `clause-after-else`

A clause after the `{% else %}` of an `if`, `unless` or `case` block.

Category: suspicious. Default level: `warn`.

#### What it does
Checks for clauses after the `{% else %}` of an `if`, `unless` or
`case` block in Liquid, which takes them.

#### Why is this bad?
The clauses after the `else` of an `if` or `unless` never render, since
the `else` renders before them whenever the conditions before it are
false. A `case` renders each `when` that matches, and each `else` that
no match comes before, so a `when` after an `else` renders along with
it.

#### Example
```liquid
{% if user %}Hello{% else %}Sign in{% elsif guest %}Welcome{% endif %}
```

Use instead:
```liquid
{% if user %}Hello{% elsif guest %}Welcome{% else %}Sign in{% endif %}
```

### `string-block-label`

A block whose name is a string.

Category: suspicious. Default level: `warn`.

#### What it does
Checks for blocks whose name is written as a string, in quotes.

#### Why is this bad?
Jinja, Nunjucks and Twig reject it. Django takes the quotes as part of
the name, so the block doesn't override the block of the template that
it extends whose name has no quotes.

#### Example
```django
{% block "content" %}{% endblock %}
```

Use instead:
```django
{% block content %}{% endblock %}
```

### `unused-variable`

A variable that is set and never read.

Category: suspicious. Default level: `warn`.

#### What it does
Checks for a variable that a template sets and never reads.

#### Why is this bad?
A variable that nothing reads is likely left over, or its name is
misspelt where it is set or read.

Other templates can read a variable that is set at the top of a Jinja,
Nunjucks or Twig template, such as the one that it extends, so this rule
only checks those set in a block, a loop or a macro. It doesn't check a
variable where an `{% include %}`, or a block inside, may read it, nor
one whose name starts with `_`, which says that it isn't read.

A Liquid snippet can set a variable for the template that renders it
with `{% include %}`. Suppress the rule there.

#### Example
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

#### References
- [Jinja: assignments](https://jinja.palletsprojects.com/en/stable/templates/#assignments)
- [Liquid: `assign`](https://shopify.github.io/liquid/tags/variable/#assign)

### `unused-macro`

A macro that only its own template can call, and doesn't.

Category: suspicious. Default level: `warn`.

#### What it does
Checks for a macro that only its own template can call, and doesn't.

#### Why is this bad?
A macro that nothing calls is likely left over, or its name is misspelt
where it is called.

Other templates can import a macro, so this rule only checks those that
Jinja and Nunjucks don't export: one in a block, and one whose name
starts with `_` in a template without blocks. It doesn't check a macro
where an `{% include %}` may call it.

#### Example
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

#### References
- [Jinja: macros](https://jinja.palletsprojects.com/en/stable/templates/#macros)
- [Nunjucks: `macro`](https://mozilla.github.io/nunjucks/templating.html#macro)

### `unused-import`

A name that is imported and never used.

Category: suspicious. Default level: `warn`.

#### What it does
Checks for a name that an `{% import %}` or a `{% from %}` imports, and
that the template never uses.

#### Why is this bad?
The engine loads and runs the template that it imports for nothing, and
a reader looks for where it is used.

An `{% include %}` can use the names that are imported around it, so
this rule doesn't check them.

#### Example
```jinja
{% from "forms.html" import field, label %}
{{ field("email") }}
```

Use instead:
```jinja
{% from "forms.html" import field %}
{{ field("email") }}
```

#### References
- [Jinja: import](https://jinja.palletsprojects.com/en/stable/templates/#import)
- [Nunjucks: `import`](https://mozilla.github.io/nunjucks/templating.html#import)
- [Twig: `import`](https://twig.symfony.com/doc/3.x/tags/import.html)

### `unused-load`

A `{% load %}` of tags and filters that a Django template never uses.

Category: suspicious. Default level: `warn`.

#### What it does
Checks for a `{% load %}` of a library that ships with Django, or of a
tag or filter from any library, that the template never uses.

#### Why is this bad?
A `{% load %}` only gives its own template the library's tags and
filters, not those that it extends or includes, so one that the template
doesn't use does nothing.

bracketlint doesn't know the tags and filters of a project's own
libraries, so this rule doesn't check a `{% load %}` of one.

#### Example
```django
{% load i18n static %}
<img src="{% static 'logo.png' %}">
```

Use instead:
```django
{% load static %}
<img src="{% static 'logo.png' %}">
```

#### References
- [Django: `load`](https://docs.djangoproject.com/en/stable/ref/templates/builtins/#load)
- [Django: custom libraries and template inheritance](https://docs.djangoproject.com/en/stable/ref/templates/language/#custom-libraries-and-template-inheritance)

### `invalid-suppression`

A suppression comment that can't be read.

Category: suspicious. Default level: `warn`.

#### What it does
Checks for comments that start with `bracketlint:`, as a suppression
comment does, but can't be read as one, such as one that names a rule
that doesn't exist.

#### Why is this bad?
The comment suppresses nothing, so what it was meant to suppress is
still reported, and the comment looks like it does something.

#### Example
```jinja
{# bracketlint: ignore[unknown-filters] the engine registers it #}
{{ post.body|markdown }}
```

Use instead:
```jinja
{# bracketlint: ignore[unknown-filter] the engine registers it #}
{{ post.body|markdown }}
```

#### References
- [Checking: suppression comments](https://feds01.github.io/bracketlint/checking.html#suppression-comments)
