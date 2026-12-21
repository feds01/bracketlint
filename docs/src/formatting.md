# Formatting

`bracketlint fmt` formats the templates in the given files or directories, in
place. `--check` lists the templates that formatting would change, and `--diff`
prints how it would change them, without writing any file. See the
[command line](command-line.md#bracketlint-fmt).

What it changes depends on what the templates output, which the
[`markup`](configuration.md#markup) setting in the project's
`bracketlint.toml` says: HTML, the default, or text.

## HTML

HTML shows a run of whitespace as a single space, so in an `html` template,
`bracketlint fmt` indents the text and wraps its lines. It indents by 4 spaces,
and wraps at 80 columns:

```diff
-<p>{% if user %}Welcome back, {{ user.name }}! You have {{ count }} new messages waiting for you.{% endif %}</p>
+<p>
+    {% if user %}
+        Welcome back, {{ user.name }}! You have {{ count }} new messages waiting
+        for you.
+    {% endif %}
+</p>
```

It formats the body of a `<script>` as JavaScript, and that of a `<style>` as
CSS. A body that doesn't parse is kept as it is written, and reported as a
warning.

## Text

Whitespace in a `text` template, such as Markdown, a plain-text email or a
prompt for a language model, is part of its output, so `bracketlint fmt` keeps
all of the text between its tags exactly as it is written, and only formats
the tags.

With [`layout = "blocks"`](configuration.md#layout), it also puts the tags of
an `if`, `unless`, `for`, `case`, `capture`, `block` or `with` in a `text`
template on lines of their own. For example,

```liquid
{% if media %}Search the files first.{% else %}Answer directly.{% endif %}
```

becomes

```liquid
{% if media -%}
Search the files first.
{%- else -%}
Answer directly.
{%- endif %}
```

The `-` markers trim the line breaks that this adds, so the template outputs
the same, unless its engine is set up to trim only spaces, such as LiquidJS with
`greedy: false`. A `-` would trim a space next to the tag too, so a tag stays
next to a space that is output, as in `Dear {% if name %}`. Django has no such
markers, so the tags of its templates stay where they are.
