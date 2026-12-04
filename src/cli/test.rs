use std::{env::current_dir, path::Path};

use anyhow::{Context, Result};
use hooq::hooq;

use crate::{
    api::{
        config::{Config, Contest},
        contest::{search_contest_dir, specify_task},
        testcase_test::{
            build_for_test, display_all_test_results, display_test_result, get_testcases,
            test_all_testcases, testcase_test,
        },
    },
    ensure, user_error,
};

#[derive(Debug, clap::Args)]
pub struct Test {
    task: String,
    #[arg(short = 'c', long = "contest")]
    contest: Option<String>,
    #[arg(short = 's', long = "sample")]
    sample: Option<usize>,
    #[arg(long = "no-build")]
    no_build: bool,
}

#[hooq(anyhow)]
impl Test {
    pub async fn test(&self) -> Result<()> {
        let current_dir = current_dir()?;

        let (root_dir, _) = Config::read(&current_dir)?;
        let contest_dir = self
            .contest
            .as_ref()
            .map(|contest| Ok(root_dir.join(contest)))
            .unwrap_or_else(|| search_contest_dir(&current_dir).map(Path::to_path_buf))?;
        let contest_data = Contest::read(&contest_dir)?;
        let task = specify_task(&contest_data, &self.task)?;

        if let Some(sample_number) = self.sample {
            let testcase_name = format!("sample{sample_number}");
            let testcase = get_testcases(&contest_dir, &task.alias)?
                .into_iter()
                .find(|testcase| testcase.name == testcase_name)
                .with_context(|| user_error!("Testcase `{testcase_name}` doesn't exist."))?;

            if !self.no_build {
                build_for_test(&root_dir, &contest_data, task)?;
            }
            let result = testcase_test(&root_dir, task, &testcase).await?;
            display_test_result(&testcase, &result);
            ensure!(
                result.status.is_ac(),
                "Testcase `{testcase_name}` was not passed"
            );
        } else {
            let testcases = get_testcases(&contest_dir, &task.alias)?;
            ensure!(!testcases.is_empty(), "No testcase was found.");
            if !self.no_build {
                build_for_test(&root_dir, &contest_data, task)?;
            }
            let results = test_all_testcases(&root_dir, task, &testcases).await?;
            display_all_test_results(&testcases, &results);
            let incorrect_testcases: Vec<_> = results
                .iter()
                .zip(&testcases)
                .filter(|(result, _)| !result.status.is_ac())
                .map(|(_, sample)| sample.name.clone())
                .collect();
            ensure!(
                incorrect_testcases.is_empty(),
                "Testcases {} were not passed.",
                incorrect_testcases.join(", ")
            );
        }

        Ok(())
    }
}
