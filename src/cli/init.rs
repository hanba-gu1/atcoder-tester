use std::path::PathBuf;

use anyhow::Result;
use dir_structure::traits::sync::DirStructureItem;
use hooq::hooq;

use crate::{api::config::CONFIG_FILE_NAME, ensure};

#[derive(Debug, clap::Args)]
pub struct Init {
    #[arg(default_value = ".")]
    dest: PathBuf,
}

#[derive(dir_structure::DirStructure)]
struct AcTesterDir {
    #[dir_structure(path = "actester.toml")]
    config: String,
    #[dir_structure(path = ".gitignore")]
    gitignore: String,

    #[dir_structure(path = "Cargo.toml")]
    workspace_cargo_toml: String,
    #[dir_structure(path = ".cargo/config.toml")]
    cargo_config: String,

    #[dir_structure(path = "libs/Cargo.toml")]
    libs_cargo_toml: String,
    #[dir_structure(path = "libs/src/lib.rs")]
    libs_lib: String,

    #[dir_structure(path = "template/Cargo.toml")]
    template_cargo_toml: String,
    #[dir_structure(path = "template/src/main.rs")]
    template_main: String,
}

#[hooq(anyhow)]
impl Init {
    pub fn init(&self) -> Result<()> {
        let config_file_path = self.dest.join(CONFIG_FILE_NAME);

        ensure!(
            !config_file_path.exists(),
            "`{CONFIG_FILE_NAME}` already exists",
        );

        let actester_dir = AcTesterDir {
            config: include_str!("assets/actester.toml").to_string(),
            gitignore: include_str!("assets/gitignore").to_string(),

            workspace_cargo_toml: include_str!("assets/workspace-Cargo.toml").to_string(),
            cargo_config: include_str!("assets/cargo-config.toml").to_string(),

            libs_cargo_toml: include_str!("assets/libs-Cargo.toml").to_string(),
            libs_lib: include_str!("assets/libs-lib.rs").to_string(),

            template_cargo_toml: include_str!("assets/template-Cargo.toml").to_string(),
            template_main: include_str!("assets/template-main.rs").to_string(),
        };
        actester_dir.write(&self.dest)?;

        Ok(())
    }
}
