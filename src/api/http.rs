#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    sync::Arc,
};

use anyhow::{Context, Result};
use dirs::home_dir;
use hooq::hooq;
use reqwest::{Client, IntoUrl, Url, cookie::Jar};
use scraper::Html;

use crate::user_error;

#[hooq(anyhow)]
pub fn set_session_token(session_token: &str) -> Result<()> {
    let actester_dir = home_dir()?.join(".actester");
    let session_token_file_path = actester_dir.join("session_token");
    fs::create_dir_all(&actester_dir)?;
    let mut opts = OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    opts.mode(0o600);
    opts.open(&session_token_file_path)?
        .write_all(session_token.as_bytes())?;

    Ok(())
}

#[hooq(anyhow)]
fn read_session_token() -> Result<Option<String>> {
    let actester_dir = home_dir()?.join(".actester");
    let session_token_file_path = actester_dir.join("session_token");
    let session_token = session_token_file_path
        .exists()
        .then(|| fs::read_to_string(session_token_file_path))
        .transpose()?;

    Ok(session_token)
}

#[hooq(anyhow)]
pub fn build_client() -> Result<Client> {
    let cookies = Arc::new(Jar::default());

    if let Some(cookie) = read_session_token()? {
        let cookie_str = format!("REVEL_SESSION={cookie}");
        cookies.add_cookie_str(&cookie_str, &Url::parse("https://atcoder.jp")?);
    }

    let client = Client::builder().cookie_provider(cookies).build()?;

    Ok(client)
}

#[hooq(anyhow)]
pub async fn get_html(client: &Client, url: impl IntoUrl) -> Result<Html> {
    Ok(get_html_with_final_url(client, url).await?.0)
}

#[hooq(anyhow)]
pub async fn get_html_with_final_url(client: &Client, url: impl IntoUrl) -> Result<(Html, Url)> {
    let response = client
        .get(url)
        .send()
        .await?
        .error_for_status()
        .map_err(|err| user_error!("{err}"))?;

    let final_url = response.url().clone();

    let document = response.text().await?;

    let html = Html::parse_document(&document);

    Ok((html, final_url))
}
