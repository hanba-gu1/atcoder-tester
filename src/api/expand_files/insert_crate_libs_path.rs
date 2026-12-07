use std::mem;

use syn::{fold::Fold, spanned::Spanned};

const LIBS_CRATE_NAME: &str = "libs";

pub(super) struct CrateLibsPathInserter;
impl Fold for CrateLibsPathInserter {
    fn fold_path(&mut self, mut node: syn::Path) -> syn::Path {
        if node
            .segments
            .first()
            .is_some_and(|seg| seg.ident == "crate")
        {
            node.segments.insert(
                1,
                syn::PathSegment {
                    arguments: syn::PathArguments::None,
                    ident: syn::Ident::new(LIBS_CRATE_NAME, node.span()),
                },
            );
        }

        node
    }
    fn fold_use_tree(&mut self, node: syn::UseTree) -> syn::UseTree {
        let span = node.span();
        match node {
            syn::UseTree::Path(mut use_path) if use_path.ident == "crate" => {
                use_path.tree = Box::new(syn::UseTree::Path(syn::UsePath {
                    ident: syn::Ident::new(LIBS_CRATE_NAME, span),
                    colon2_token: Default::default(),
                    tree: use_path.tree,
                }));

                syn::UseTree::Path(use_path)
            }
            syn::UseTree::Name(mut use_name) if use_name.ident == "crate" => {
                let crate_ident =
                    mem::replace(&mut use_name.ident, syn::Ident::new(LIBS_CRATE_NAME, span));
                syn::UseTree::Path(syn::UsePath {
                    ident: crate_ident,
                    colon2_token: Default::default(),
                    tree: Box::new(syn::UseTree::Name(use_name)),
                })
            }
            syn::UseTree::Rename(mut use_rename) if use_rename.ident == "crate" => {
                let crate_ident = mem::replace(
                    &mut use_rename.ident,
                    syn::Ident::new(LIBS_CRATE_NAME, span),
                );
                syn::UseTree::Path(syn::UsePath {
                    ident: crate_ident,
                    colon2_token: Default::default(),
                    tree: Box::new(syn::UseTree::Rename(use_rename)),
                })
            }
            syn::UseTree::Group(use_group) => syn::UseTree::Group(syn::UseGroup {
                brace_token: Default::default(),
                items: use_group
                    .items
                    .into_iter()
                    .map(|item| self.fold_use_tree(item))
                    .collect(),
            }),
            other => other,
        }
    }
    fn fold_vis_restricted(&mut self, node: syn::VisRestricted) -> syn::VisRestricted {
        node
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn insert_crate_libs_path_test() {
        let f: syn::File = syn::parse_quote! {
            use crate::some_lib;
            use some_libs;
            use crate::{a, b, c::d};
            use ::{crate as self_crate, x};
            use {crate as self_crate2, y};

            fn main() {
                let a: crate::some_mod::SomeType = crate::some_mod::some_func();
            }
        };
        let f = CrateLibsPathInserter.fold_file(f);

        let inserted_f: syn::File = syn::parse_quote! {
            use crate::libs::some_lib;
            use some_libs;
            use crate::libs::{a, b, c::d};
            use ::{crate::libs as self_crate, x};
            use {crate::libs as self_crate2, y};

            fn main() {
                let a: crate::libs::some_mod::SomeType = crate::libs::some_mod::some_func();
            }
        };

        assert_eq!(f, inserted_f);
    }
}
