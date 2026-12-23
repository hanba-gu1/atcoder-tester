use std::process::Command;

use anyhow::Result;
use hooq::hooq;

use crate::{cli::common::TaskArgs, ensure, fail};

#[derive(Debug, clap::Args)]
pub struct Open {
    #[command(flatten)]
    task_args: TaskArgs,
}

#[hooq(anyhow)]
impl Open {
    pub fn open(&self) -> Result<()> {
        let target = self.task_args.resolve()?;

        let Some(open_command) = &target.config.open.command else {
            fail!("open command is empty")
        };

        let source_path = target.task.source_path(&target.contest_dir);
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
