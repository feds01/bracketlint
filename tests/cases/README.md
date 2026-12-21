# UI test cases

Each `.html`, `.jinja`, `.liquid` and `.twig` file here is a test case, and
the `.stdout`/`.stderr` files next to it are snapshots of its output,
re-generated with `just update-snapshots`. A case is parsed in the dialect that
its extension names, as `bracketlint` does, unless its configuration sets
another, e.g. `dialect=liquid`. A case is HTML, unless its configuration says
that it outputs text, `markup=text`, as a project's `bracketlint.toml` can, and
where the tags of its blocks go, e.g. `layout=blocks`. Its configuration can
also declare tags and filters that it has besides its dialect's own, e.g.
`tags=schema` and `filters=json slugify`, and the levels of rules, e.g.
`rules=unknown-filter:error foreign-comment:off`, as `bracketlint.toml` can.
The first line of a case configures the run, e.g. `// run=fail, stage=check`
(the keys are parsed in `tests/testing-internal/src/metadata.rs`). It isn't
part of the template: the case runs without it and the blank line after it,
so line numbers in the snapshots count from the first line of the template.

A `stage=fmt` case that passes is also formatted a second time, which has to
give the same output, as the corpus in `tests/corpus` checks of real-world
templates.

## Data to render a case with

Formatting a `markup=text` template doesn't change what it outputs. To check
that of a `stage=fmt` case, put a `.json` file next to it with a list of the
variables to render it with, e.g. `[{ "media": true }, { "media": false }]`. The
tests in `tests/engines` then render the case with each item of the list, before
and after it is formatted, in the engine of its dialect: LiquidJS, Nunjucks,
Jinja, Django or Twig. Give a case enough items to render each branch of its
blocks.

## `unsupported/` directories

An `unsupported/` directory holds **valid** templates that bracketlint doesn't
handle correctly yet. Their snapshots record today's wrong output: a parse
error (`run=fail`), the wrong tree, or formatted output that changes, drops or
misplaces part of the template. Any change in behaviour then shows up as a
failing test. Each case covers a single feature, so that it can move as soon
as that feature works.

Cases outside `unsupported/` have the right output, apart from formatter
layout quirks that every dialect shares, such as the indentation after nested
blocks, which the other `fmt/` cases already record.

When you add support for a feature, move its case out of `unsupported/`
together with its `.stdout`/`.stderr` files, set `run=pass` if it was
`run=fail`, re-generate the snapshots, and check that the new output is
correct.
