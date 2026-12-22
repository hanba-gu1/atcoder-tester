use anyhow::{Context, Result};
use hooq::hooq;

use crate::{
    api::testcase::{
        build_for_test, display_all_test_results, display_test_result, get_exec_file_path,
        get_testcases, test_all_testcases, testcase_test,
    },
    cli::common::{TaskArgs, TestOptions},
    ensure, user_error,
};

#[derive(Debug, clap::Args)]
pub struct Test {
    #[command(flatten)]
    task_args: TaskArgs,
    #[arg(short = 's', long = "sample")]
    sample: Option<usize>,
    #[command(flatten)]
    test_options: TestOptions,
}

#[hooq(anyhow)]
impl Test {
    pub async fn test(&self) -> Result<()> {
        let target = self.task_args.resolve()?;

        if let Some(sample_number) = self.sample {
            let testcase_name = format!("sample{sample_number}");
            let testcase = get_testcases(&target.contest_dir, &target.task.alias)?
                .into_iter()
                .find(|testcase| testcase.name == testcase_name)
                .with_context(|| user_error!("Testcase `{testcase_name}` doesn't exist."))?;

            let exec_file_path = if !self.test_options.no_build {
                build_for_test(&target.root_dir, &target.contest, &target.task)?
            } else {
                get_exec_file_path(&target.root_dir, &target.contest, &target.task)?
            };
            let result = testcase_test(&exec_file_path, &testcase).await?;
            display_test_result(&testcase, &result);
            ensure!(
                result.status.is_ac(),
                "Testcase `{testcase_name}` was not passed"
            );
        } else {
            let testcases = get_testcases(&target.contest_dir, &target.task.alias)?;
            ensure!(!testcases.is_empty(), "No testcase was found.");
            let exec_file_path = if !self.test_options.no_build {
                build_for_test(&target.root_dir, &target.contest, &target.task)?
            } else {
                get_exec_file_path(&target.root_dir, &target.contest, &target.task)?
            };
            let results = test_all_testcases(
                &exec_file_path,
                &testcases,
                self.test_options
                    .jobs
                    .unwrap_or(target.config.test.parallel_jobs),
            )
            .await?;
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
