<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

# invalid-suppression

A suppression comment that can't be read.

Category: suspicious. Default level: `warn`.

## What it does
Checks for comments that start with `bracketlint:`, as a suppression
comment does, but can't be read as one, such as one that names a rule
that doesn't exist.

## Why is this bad?
The comment suppresses nothing, so what it was meant to suppress is
still reported, and the comment looks like it does something.

## Example
```jinja
{# bracketlint: ignore[unknown-filters] the engine registers it #}
{{ post.body|markdown }}
```

Use instead:
```jinja
{# bracketlint: ignore[unknown-filter] the engine registers it #}
{{ post.body|markdown }}
```

## References
- [Checking: suppression comments](https://feds01.github.io/bracketlint/checking.html#suppression-comments)
