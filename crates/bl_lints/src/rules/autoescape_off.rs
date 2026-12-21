//! The [AUTOESCAPE_OFF] rule.

use std::convert::Infallible;

use bl_ast::{
    AstNodeRef, AstVisitorMutSelf, ByteRange, GenericTag, ast_visitor_mut_self_default_impl,
};
use bl_ast_utils::Template;

use crate::{Findings, Rule, registry::declare_rule};

declare_rule! {
    /// ## What it does
    /// Checks for an `{% autoescape %}` block that turns escaping off.
    ///
    /// ## Why restrict this?
    /// Nothing in the block is escaped, including what is added to it later, so
    /// if any of it comes from a user, they can put a script in the page.
    ///
    /// A template that isn't HTML, such as a plain-text email, needs escaping
    /// off, so this rule is off by default. Turn it on to have each block
    /// looked at, and suppress it where escaping has to be off.
    ///
    /// ## Example
    /// ```django
    /// {% autoescape off %}{{ comment.body }}{% endautoescape %}
    /// ```
    ///
    /// Use instead:
    /// ```django
    /// {{ comment.body }}
    /// ```
    ///
    /// ## References
    /// - [Django: `autoescape`](https://docs.djangoproject.com/en/stable/ref/templates/builtins/#autoescape)
    /// - [Jinja: autoescape overrides](https://jinja.palletsprojects.com/en/stable/templates/#autoescape-overrides)
    /// - [Twig: `autoescape`](https://twig.symfony.com/doc/3.x/tags/autoescape.html)
    pub AUTOESCAPE_OFF: "autoescape-off",
    restriction,
    off,
    "an `{% autoescape %}` block that turns escaping off"
}

/// Report each `{% autoescape %}` tag of `template` that turns escaping off,
/// see [bl_ast::Dialect::autoescape_off].
pub(crate) fn check(template: Template, findings: &mut Findings) {
    let Some(off) = template.dialect.autoescape_off() else {
        return;
    };
    let mut blocks = Blocks { template, off, found: Vec::new() };
    let Ok(()) = blocks.visit_document(template.document);

    for range in blocks.found {
        let span = template.span(range);
        findings.add(Rule::AutoescapeOff, span, |report| {
            report
                .title("this block turns escaping off")
                .add_labelled_span(span, "nothing in the block is escaped")
                .add_help("remove the block, or suppress this rule here if its values are trusted");
        });
    }
}

/// Collects the `{% autoescape %}` tags whose argument is `off`.
struct Blocks<'t> {
    template: Template<'t>,
    off: &'static str,
    found: Vec<ByteRange>,
}

impl AstVisitorMutSelf for Blocks<'_> {
    type Error = Infallible;

    ast_visitor_mut_self_default_impl!(hiding: GenericTag);

    type GenericTagRet = ();

    fn visit_generic_tag(&mut self, node: AstNodeRef<GenericTag>) -> Result<(), Infallible> {
        if self.template.hunk(node.name.range()) == "autoescape"
            && let [arg] = node.args.nodes
            && self.template.hunk(arg.range()) == self.off
        {
            self.found.push(node.range());
        }
        Ok(())
    }
}
