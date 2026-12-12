use std::env::current_dir;

use anyhow::Result;
use arboard::Clipboard;
use hooq::hooq;

use crate::{
    api::{
        config::{Config, Contest},
        contest::{resolve_contest_dir, specify_task},
        expand_files::expand_files,
        testcase::{build_for_test, display_all_test_results, get_testcases, test_all_testcases},
    },
    fail,
};

fn copy_text(copy_str: &str) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        use std::{
            io::Write,
            process::{Command, Stdio},
        };

        let _ = Clipboard::new()?;

        let mut child = Command::new(std::env::current_exe()?)
            .arg("__daemonize_clipboard")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .current_dir("/")
            .spawn()?;
        child
            .stdin
            .take()
            .context("failed to open clipboard daemon stdin")?
            .write_all(copy_str.as_bytes())?;
    }

    #[cfg(not(target_os = "linux"))]
    Clipboard::new()?.set_text(copy_str)?;

    Ok(())
}

#[derive(Debug, clap::Args)]
pub struct Clip {
    task: String,
    #[arg(long = "contest", short = 'c')]
    contest: Option<String>,
    #[arg(long = "no-test")]
    no_test: bool,
    #[arg(long = "no-build")]
    no_build: bool,
}

#[derive(Debug, clap::Args)]
pub struct DemonizeClipboard {
    copy_str: String,
}

#[hooq(anyhow)]
impl Clip {
    pub async fn clip(&self) -> Result<()> {
        let current_dir = current_dir()?;
        let (root_dir, config) = Config::read(&current_dir)?;
        let contest_dir = resolve_contest_dir(&root_dir, self.contest.as_deref(), &current_dir)?;
        let contest_data = Contest::read(&contest_dir)?;

        let task = specify_task(&contest_data, &self.task)?;

        if !self.no_test && config.clip.test {
            let testcases = get_testcases(&contest_dir, &task.alias)?;

            if !testcases.is_empty() {
                if !self.no_build {
                    build_for_test(&root_dir, &contest_data, task)?;
                }
                let results =
                    test_all_testcases(&root_dir, task, &testcases, config.test.parallel_jobs)
                        .await?;
                display_all_test_results(&testcases, &results);
                let all_ac = results.iter().all(|result| result.status.is_ac());
                if !all_ac {
                    copy_text("")?;
                    fail!("Some testcases were not passed.");
                }
            } else {
                eprintln!("No testcase was found.");
            }
        }

        let result_file = expand_files(
            &task.source_path(&contest_dir),
            &root_dir.join(&config.libs.path),
        )?;

        copy_text(&result_file)?;

        eprintln!("Copied!");

        Ok(())
    }
}

#[cfg(target_os = "linux")]
pub fn copy_and_wait() -> Result<()> {
    use std::io::Read;

    use arboard::SetExtLinux;

    let mut copy_text = String::new();
    std::io::stdin().read_to_string(&mut copy_text)?;

    let mut clipboard = Clipboard::new()?;
    clipboard.set().wait().text(copy_text)?;
    Ok(())
}
