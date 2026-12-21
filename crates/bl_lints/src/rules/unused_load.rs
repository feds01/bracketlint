//! The [UNUSED_LOAD] rule.

use std::convert::Infallible;

use bl_ast::{
    AstNodeRef, AstVisitorMutSelf, ByteRange, GenericTag, ast_visitor_mut_self_default_impl,
};
use bl_ast_utils::{Template, bindings::markup_words};

use crate::{Findings, Rule, registry::declare_rule};

declare_rule! {
    /// ## What it does
    /// Checks for a `{% load %}` of a library that ships with Django, or of a
    /// tag or filter from any library, that the template never uses.
    ///
    /// ## Why is this bad?
    /// A `{% load %}` only gives its own template the library's tags and
    /// filters, not those that it extends or includes, so one that the template
    /// doesn't use does nothing.
    ///
    /// bracketlint doesn't know the tags and filters of a project's own
    /// libraries, so this rule doesn't check a `{% load %}` of one.
    ///
    /// ## Example
    /// ```django
    /// {% load i18n static %}
    /// <img src="{% static 'logo.png' %}">
    /// ```
    ///
    /// Use instead:
    /// ```django
    /// {% load static %}
    /// <img src="{% static 'logo.png' %}">
    /// ```
    ///
    /// ## References
    /// - [Django: `load`](https://docs.djangoproject.com/en/stable/ref/templates/builtins/#load)
    /// - [Django: custom libraries and template inheritance](https://docs.djangoproject.com/en/stable/ref/templates/language/#custom-libraries-and-template-inheritance)
    pub UNUSED_LOAD: "unused-load",
    suspicious,
    warn,
    "a `{% load %}` of tags and filters that a Django template never uses"
}

/// Report each library, or tag or filter of one, that a [Django] template loads
/// and doesn't use, see [bl_ast::Dialect::libraries].
///
/// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/builtins/#load
pub(crate) fn check(template: Template, findings: &mut Findings) {
    let Some(libraries) = template.dialect.libraries() else {
        return;
    };
    let mut loads = Loads { template, loaded: Vec::new(), tags: Vec::new() };
    let Ok(()) = loads.visit_document(template.document);
    let Loads { loaded, tags, .. } = loads;
    if loaded.is_empty() {
        return;
    }

    // The names in the `{% load %}`s themselves don't use anything.
    let mut words = markup_words(template);
    words.retain(|word| {
        !word.is_field && !tags.iter().any(|tag| (tag.start()..=tag.end()).contains(&word.start))
    });
    let is_used = |name: &str| words.iter().any(|word| word.text == name);

    for Loaded { name, is_library } in loaded {
        let label = template.hunk(name);
        let title = if is_library {
            let Some(library) = libraries.iter().find(|library| library.name == label) else {
                continue;
            };
            if library.tags.iter().chain(library.filters).any(|&name| is_used(name)) {
                continue;
            }
            format!("the library `{label}` is never used")
        } else if is_used(label) {
            continue;
        } else {
            format!("`{label}` is loaded and never used")
        };

        let span = template.span(name);
        findings.add(Rule::UnusedLoad, span, |report| {
            report
                .title(title)
                .add_labelled_span(span, "loaded here")
                .add_help("remove it from the `{% load %}`");
        });
    }
}

/// A name in a `{% load %}`.
struct Loaded {
    name: ByteRange,

    /// Whether the name is a library, rather than a tag or a filter of the
    /// library after `from`.
    is_library: bool,
}

/// Collects what the `{% load %}`s of a template load, and where they are.
struct Loads<'t> {
    template: Template<'t>,
    loaded: Vec<Loaded>,
    tags: Vec<ByteRange>,
}

impl AstVisitorMutSelf for Loads<'_> {
    type Error = Infallible;

    ast_visitor_mut_self_default_impl!(hiding: GenericTag);

    type GenericTagRet = ();

    fn visit_generic_tag(&mut self, node: AstNodeRef<GenericTag>) -> Result<(), Infallible> {
        if self.template.hunk(node.name.range()) != "load" {
            return Ok(());
        }

        let args = node.args.nodes;
        let (names, is_library) = match args {
            [names @ .., from, _] if self.template.hunk(from.range()) == "from" => (names, false),
            names => (names, true),
        };
        self.loaded.extend(names.iter().map(|name| Loaded { name: name.range(), is_library }));
        self.tags.push(node.range());
        Ok(())
    }
}
