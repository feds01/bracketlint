# Rules

<!-- This page is generated from the rules' declarations, in `crates/bl_lints/src/rules`. Re-generate it with `just update-snapshots`. -->

`bracketlint check` checks templates with these rules. Each report names the
rule that it is of, e.g. `warning[unknown-filter]`. A rule reports at its
default level, unless the project sets another in the
[`[rules]`](configuration.md#rules) of its `bracketlint.toml`, or a
[suppression comment](checking.md#suppression-comments) in the template turns
it off where it is. `bracketlint rule <name>` prints the docs of a rule.

The rules are in categories, by how sure they are that what they find is
wrong. Those that restrict what a template can do are off by default.

## Correctness

The rules that find what is wrong for certain: what the engine rejects, or doesn't render as it is written. They report errors, unless the project sets another level.

| Rule | Default level | What it finds |
| --- | --- | --- |
| [`duplicate-block`](rules/duplicate-block.md) | error | two blocks with the same name in one template |
| [`extends-not-first`](rules/extends-not-first.md) | error | an `{% extends %}` after another tag in a Django template |
| [`content-outside-blocks`](rules/content-outside-blocks.md) | error | output outside blocks in a template that extends another |

## Suspicious

The rules that find what is likely wrong, though the template can be right, e.g. a filter that the engine registers. They report warnings, unless the project sets another level.

| Rule | Default level | What it finds |
| --- | --- | --- |
| [`unknown-tag`](rules/unknown-tag.md) | warn | a tag that the template's dialect doesn't have |
| [`unknown-filter`](rules/unknown-filter.md) | warn | a filter that the template's dialect doesn't have |
| [`foreign-tag`](rules/foreign-tag.md) | warn | a tag that is spelled as another dialect spells it |
| [`foreign-comment`](rules/foreign-comment.md) | warn | a `{# #}` in a dialect without such comments |
| [`foreign-loop-variable`](rules/foreign-loop-variable.md) | warn | a read of another dialect's loop variable in a `for` loop |
| [`lax-markup`](rules/lax-markup.md) | warn | the markup of a Liquid tag or `{{ }}` that only Liquid's lax parser reads |
| [`ignored-markup`](rules/ignored-markup.md) | warn | text after the name of an `{% else %}` or end tag, which the dialect ignores |
| [`clause-after-else`](rules/clause-after-else.md) | warn | a clause after the `{% else %}` of an `if`, `unless` or `case` block |
| [`string-block-label`](rules/string-block-label.md) | warn | a block whose name is a string |
| [`unused-variable`](rules/unused-variable.md) | warn | a variable that is set and never read |
| [`unused-macro`](rules/unused-macro.md) | warn | a macro that only its own template can call, and doesn't |
| [`unused-import`](rules/unused-import.md) | warn | a name that is imported and never used |
| [`unused-load`](rules/unused-load.md) | warn | a `{% load %}` of tags and filters that a Django template never uses |
| [`deprecated-tag`](rules/deprecated-tag.md) | warn | a tag that the template's dialect has deprecated |
| [`deprecated-filter`](rules/deprecated-filter.md) | warn | a filter that the template's dialect has deprecated |
| [`invalid-suppression`](rules/invalid-suppression.md) | warn | a suppression comment that can't be read |

## Restriction

The rules that find what can be right, but that a project may not want in its templates. They are off, unless the project sets another level.

| Rule | Default level | What it finds |
| --- | --- | --- |
| [`unescaped-output`](rules/unescaped-output.md) | off | a filter that outputs a value without escaping it |
| [`autoescape-off`](rules/autoescape-off.md) | off | an `{% autoescape %}` block that turns escaping off |
