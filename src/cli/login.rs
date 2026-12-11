use anyhow::Result;
use dialoguer::Password;
use hooq::hooq;

use crate::api::http::set_session_token;

#[hooq(anyhow)]
pub fn login() -> Result<()> {
    let session_token = Password::new()
        .with_prompt("Enter your REVEL_SESSION cookie")
        .interact()?;

    set_session_token(&session_token)?;

    Ok(())
}
