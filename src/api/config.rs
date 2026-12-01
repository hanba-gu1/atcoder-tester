use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use hooq::hooq;
use serde::{Deserialize, Serialize};

use crate::ensure;

pub const CONFIG_FILE_NAME: &str = "actester.toml";
pub const CONTEST_DATA_FILE_NAME: &str = "contest.json";

#[derive(Debug, Deserialize)]
pub struct Config {
    pub template: Template,
    pub libs: Libs,
    pub submit: Submit,
    pub clip: Clip,
    pub open: Open,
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

#[derive(Debug, Deserialize)]
pub struct Template {
    pub path: PathBuf,
    pub edition: String,
    pub dependencies: String,
}

#[derive(Debug, Deserialize)]
pub struct Libs {
    pub path: PathBuf,
}

#[derive(Debug, Deserialize)]
pub struct Submit {
    pub test: bool,
    pub language_id: String,
}

#[derive(Debug, Deserialize)]
pub struct Clip {
    pub test: bool,
}

#[derive(Debug, Deserialize)]
pub struct Open {
    pub command: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Contest {
    pub name: String,
    pub title: String,
    pub tasks: Vec<Task>,
}

#[hooq(anyhow)]
impl Contest {
    pub fn read(dir: &Path) -> Result<(PathBuf, Self)> {
        let mut reading_dir = dir.to_path_buf();

        let contest_data = loop {
            let contest_data_file_path = reading_dir.join(CONTEST_DATA_FILE_NAME);
            if contest_data_file_path.exists() {
                let content = fs::read(contest_data_file_path)
                    .context(format!("failed read `{CONTEST_DATA_FILE_NAME}`"))?;
                let contest_data = serde_json::from_slice::<Contest>(&content)?;
                break contest_data;
            }
            ensure!(
                reading_dir.pop(),
                "could not find `{CONTEST_DATA_FILE_NAME}` in `{}` or any parent directory",
                dir.display(),
            );
        };

        Ok((reading_dir, contest_data))
    }
}

#[derive(Debug, Serialize, Deserialize)]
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
