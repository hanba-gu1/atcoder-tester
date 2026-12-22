use std::{
    env::consts::EXE_SUFFIX,
    fs::File,
    io::{self, BufReader},
    num::NonZeroUsize,
    path::{Path, PathBuf},
    process::{self, Output, Stdio},
};

use anyhow::{Context as _, Result, anyhow};
use cargo_metadata::{Message, MetadataCommand};
use crossterm::style::Stylize as _;
use futures::{StreamExt as _, TryStreamExt as _, stream};
use hooq::hooq;
use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncRead, AsyncReadExt as _, AsyncWriteExt as _},
    time::{Duration, Instant},
};

use crate::{
    api::{
        config::{Contest, Task},
        display::Window,
    },
    ensure, user_error,
};

#[derive(Debug, Deserialize, Serialize)]
pub struct TestCase {
    pub name: String,
    pub input: String,
    pub output: String,
}

#[hooq(anyhow)]
pub fn get_exec_file_path(root_dir: &Path, contest_data: &Contest, task: &Task) -> Result<PathBuf> {
    let metadata = MetadataCommand::new()
        .current_dir(root_dir)
        .no_deps()
        .exec()?;

    let target_dir = metadata.target_directory.join("debug");
    let target = metadata
        .workspace_packages()
        .into_iter()
        .find(|package| package.name == contest_data.name)?
        .targets
        .iter()
        .find(|target| target.is_bin() && target.name == task.alias)?;

    Ok(target_dir
        .into_std_path_buf()
        .join(format!("{}{}", target.name, EXE_SUFFIX)))
}

#[hooq(anyhow)]
pub fn build_for_test(root_dir: &Path, contest_data: &Contest, task: &Task) -> Result<PathBuf> {
    let mut child = process::Command::new("cargo")
        .args([
            "build",
            "--message-format=json-render-diagnostics",
            "--package",
            &contest_data.name,
            "--bin",
            &task.name,
        ])
        .current_dir(root_dir)
        .stderr(Stdio::inherit())
        .stdout(Stdio::piped())
        .spawn()?;

    let reader = BufReader::new(child.stdout.take()?);
    let exec_file = Message::parse_stream(reader)
        .find_map(|message| match message {
            Ok(Message::CompilerArtifact(artifact)) => Some(artifact),
            _ => None,
        })?
        .executable
        .with_context(|| user_error!("exec file was not found"))?
        .into_std_path_buf();

    let build_status = child.wait()?;
    ensure!(build_status.success(), "failed to build ({build_status})");

    Ok(exec_file)
}

