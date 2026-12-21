# Command line

```sh
bracketlint check templates/        # report problems in the templates
bracketlint rule unknown-filter     # print the docs of a rule
bracketlint fmt templates/          # format the templates in place
bracketlint fmt --check templates/  # list the templates that formatting would change
bracketlint fmt --diff templates/   # print a diff of how formatting would change them
```

`bracketlint help <command>` prints the options of a command.

## `bracketlint check`

```text
bracketlint check [OPTIONS] [FILES]...
```

Reports the problems in the templates in the given files or directories, or in
the current directory if none is given; see [Checking](checking.md).
`--dump-ast` also prints the syntax tree that each file is parsed into.

## `bracketlint fmt`

```text
bracketlint fmt [OPTIONS] [FILES]...
```

Formats the templates in the given files or directories, or in the current
directory if none is given, in place; see [Formatting](formatting.md).

`--check` and `--diff` don't write any file, and exit with 1 if formatting
would change a template, so CI can require formatted templates. `--check`
names each template that formatting would change, and `--diff` prints a diff
of how it would change them. The list and the diff go to stdout, and everything
else to stderr, so `bracketlint fmt --diff templates/ > changes.diff` writes a
plain diff that `patch -p0` applies.

## `bracketlint rule`

```text
bracketlint rule [RULE]
```

Prints the docs of a [rule](rules.md), such as `bracketlint rule
unknown-filter`, or without one, lists the rules, with their categories and
default levels.

## `bracketlint version`

Prints the version of bracketlint.

## Options

`check` and `fmt` take these options:

- `--dialect <DIALECT>` reads every file in the given dialect: `django`,
  `jinja`, `liquid`, `nunjucks` or `twig`. Without it, each file is read in the
  dialect that its extension names: `.jinja` is Jinja, `.liquid` is Liquid,
  `.njk` is Nunjucks and `.twig` is Twig. Any other file, such as `.html`, is
  read as Django, unless the project's
  [`bracketlint.toml`](configuration.md#dialect) sets another dialect.
- `--deny-warnings` fails the run when there are warnings, as when there are
  errors. Only errors fail a run otherwise. A warning, such as another
  dialect's spelling of a tag, is reported but doesn't fail it.
- `--no-respect-gitignore` also reads the files that `.gitignore` and other
  ignore files exclude, which are skipped otherwise.

Every command takes `-v` (`--verbose`), which also prints debug logs, such as
how long each step of a run takes.

## Exit codes

`bracketlint` exits with:

- 0 when a run passes;
- 1 when it fails;
- 2 when it couldn't run, for example when an argument is wrong, or it crashed.
