use anyhow::Result;
use hooq::hooq;

use crate::{
    api::{
        clipboard::copy_text,
        expand_files::expand_files,
        testcase::{
            build_for_test, display_all_test_results, get_exec_file_path, get_testcases,
            test_all_testcases,
        },
    },
    cli::common::{PreTestOptions, TaskArgs, TestOptions},
    fail,
};

#[derive(Debug, clap::Args)]
pub struct Clip {
    #[command(flatten)]
    task_args: TaskArgs,
    #[command(flatten)]
    test_options: TestOptions,
    #[command(flatten)]
    pre_test_options: PreTestOptions,
}

#[hooq(anyhow)]
impl Clip {
    pub async fn clip(&self) -> Result<()> {
        let target = self.task_args.resolve()?;

        if !self.pre_test_options.no_test
            && (self.pre_test_options.test || target.config.clip.pre_test)
        {
            let testcases = get_testcases(&target.contest_dir, &target.task.alias)?;

            if !testcases.is_empty() {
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
                if !all_ac {
                    copy_text("")?;
                    fail!("Some testcases were not passed.");
                }
            } else {
                eprintln!("No testcase was found.");
            }
        }

        let result_file = expand_files(
            &target.task.source_path(&target.contest_dir),
            &target.root_dir.join(&target.config.libs.path),
        )?;

        copy_text(&result_file)?;

        eprintln!("Copied!");

        Ok(())
    }
}