#[hooq(anyhow)]
pub fn get_testcases(contest_dir: &Path, alias: &str) -> Result<Vec<TestCase>> {
    let testcase_file = contest_dir.join(format!("testcases/{alias}.yaml"));
    let testcase_file = File::open(testcase_file)?;
    let testcases: Vec<TestCase> = serde_saphyr::from_reader(testcase_file)?;
    Ok(testcases)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestStatus {
    Ac,
    Wa,
    Re,
    Tle,
}
impl TestStatus {
    pub fn is_ac(&self) -> bool {
        matches!(self, Self::Ac)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct TestResult {
    pub status: TestStatus,
    pub output: Output,
    pub exec_time: Duration,
}

fn is_correct(out: &str, correct: &str) -> bool {
    const DECIMAL_ERROR_MARGIN: f64 = 1e-6;

    if correct.contains('.')
        && let (Ok(out), Ok(correct)) = (out.parse::<f64>(), correct.parse::<f64>())
        && out.is_finite()
        && correct.is_finite()
    {
        let abs_error = (out - correct).abs();
        let rel_error = abs_error / correct.abs();
        abs_error.min(rel_error) < DECIMAL_ERROR_MARGIN
    } else {
        out == correct
    }
}

fn is_correct_all(out: &[u8], correct: &str) -> bool {
    let out_divided: Vec<_> = String::from_utf8_lossy(out)
        .into_owned()
        .split_ascii_whitespace()
        .map(str::to_string)
        .collect();
    let correct_divided: Vec<_> = correct.split_ascii_whitespace().collect();

    out_divided.len() == correct_divided.len()
        && out_divided
            .iter()
            .zip(&correct_divided)
            .all(|(out, correct)| is_correct(out, correct))
}

async fn read_limited<R: AsyncRead + Unpin>(mut r: R, limit: u64) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    (&mut r).take(limit).read_to_end(&mut buf).await?;
    tokio::io::copy(&mut r, &mut tokio::io::sink()).await?;
    Ok(buf)
}

#[hooq(anyhow)]
async fn run_test(
    exec_file: &Path,
    input: &str,
    time_limit: Duration,
) -> Result<(bool, Output, Duration)> {
    let mut child = tokio::process::Command::new(exec_file)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let start_time = Instant::now();

    let read_output_limit = 5_000_000;
    let read_stdout_handle = tokio::spawn(read_limited(child.stdout.take()?, read_output_limit));
    let read_stderr_handle = tokio::spawn(read_limited(child.stderr.take()?, read_output_limit));

    let result = tokio::time::timeout(time_limit, async {
        if let Err(err) = child.stdin.take()?.write_all(input.as_ref()).await
            && err.kind() != io::ErrorKind::BrokenPipe
        {
            Err(anyhow!(err))
        } else {
            child.wait().await.map_err(|err| anyhow!(err))
        }
    })
    .await;
    let exec_time = start_time.elapsed();
    child.kill().await?;

    let is_timeout = match result {
        Ok(Ok(_)) => false,
        Ok(Err(err)) => Err(err)?,
        Err(_) => true,
    };

    let output = Output {
        status: child.wait().await?,
        stdout: read_stdout_handle.await??,
        stderr: read_stderr_handle.await??,
    };

    Ok((is_timeout, output, exec_time))
}

#[hooq(anyhow)]
pub async fn testcase_test(exec_file: &Path, testcase: &TestCase) -> Result<TestResult> {
    let time_limit = Duration::from_secs(6);
    let (is_timeout, output, exec_time) = run_test(exec_file, &testcase.input, time_limit).await?;

    let status = if is_timeout {
        TestStatus::Tle
    } else if !output.status.success() {
        TestStatus::Re
    } else if is_correct_all(&output.stdout, &testcase.output) {
        TestStatus::Ac
    } else {
        TestStatus::Wa
    };

    Ok(TestResult {
        status,
        output,
        exec_time,
    })
}

#[hooq(anyhow)]
pub async fn test_all_testcases(
    exec_file: &Path,
    testcases: &[TestCase],
    parallel_jobs: NonZeroUsize,
) -> Result<Vec<TestResult>> {
    ensure!(!testcases.is_empty(), "empty testcases");

    let test_iter = testcases
        .iter()
        .map(|testcase| testcase_test(exec_file, testcase));
    stream::iter(test_iter)
        .buffered(parallel_jobs.get())
        .try_collect()
        .await
}

pub fn display_test_result(testcase: &TestCase, result: &TestResult) {
    let status_text = match result.status {
        TestStatus::Ac => " AC ".on_green().bold(),
        TestStatus::Wa => " WA ".on_yellow().bold(),
        TestStatus::Re => " RE ".on_yellow().bold(),
        TestStatus::Tle => " TLE ".on_yellow().bold(),
    };

    let width = terminal_size::terminal_size()
        .map(|(w, _)| (w.0 as usize / 2 * 2).saturating_sub(1).min(127))
        .unwrap_or(127);

    eprintln!(
        "{testcase_name}    {status_text}   {exec_time} ms",
        testcase_name = testcase.name,
        exec_time = result.exec_time.as_millis(),
    );
    let stdin_window = Window::new("Standard Input", &testcase.input);
    let max_lines = 50;
    if result.output.stderr.is_empty() {
        stdin_window.print(width, max_lines);
    } else {
        let stderr_window = Window::new(
            "Standard Error",
            String::from_utf8_lossy(&result.output.stderr),
        );
        Window::horizontal_print(&[stdin_window, stderr_window], width, max_lines);
    }
    let expected_window = Window::new("Expected Output", &testcase.output);
    let stdout_window = Window::new(
        "Standard Output",
        String::from_utf8_lossy(&result.output.stdout),
    );
    Window::horizontal_print(&[expected_window, stdout_window], width, max_lines);
}

pub fn display_all_test_results(samples: &[TestCase], results: &[TestResult]) {
    for (testcase, result) in samples.iter().zip(results) {
        display_test_result(testcase, result);
    }
}

#[cfg(test)]
mod test {
    use super::is_correct;

    #[test]
    fn sample_correct_test() {
        let correct_pairs = [
            ("0", "0"),
            ("250", "250"),
            ("-300", "-300"),
            ("0.000001", "0.0000019"),
            ("-0.0000004", "0.0000004"),
            (
                "1000000000000000000000000000000000000000",
                "1000000000000000000000000000000000000000",
            ),
            ("10000005.0", "10000000.0"),
            ("ABC", "ABC"),
            ("inf", "inf"),
            ("-inf", "-inf"),
            ("NaN", "NaN"),
            ("!a^X++*];oewf^3", "!a^X++*];oewf^3"),
        ];
        for p in correct_pairs {
            assert!(is_correct(p.0, p.1), "{p:?}");
        }
    }
    #[test]
    fn sample_incorrect_test() {
        let incorrect_pairs = [
            ("0", "1"),
            ("250", "249"),
            ("-301", "-300"),
            ("0.000001", "0.000002"),
            ("-0.0000005", "0.0000005"),
            (
                "1000000000000000000000000000000000000000",
                "1000000000000000000000000000000000000001",
            ),
            ("10000010.0", "10000000.0"),
            ("ABC", "ABD"),
            ("inf", "-inf"),
            ("-inf", "inf"),
            ("NaN", "0.1"),
            ("0.1", "NaN"),
            ("!a^X+++];oewf^3", "!a^X++*];oewf^3"),
        ];
        for p in incorrect_pairs {
            assert!(!is_correct(p.0, p.1), "{p:?}");
        }
    }
}
