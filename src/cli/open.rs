use std::{env::current_dir, process::Command};

use anyhow::Result;
use hooq::hooq;

use crate::{
    api::{
        config::{Config, Contest},
        contest::{resolve_contest_dir, specify_task},
    },
    ensure, fail,
};

#[derive(Debug, clap::Args)]
pub struct Open {
    task: String,
    #[arg(long = "contest", short = 'c')]
    contest: Option<String>,
}

#[hooq(anyhow)]
impl Open {
    pub fn open(&self) -> Result<()> {
        let current_dir = current_dir()?;
        let (root_dir, config) = Config::read(&current_dir)?;

        let Some(open_command) = &config.open.command else {
            fail!("open command is empty")
        };

        let contest_dir = resolve_contest_dir(&root_dir, self.contest.as_deref(), &current_dir)?;
        let contest_data = Contest::read(&contest_dir)?;

        let task = specify_task(&contest_data, &self.task)?;

        let source_path = task.source_path(&contest_dir);
        let source_path = source_path.to_string_lossy();
        let command: Vec<_> = open_command
            .iter()
            .map(|arg| arg.replace("$file", &source_path))
            .collect();
        let [command, args @ ..] = &command[..] else {
            fail!("open command is empty")
        };

        let status = Command::new(command).args(args).status()?;

        ensure!(status.success(), "failed to open file ({status})");

        Ok(())
    }
}
