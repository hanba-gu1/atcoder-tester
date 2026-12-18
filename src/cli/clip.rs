use std::env::current_dir;

use anyhow::Result;
use hooq::hooq;

use crate::{
    api::{
        clipboard::copy_text,
        config::{Config, Contest},
        contest::{resolve_contest_dir, specify_task},
        expand_files::expand_files,
        testcase::{build_for_test, display_all_test_results, get_testcases, test_all_testcases},
    },
    fail,
};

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
