use std::{
    fs::File,
    io,
    path::Path,
    process::{self, Output, Stdio},
};

use anyhow::{Context as _, Result, anyhow};
use crossterm::style::Stylize as _;
use futures::future::try_join_all;
use hooq::hooq;
use serde::Deserialize;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt as _},
    time::{Duration, Instant},
};

use crate::{
    api::{
        config::{Contest, Task},
        display::Window,
    }, ensure, fail,
};

#[derive(Debug, Deserialize)]
pub struct TestCase {
    pub name: String,
    pub input: String,
    pub output: String,
}

#[hooq(anyhow)]
pub fn build_for_test(root_dir: &Path, contest_data: &Contest, task: &Task) -> Result<()> {
    let build_output = process::Command::new("cargo")
        .args([
            "build",
            "--package",
            &contest_data.name,
            "--bin",
            &task.name,
        ])
        .current_dir(root_dir)
        .stderr(Stdio::inherit())
        .output()?;
    ensure!(build_output.status.success(), "failed to build");
    Ok(())
}

#[hooq(anyhow)]
pub fn get_testcases(contest_dir: &Path, alias: &str) -> Result<Vec<TestCase>> {
    let testcase_file = contest_dir.join(format!("testcases/{alias}.yaml"));
    let testcase_file = File::open(testcase_file)?;
    let testcases: Vec<TestCase> = serde_yaml::from_reader(testcase_file)?;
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
    const DICIMAL_ERROR_MARGIN: f64 = 1e-6;

    if correct.contains('.')
        && let (Ok(out), Ok(correct)) = (out.parse::<f64>(), correct.parse::<f64>())
        && out.is_finite()
        && correct.is_finite()
    {
        let abs_error = (out - correct).abs();
        let rel_error = abs_error / correct.abs();
        abs_error.min(rel_error) < DICIMAL_ERROR_MARGIN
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

    let mut child_stdout = child.stdout.take()?;
    let mut child_stderr = child.stderr.take()?;

    let read_stdout_handle = tokio::spawn(async move {
        let mut buf = Vec::new();
        loop {
            match child_stdout.read(&mut buf).await {
                Ok(0) => return Ok(buf),
                Ok(1_000_000_000..) => fail!("stdout buffer overflowed"),
                Err(err) => return Err(err),
                _ => (),
            }
        }
    });
    let read_stderr_handle = tokio::spawn(async move {
        let mut buf = Vec::new();
        loop {
            match child_stderr.read(&mut buf).await {
                Ok(0) => return Ok(buf),
                Ok(1_000_000_000..) => fail!("stderr buffer overflowed"),
                Err(err) => return Err(err),
                _ => (),
            }
        }
    });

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
pub async fn testcase_test(
    root_dir: &Path,
    task: &Task,
    testcase: &TestCase,
) -> Result<TestResult> {
    let exec_file = task.debug_exec_file_path(root_dir);

    let time_limit = Duration::from_secs(6);
    let (is_timeout, output, exec_time) = run_test(&exec_file, &testcase.input, time_limit).await?;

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
    root_dir: &Path,
    task: &Task,
    testcases: &[TestCase],
) -> Result<Vec<TestResult>> {
    try_join_all(
        testcases
            .iter()
            .map(|testcase| testcase_test(root_dir, task, testcase)),
    )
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
    if result.output.stderr.is_empty() {
        stdin_window.print(width);
    } else {
        let stderr_window = Window::new(
            "Standard Error",
            String::from_utf8_lossy(&result.output.stderr),
        );
        Window::horizontal_print(&[stdin_window, stderr_window], width);
    }
    let expected_window = Window::new("Expected Output", &testcase.output);
    let stdout_window = Window::new(
        "Standard Output",
        String::from_utf8_lossy(&result.output.stdout),
    );
    Window::horizontal_print(&[expected_window, stdout_window], width);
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
