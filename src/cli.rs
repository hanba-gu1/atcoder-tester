mod add;
mod clip;
mod init;
mod login;
mod open;
mod submit;
mod test;

use anyhow::Result;
use hooq::hooq;

use add::Add;
use clip::{Clip, DemonizeClipboard};
use init::Init;
use login::login;
use open::Open;
use submit::Submit;
use test::Test;

#[derive(Debug, clap::Parser)]
pub struct Cli {
    #[clap(subcommand)]
    pub subcommand: SubCommands,
}

#[derive(Debug, clap::Subcommand)]
pub enum SubCommands {
    /// Enter your session token to login
    #[clap(alias = "l")]
    Login,
    /// Initialize directory
    #[clap(alias = "i")]
    Init(Init),
    /// Add contest and download sample test case
    #[clap(alias = "a")]
    Add(Add),
    /// Test testcase
    #[clap(alias = "t")]
    Test(Test),
    /// Submit code
    #[clap(alias = "s")]
    Submit(Submit),
    /// Copy to clipboard
    #[clap(alias = "c")]
    Clip(Clip),
    /// Open source code
    #[clap(alias = "o")]
    Open(Open),

    #[cfg(target_os = "linux")]
    #[command(name = "__demonize_clipboard")]
    #[clap(hide = true)]
    DemonizeClipboard(DemonizeClipboard),
}

#[hooq(anyhow)]
impl SubCommands {
    pub async fn exec(self) -> Result<()> {
        use SubCommands::*;

        match self {
            Login => login()?,
            Init(init) => init.init()?,
            Add(add) => add.add().await?,
            Test(test) => test.test().await?,
            Submit(submit) => submit.submit().await?,
            Clip(clip) => clip.clip().await?,
            Open(open) => open.open()?,

            #[cfg(target_os = "linux")]
            DemonizeClipboard(demonize) => demonize.copy_and_wait()?,
        }

        Ok(())
    }
}
