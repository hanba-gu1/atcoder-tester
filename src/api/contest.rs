use std::{borrow::Cow, path::Path, time::Duration};

use anyhow::{Context as _, Result};
use hooq::hooq;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use reqwest::{Client, Url};

use crate::{
    api::{
        config::{CONTEST_DATA_FILE_NAME, Config, Contest, Task},
        http::get_html_with_final_url,
        read_html::get_csrf_token,
    },
    ensure, fail, user_error,
};

pub fn resolve_contest_dir<'a>(
    root_dir: &Path,
    contest_name: Option<&str>,
    current_dir: &'a Path,
) -> Result<Cow<'a, Path>> {
    if let Some(contest_name) = contest_name {
        Ok(root_dir.join(contest_name).into())
    } else {
        let mut ret_dir = current_dir;
        while !ret_dir.join(CONTEST_DATA_FILE_NAME).exists() {
            if let Some(temp) = ret_dir.parent() {
                ret_dir = temp;
            } else {
                fail!(
                    "could not find `{CONTEST_DATA_FILE_NAME}` in `{}` or any parent directory",
                    current_dir.display(),
                )
            }
        }
        Ok(ret_dir.into())
    }
}

#[hooq(anyhow)]
pub fn specify_task<'a>(contest_data: &'a Contest, task_number: &str) -> Result<&'a Task> {
    contest_data
        .tasks
        .iter()
        .find(|task| {
            [task.alias.to_lowercase(), task.name.to_lowercase()]
                .contains(&task_number.to_lowercase())
        })
        .ok_or_else(|| user_error!("task does not exist"))
}

pub async fn submit_code(
    config: &Config,
    client: &Client,
    contest_name: &str,
    task_name: &str,
    source_code: String,
) -> Result<()> {
    let submit_page_url = Url::parse(&format!(
        "https://atcoder.jp/contests/{contest_name}/submit"
    ))?;

    let (submit_page_html, final_url) = get_html_with_final_url(client, submit_page_url.clone())
        .await
        .context("failed to get submit page")?;
    ensure!(final_url.path() != "/login", "not logged in");

    let language_id = &config.submit.language_id;
    let encoded_source_code = utf8_percent_encode(&source_code, NON_ALPHANUMERIC).to_string();
    let csrf_token = get_csrf_token(&submit_page_html).await?;
    let encoded_csrf_token = utf8_percent_encode(&csrf_token, NON_ALPHANUMERIC).to_string();

    let request_body = [
        ("data.TaskScreenName", task_name),
        ("data.LanguageId", language_id),
        ("sourceCode", &encoded_source_code),
        ("csrf_token", &encoded_csrf_token),
    ];

    let request_body = request_body
        .into_iter()
        .map(|(key, value)| format!("{key}={}", value.trim()))
        .collect::<Vec<_>>()
        .join("&");

    tokio::time::sleep(Duration::from_millis(1000)).await;

    let response = client
        .post(submit_page_url)
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(request_body)
        .send()
        .await?
        .error_for_status()
        .context("failed to submit")?;

    ensure!(
        response.url().path() == format!("/contests/{contest_name}/submissions/me"),
        "failed to submit (redirected to {})",
        response.url(),
    );

    Ok(())
}
