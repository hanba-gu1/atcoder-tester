use std::{
    fs,
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use hooq::hooq;
use serde::{Deserialize, Serialize};
use serde_inline_default::serde_inline_default;

use crate::ensure;

pub const CONFIG_FILE_NAME: &str = "actester.toml";
pub const CONTEST_DATA_FILE_NAME: &str = "contest.json";

#[derive(Debug, Deserialize)]
pub struct Config {
    #[serde(default = "default_section")]
    pub template: Template,
    #[serde(default = "default_section")]
    pub libs: Libs,
    #[serde(default = "default_section")]
    pub submit: Submit,
    #[serde(default = "default_section")]
    pub clip: Clip,
    #[serde(default = "default_section")]
    pub open: Open,
    #[serde(default = "default_section")]
    pub test: Test,
}

fn default_section<T: serde::de::DeserializeOwned>() -> T {
    toml::from_str("").expect("every field of this section has a default")
}

#[hooq(anyhow)]
impl Config {
    pub fn read(dir: &Path) -> Result<(PathBuf, Self)> {
        let mut ret_dir = dir.to_path_buf();

        let config = loop {
            let config_file_path = ret_dir.join(CONFIG_FILE_NAME);
            if config_file_path.exists() {
                break toml::from_slice(
                    &fs::read(config_file_path)
                        .context(format!("failed to read `{CONFIG_FILE_NAME}`"))?,
                )?;
            }
            ensure!(
                ret_dir.pop(),
                "could not find `{CONFIG_FILE_NAME}` in `{}` or any parent directory",
                dir.display()
            );
        };

        Ok((ret_dir, config))
    }
}

#[serde_inline_default]
#[derive(Debug, Deserialize)]
pub struct Template {
    #[serde_inline_default("template/src/main.rs".into())]
    pub path: PathBuf,
    #[serde_inline_default("2024".to_string())]
    pub edition: String,
    #[serde_inline_default(String::new())]
    pub dependencies: String,
}

#[serde_inline_default]
#[derive(Debug, Deserialize)]
pub struct Libs {
    #[serde_inline_default("libs/src/lib.rs".into())]
    pub path: PathBuf,
}

#[serde_inline_default]
#[derive(Debug, Deserialize)]
pub struct Submit {
    #[serde_inline_default(true)]
    pub pre_test: bool,
    #[serde_inline_default("6088".to_string())]
    pub language_id: String,
}

#[serde_inline_default]
#[derive(Debug, Deserialize)]
pub struct Clip {
    #[serde_inline_default(true)]
    pub pre_test: bool,
}

#[serde_inline_default]
#[derive(Debug, Deserialize)]
pub struct Open {
    #[serde_inline_default(None)]
    pub command: Option<Vec<String>>,
}

#[serde_inline_default]
#[derive(Debug, Deserialize)]
pub struct Test {
    #[serde_inline_default(NonZeroUsize::new(10).unwrap())]
    pub parallel_jobs: NonZeroUsize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Contest {
    pub name: String,
    pub title: String,
    pub tasks: Vec<Task>,
}

#[hooq(anyhow)]
impl Contest {
    pub fn read(contest_dir: &Path) -> Result<Self> {
        let contest_data_file_path = contest_dir.join(CONTEST_DATA_FILE_NAME);
        let content = fs::read(contest_data_file_path)
            .with_context(|| format!("failed read `{CONTEST_DATA_FILE_NAME}`"))?;
        let contest_data: Contest = serde_json::from_slice(&content)?;

        Ok(contest_data)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub alias: String,
    pub name: String,
    pub title: String,
}

impl Task {
    pub fn source_path(&self, contest_dir: &Path) -> PathBuf {
        contest_dir.join(format!("src/bin/{}.rs", self.alias))
    }
    pub fn debug_exec_file_path(&self, root_dir: &Path) -> PathBuf {
        root_dir.join(format!("target/debug/{}", self.name))
    }
}
