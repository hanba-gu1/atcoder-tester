use syn::visit_mut::VisitMut;

pub(super) struct ExportedMacrosCollector {
    pub macro_uses: Vec<syn::Ident>,
    pub move_macros: Vec<syn::Item>,
}

impl VisitMut for ExportedMacrosCollector {
    fn visit_file_mut(&mut self, node: &mut syn::File) {
        for item in &mut node.items {
            if let syn::Item::Macro(mac) = item {
                let old_len = mac.attrs.len();
                mac.attrs
                    .retain(|attr| !attr.path().is_ident("macro_export"));
                if mac.attrs.len() != old_len
                    && let Some(ident) = &mac.ident
                {
                    self.macro_uses.push(ident.clone());
                }
            }
        }

        syn::visit_mut::visit_file_mut(self, node);
    }
    fn visit_item_mod_mut(&mut self, node: &mut syn::ItemMod) {
        if let Some((_, items)) = &mut node.content {
            let exported_macros = items.extract_if(.., |item| {
                if let syn::Item::Macro(mac) = item {
                    let old_len = mac.attrs.len();
                    mac.attrs
                        .retain(|attr| !attr.path().is_ident("macro_export"));
                    let is_exported = mac.attrs.len() != old_len;
                    if is_exported && let Some(ident) = &mac.ident {
                        self.macro_uses.push(ident.clone());
                    }
                    is_exported
                } else {
                    false
                }
            });
            self.move_macros.extend(exported_macros);
        }

        syn::visit_mut::visit_item_mod_mut(self, node);
    }
}

impl ExportedMacrosCollector {
    pub(super) fn new() -> Self {
        Self {
            macro_uses: Vec::new(),
            move_macros: Vec::new(),
        }
    }
}
