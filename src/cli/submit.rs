use std::{env::current_dir, path::Path};

use anyhow::Result;
use dialoguer::{Confirm, theme::ColorfulTheme};
use hooq::hooq;

use crate::{
    api::{
        config::{Config, Contest},
        contest::{search_contest_dir, specify_task, submit_code},
        expand_files::expand_files,
        http::build_client,
        testcase_test::{
            build_for_test, display_all_test_results, get_testcases, test_all_testcases,
        },
    },
    ensure,
};

#[derive(Debug, clap::Args)]
pub struct Submit {
    task: String,
    #[arg(long = "contest", short = 'c')]
    contest: Option<String>,
    #[arg(long = "no-test")]
    no_test: bool,
    #[arg(long = "no-build")]
    no_build: bool,
}

#[hooq(anyhow)]
impl Submit {
    pub async fn submit(&self) -> Result<()> {
        let client = build_client()?;
        let current_dir = current_dir()?;
        let (root_dir, config) = Config::read(&current_dir)?;
        let contest_dir = self
            .contest
            .as_ref()
            .map(|contest| Ok(root_dir.join(contest)))
            .unwrap_or_else(|| search_contest_dir(&current_dir).map(Path::to_path_buf))?;
        let contest_data = Contest::read(&contest_dir)?;

        let task = specify_task(&contest_data, &self.task)?;

        if !self.no_test && config.submit.test {
            let testcases = get_testcases(&contest_dir, &task.alias)?;

            if testcases.is_empty() {
                let proceed = Confirm::with_theme(&ColorfulTheme::default())
                    .with_prompt("No testcase was found. Do you want to submit?")
                    .default(true)
                    .interact()?;
                ensure!(proceed, "Canceled submit.");
            } else {
                if !self.no_build {
                    build_for_test(&root_dir, &contest_data, task)?;
                }
                let results = test_all_testcases(&root_dir, task, &testcases).await?;
                display_all_test_results(&testcases, &results);
                let all_ac = results.iter().all(|result| result.status.is_ac());
                ensure!(all_ac, "Some testcases were not passed.");
            }
        }

        let code = expand_files(
            &task.source_path(&contest_dir),
            &root_dir.join(&config.libs.path),
        )?;
        submit_code(&config, &client, &contest_data.name, &task.name, code).await?;
        eprintln!("Submitted!");

        Ok(())
    }
}
