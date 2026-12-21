//! The [DUPLICATE_BLOCK] rule.

use std::convert::Infallible;

use bl_ast::{
    AstNodeRef, AstVisitorMutSelf, Block, BlockShortcut, ByteRange, GenericTag, Name,
    ast_visitor_mut_self_default_impl, walk_mut_self,
};
use bl_ast_utils::Template;

use crate::{Findings, Rule, registry::declare_rule};

declare_rule! {
    /// ## What it does
    /// Checks for blocks with the same name in one template.
    ///
    /// ## Why is this bad?
    /// Django, Jinja, Nunjucks and Twig reject a template that defines a block
    /// twice, since a template that extends it couldn't tell which one it
    /// overrides. The blocks in a Twig `{% embed %}` override those of the
    /// template that it embeds, so they only clash with each other.
    ///
    /// ## Example
    /// ```jinja
    /// {% block content %}{% endblock %}
    /// {% block content %}{% endblock %}
    /// ```
    ///
    /// Use instead:
    /// ```jinja
    /// {% block content %}{% endblock %}
    /// {% block sidebar %}{% endblock %}
    /// ```
    ///
    /// ## References
    /// - [Django: template inheritance](https://docs.djangoproject.com/en/stable/ref/templates/language/#template-inheritance)
    /// - [Jinja: child template](https://jinja.palletsprojects.com/en/stable/templates/#child-template)
    /// - [Twig: `extends`](https://twig.symfony.com/doc/3.x/tags/extends.html#child-template)
    pub DUPLICATE_BLOCK: "duplicate-block",
    correctness,
    error,
    "two blocks with the same name in one template"
}

/// Report each block whose name an earlier block in `template` has, which
/// [Django], [Jinja], [Nunjucks] and [Twig] reject.
///
/// [Django]: https://docs.djangoproject.com/en/stable/ref/templates/language/#template-inheritance
/// [Jinja]: https://jinja.palletsprojects.com/en/stable/templates/#child-template
/// [Nunjucks]: https://github.com/mozilla/nunjucks/blob/v3.2.4/nunjucks/src/compiler.js#L1140-L1147
/// [Twig]: https://twig.symfony.com/doc/3.x/tags/extends.html#child-template
pub(crate) fn check(template: Template, findings: &mut Findings) {
    let mut blocks = Blocks { template, scopes: vec![Vec::new()], duplicates: Vec::new() };
    let Ok(()) = blocks.visit_document(template.document);

    for Duplicate { name, first } in blocks.duplicates {
        let label = template.hunk(name);
        findings.add(Rule::DuplicateBlock, template.span(name), |report| {
            report
                .title(format!("the block `{label}` is defined twice"))
                .add_labelled_span(template.span(name), "defined again here")
                .add_labelled_span(template.span(first), "first defined here")
                .add_help("a template can define a block only once, so rename or remove one");
        });
    }
}

/// A block whose name an earlier block has.
struct Duplicate {
    /// The name of the block.
    name: ByteRange,

    /// The name of the earlier block.
    first: ByteRange,
}

/// Finds the blocks of a template whose names an earlier block has.
struct Blocks<'t> {
    template: Template<'t>,

    /// The names of the blocks of the template, and those of each Twig
    /// `{% embed %}` that is open, innermost last.
    scopes: Vec<Vec<ByteRange>>,

    duplicates: Vec<Duplicate>,
}

impl Blocks<'_> {
    fn add(&mut self, label: AstNodeRef<Name>) {
        let (template, name) = (self.template, label.range());
        let scope = self.scopes.last_mut().expect("the template's scope is never closed");
        match scope.iter().find(|&&first| template.hunk(first) == template.hunk(name)) {
            Some(&first) => self.duplicates.push(Duplicate { name, first }),
            None => scope.push(name),
        }
    }
}

impl AstVisitorMutSelf for Blocks<'_> {
    type Error = Infallible;

    ast_visitor_mut_self_default_impl!(hiding: Block, BlockShortcut, GenericTag);

    type BlockRet = ();

    fn visit_block(&mut self, node: AstNodeRef<Block>) -> Result<(), Infallible> {
        if let Some(label) = node.label {
            self.add(label);
        }
        walk_mut_self::walk_block(self, node)?;
        Ok(())
    }

    type BlockShortcutRet = ();

    fn visit_block_shortcut(&mut self, node: AstNodeRef<BlockShortcut>) -> Result<(), Infallible> {
        self.add(node.label);
        Ok(())
    }

    type GenericTagRet = ();

    /// The blocks between a [Twig] `{% embed %}` and its `{% endembed %}`,
    /// which the parser reads as tags of their own, override those of the
    /// template that it embeds, see [bl_ast::Dialect::has_embed_blocks].
    ///
    /// [Twig]: https://twig.symfony.com/doc/3.x/tags/embed.html
    fn visit_generic_tag(&mut self, node: AstNodeRef<GenericTag>) -> Result<(), Infallible> {
        if self.template.dialect.has_embed_blocks() {
            match self.template.hunk(node.name.range()) {
                "embed" => self.scopes.push(Vec::new()),
                "endembed" if self.scopes.len() > 1 => drop(self.scopes.pop()),
                _ => {}
            }
        }
        walk_mut_self::walk_generic_tag(self, node)?;
        Ok(())
    }
}
