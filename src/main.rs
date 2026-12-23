mod api;
mod cli;
mod error;

use anyhow::Result;
use clap::Parser;
use cli::Cli;

fn main() -> Result<()> {
    #[cfg(target_os = "linux")]
    if api::clipboard::clipboard_daemon()? {
        return Ok(());
    }

    run()
}

#[tokio::main(flavor = "current_thread")]
async fn run() -> Result<()> {
    let cli = Cli::parse();

    cli.subcommand
        .exec()
        .await
        .map_err(|err| match err.downcast::<error::UserError>() {
            Ok(err) => err.into(),
            Err(err) => err,
        })
}
