use std::{env::current_dir, process::Command};

use anyhow::Result;
use hooq::hooq;

use crate::{
    api::{
        config::{Config, Contest},
        contest::specify_task,
    },
    ensure, fail,
};

#[derive(Debug, clap::Args)]
pub struct Open {
    task: String,
}

#[hooq(anyhow)]
impl Open {
    pub fn open(&self) -> Result<()> {
        let current_dir = current_dir()?;
        let (_, config) = Config::read(&current_dir)?;
        let (contest_dir, contest_data) = Contest::read(&current_dir)?;

        let task = specify_task(&contest_data, &self.task)?;

        let command: Vec<_> = config
            .open
            .command
            .iter()
            .map(|command| {
                command.replace("$file", &task.source_path(&contest_dir).to_string_lossy())
            })
            .collect();
        let [command, args @ ..] = &command[..] else {
            fail!("open command is empty")
        };

        let output = Command::new(command).args(args).output()?;

        ensure!(
            output.status.success(),
            "failed to open file\nstderr: {}",
            String::from_utf8_lossy(&output.stderr),
        );

        Ok(())
    }
}
