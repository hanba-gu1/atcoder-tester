use std::{env::current_dir, num::NonZeroUsize, path::PathBuf};

use anyhow::Result;

use crate::api::{
    config::{Config, Contest, Task},
    contest::{resolve_contest_dir, specify_task},
};

#[derive(Debug)]
pub struct TaskTarget {
    pub root_dir: PathBuf,
    pub config: Config,
    pub contest_dir: PathBuf,
    pub contest: Contest,
    pub task: Task,
}

#[derive(Debug, clap::Args)]
pub struct TaskArgs {
    pub task: String,
    #[arg(short = 'c', long = "contest")]
    pub contest: Option<String>,
}
impl TaskArgs {
    pub fn resolve(&self) -> Result<TaskTarget> {
        let current_dir = current_dir()?;
        let (root_dir, config) = Config::read(&current_dir)?;
        let contest_dir =
            resolve_contest_dir(&root_dir, self.contest.as_deref(), &current_dir)?.into_owned();
        let contest = Contest::read(&contest_dir)?;
        let task = specify_task(&contest, &self.task)?.clone();
        Ok(TaskTarget {
            root_dir,
            config,
            contest_dir,
            contest,
            task,
        })
    }
}

#[derive(Debug, clap::Args)]
pub struct TestOptions {
    #[arg(long = "no-build")]
    pub no_build: bool,
    #[arg(long = "jobs", short = 'j')]
    pub jobs: Option<NonZeroUsize>,
}

#[derive(Debug, clap::Args)]
pub struct PreTestOptions {
    #[arg(long = "test", short = 't')]
    pub test: bool,
    #[arg(long = "no-test", overrides_with = "test")]
    pub no_test: bool,
}
