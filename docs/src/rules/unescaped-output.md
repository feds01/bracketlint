<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# unescaped-output

A filter that outputs a value without escaping it.

Category: restriction. Default level: `off`.

## What it does
Checks for a filter that outputs a value without escaping it: `safe`,
Django's `safeseq`, or Twig's `raw`.

## Why restrict this?
If any of the value comes from a user, they can put a script in the
page. A value that is HTML is safer marked as such in the code that
makes it, e.g. with Django's `format_html`, or `Markup` in Jinja, where
it can be checked.

Many templates output trusted HTML this way, so this rule is off by
default. Turn it on to have each use of the filters looked at, and
suppress it where the value is trusted. It doesn't check a filter on a
literal, e.g. `"<br>"|safe`.

## Example
```django
{{ comment.body|safe }}
```

Use instead:
```django
{{ comment.body }}
```

## References
- [Django: automatic HTML escaping](https://docs.djangoproject.com/en/stable/ref/templates/language/#automatic-html-escaping)
- [Jinja: HTML escaping](https://jinja.palletsprojects.com/en/stable/templates/#html-escaping)
- [Twig: `raw`](https://twig.symfony.com/doc/3.x/filters/raw.html)
