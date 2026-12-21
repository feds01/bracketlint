# Bracketlint

[![CodSpeed](https://img.shields.io/endpoint?url=https://codspeed.io/badge.json)](https://app.codspeed.io/feds01/bracketlint?utm_source=badge)

> A linter and formatter for Django, Jinja, Liquid, Nunjucks and Twig templates.

`bracketlint check` reports the problems in a project's templates, such as a
tag that is never closed, or another dialect's spelling of a tag.
`bracketlint fmt` formats them: it lays out their HTML and their tags, and
evens out the spacing inside each tag. It reads [Django](https://docs.djangoproject.com/en/stable/ref/templates/),
[Jinja](https://jinja.palletsprojects.com/en/stable/templates/),
[Liquid](https://shopify.github.io/liquid/),
[Nunjucks](https://mozilla.github.io/nunjucks/templating.html) and
[Twig](https://twig.symfony.com/doc/3.x/) templates.

## Installation

See [INSTALL.md](INSTALL.md). With npm, for example:

```sh
npm install --save-dev @feds01/bracketlint
```

## Usage

```sh
bracketlint check templates/  # report problems in the templates
bracketlint fmt templates/    # format the templates in place
```

## Documentation

The [user guide](https://feds01.github.io/bracketlint/) covers formatting, the
settings of a project's `bracketlint.toml`, and the commands and their options.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT
