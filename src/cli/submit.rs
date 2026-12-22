use anyhow::Result;
use dialoguer::{Confirm, theme::ColorfulTheme};
use hooq::hooq;

use crate::{
    api::{
        contest::submit_code,
        expand_files::expand_files,
        http::build_client,
        testcase::{
            build_for_test, display_all_test_results, get_exec_file_path, get_testcases,
            test_all_testcases,
        },
    },
    cli::common::{PreTestOptions, TaskArgs, TestOptions},
    ensure,
};

#[derive(Debug, clap::Args)]
pub struct Submit {
    #[command(flatten)]
    task_args: TaskArgs,
    #[command(flatten)]
    pre_test_options: PreTestOptions,
    #[command(flatten)]
    test_options: TestOptions,
}

#[hooq(anyhow)]
impl Submit {
    pub async fn submit(&self) -> Result<()> {
        let target = self.task_args.resolve()?;

        let client = build_client()?;

        if !self.pre_test_options.no_test
            && (self.pre_test_options.test || target.config.submit.pre_test)
        {
            let testcases = get_testcases(&target.contest_dir, &target.task.alias)?;

            if testcases.is_empty() {
                let proceed = Confirm::with_theme(&ColorfulTheme::default())
                    .with_prompt("No testcase was found. Do you want to submit?")
                    .default(true)
                    .interact()?;
                ensure!(proceed, "Canceled submit.");
            } else {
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
                let all_ac = results.iter().all(|result| result.status.is_ac());
                ensure!(all_ac, "Some testcases were not passed.");
            }
        }

        let code = expand_files(
            &target.task.source_path(&target.contest_dir),
            &target.root_dir.join(&target.config.libs.path),
        )?;
        submit_code(
            &target.config,
            &client,
            &target.contest.name,
            &target.task.name,
            code,
        )
        .await?;
        eprintln!("Submitted!");

        Ok(())
    }
}
