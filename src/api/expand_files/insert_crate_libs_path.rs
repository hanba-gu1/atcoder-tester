use std::mem;

use proc_macro2::{TokenStream, TokenTree};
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
    fn fold_vis_restricted(&mut self, mut node: syn::VisRestricted) -> syn::VisRestricted {
        if node.in_token.is_some() {
            *node.path = self.fold_path(*node.path);
        }
        node
    }
    fn fold_macro(&mut self, mut node: syn::Macro) -> syn::Macro {
        fn insert_crate_path_in_macro_stream(tokens: TokenStream) -> TokenStream {
            let mut is_prev_dollar = false;
            let mut ret_tokens = Vec::new();
            for token_tree in tokens {
                match token_tree {
                    TokenTree::Punct(punct) if punct.as_char() == '$' => {
                        is_prev_dollar = true;
                        ret_tokens.push(TokenTree::Punct(punct));
                    }
                    TokenTree::Ident(ident) if is_prev_dollar && ident == "crate" => {
                        let span = ident.span();
                        is_prev_dollar = false;
                        ret_tokens.extend([
                            TokenTree::Ident(ident),
                            TokenTree::Punct(proc_macro2::Punct::new(
                                ':',
                                proc_macro2::Spacing::Joint,
                            )),
                            TokenTree::Punct(proc_macro2::Punct::new(
                                ':',
                                proc_macro2::Spacing::Alone,
                            )),
                            TokenTree::Ident(proc_macro2::Ident::new(LIBS_CRATE_NAME, span)),
                        ]);
                    }
                    TokenTree::Group(group) => {
                        is_prev_dollar = false;
                        ret_tokens.push(TokenTree::Group(proc_macro2::Group::new(
                            group.delimiter(),
                            insert_crate_path_in_macro_stream(group.stream()),
                        )));
                    }
                    other => {
                        is_prev_dollar = false;
                        ret_tokens.push(other);
                    }
                }
            }
            ret_tokens.into_iter().collect()
        }

        node.path = self.fold_path(node.path);
        node.tokens = insert_crate_path_in_macro_stream(node.tokens);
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

            macro_rules! some_macro {
                (rule, $arg1:expr) => {
                    $crate::some_func($arg1, 10);
                    for i in 0..10 {
                        $crate::some_macro!(i, $arg1);
                    }
                };
            }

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

            macro_rules! some_macro {
                (rule, $arg1:expr) => {
                    $crate::libs::some_func($arg1, 10);
                    for i in 0..10 {
                        $crate::libs::some_macro!(i, $arg1);
                    }
                };
            }

            fn main() {
                let a: crate::libs::some_mod::SomeType = crate::libs::some_mod::some_func();
            }
        };

        assert_eq!(f, inserted_f);
    }
}
