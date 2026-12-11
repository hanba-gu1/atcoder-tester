use syn::{Ident, visit::Visit};

pub(super) struct ExportedMacrosCollector<'a> {
    pub(super) macros: Vec<&'a Ident>,
}

impl<'a> Visit<'a> for ExportedMacrosCollector<'a> {
    fn visit_item_macro(&mut self, node: &'a syn::ItemMacro) {
        if node
            .attrs
            .iter()
            .any(|attr| attr.path().is_ident("macro_export"))
            && let Some(ident) = &node.ident
        {
            self.macros.push(ident);
        }
    }
}

impl ExportedMacrosCollector<'_> {
    pub(super) fn new() -> Self {
        Self { macros: Vec::new() }
    }
}
