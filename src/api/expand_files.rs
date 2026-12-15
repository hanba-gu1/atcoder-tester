mod add_use_macro;
mod debug_cfgs_remove;
mod insert_crate_libs_path;

use std::{fs, path::Path};

use anyhow::{Result, anyhow};
use syn::{fold::Fold, visit_mut::VisitMut};
use syn_file_expand::read_full_crate_source_code;

pub fn expand_files(main_crate: &Path, library_crate: &Path) -> Result<String> {
    let main_file = fs::read_to_string(main_crate)?;

    let mut libs_file = read_full_crate_source_code(library_crate, |_| Ok(false))
        .map_err(|err| anyhow!("{err}"))?;

    debug_cfgs_remove::DebugCfgsRemover.visit_file_mut(&mut libs_file);
    libs_file = insert_crate_libs_path::CrateLibsPathInserter.fold_file(libs_file);
    let mut exported_macros_collector = add_use_macro::ExportedMacrosCollector::new();
    exported_macros_collector.visit_file_mut(&mut libs_file);

    let syn::File { attrs, items, .. } = &libs_file;
    let add_use_macro::ExportedMacrosCollector {
        macro_uses,
        move_macros,
    } = exported_macros_collector;

    let libs_file: syn::File = syn::parse_quote! {
        #[allow(unused)]
        mod libs {
            #(#attrs)*
            #(#items)*

            #(#move_macros)*
            pub(crate) use crate::{
                #(#macro_uses),*
            };
        }
    };

    let result_file = format!("{main_file}\n{}", prettyplease::unparse(&libs_file));

    Ok(result_file)
}
