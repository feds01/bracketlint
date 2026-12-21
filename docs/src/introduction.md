# Bracketlint

Bracketlint is a linter and formatter for [Django], [Jinja], [Liquid],
[Nunjucks] and [Twig] templates. It is a single binary, for macOS, Linux and
Windows.

`bracketlint check` reports the problems in a project's templates, such as a
tag that is never closed, a misspelled filter, or a variable that nothing reads:

```text
error: `{% if %}` is never closed
 --> templates/greeting.html:1:1
  |
1 | {% if user %}
  | ------------- opened here
  |
  = help: add `{% endif %}`
```

`bracketlint fmt` formats them: it lays out their HTML and their tags, and
evens out the spacing inside each tag:

```diff
 <ul>
-{% for item in items %}<li>{{item.name|upper}}</li>{% endfor %}
+    {% for item in items %}
+        <li>{{ item.name|upper }}</li>
+    {% endfor %}
 </ul>
```

The guide shows how to [install](installation.md) bracketlint, and how it
[checks](checking.md) and [formats](formatting.md) templates. The reference
lists the [rules](rules.md) that it checks templates with, the settings of a
project's [`bracketlint.toml`](configuration.md), and the commands and options
of the [command line](command-line.md).

[Django]: https://docs.djangoproject.com/en/stable/ref/templates/
[Jinja]: https://jinja.palletsprojects.com/en/stable/templates/
[Liquid]: https://shopify.github.io/liquid/
[Nunjucks]: https://mozilla.github.io/nunjucks/templating.html
[Twig]: https://twig.symfony.com/doc/3.x/
