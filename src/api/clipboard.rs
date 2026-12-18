use anyhow::Result;

#[cfg(target_os = "linux")]
pub use daemon::clipboard_daemon;

pub fn copy_text(text: &str) -> Result<()> {
    #[cfg(target_os = "linux")]
    daemon::call_clipboard_daemon(text)?;

    #[cfg(not(target_os = "linux"))]
    arboard::Clipboard::new()?.set_text(text)?;

    Ok(())
}

#[cfg(target_os = "linux")]
mod daemon {
    use std::{
        io::{Read, Write},
        os::unix::process::CommandExt,
        process::{Command, Stdio},
    };

    use anyhow::{Context, Result};
    use arboard::{Clipboard, SetExtLinux};

    const CLIPBOARD_DAEMONIZE_ARG: &str = "__daemonize_clipboard";

    pub fn clipboard_daemon() -> Result<bool> {
        if std::env::args()
            .nth(1)
            .is_some_and(|arg| arg == CLIPBOARD_DAEMONIZE_ARG)
        {
            let mut copy_text = String::new();
            std::io::stdin().read_to_string(&mut copy_text)?;

            Clipboard::new()?.set().wait().text(copy_text)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn call_clipboard_daemon(text: &str) -> Result<()> {
        let _ = Clipboard::new()?;

        let mut child = unsafe {
            Command::new(std::env::current_exe()?)
                .arg(CLIPBOARD_DAEMONIZE_ARG)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .current_dir("/")
                .pre_exec(|| {
                    if libc::setsid() == -1 {
                        Err(std::io::Error::last_os_error())
                    } else {
                        Ok(())
                    }
                })
                .spawn()?
        };
        child
            .stdin
            .take()
            .context("failed to open clipboard daemon stdin")?
            .write_all(text.as_bytes())?;

        Ok(())
    }
}
