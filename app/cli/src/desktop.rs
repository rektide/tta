//! Local CLI routing: explicit tmux targeting bypasses the desktop shortcut.
use anyhow::Result;
use std::{env, os::unix::process::ExitStatusExt, process::ExitCode};
use tta_command::Handoff;
use tta_window::{WindowBackend, unique_match};
use tta_window_umbriel::{Error, Umbriel};

use crate::Args;

pub(super) fn try_focus(args: &Args) -> Result<Option<ExitCode>> {
    let selector = args.argument.as_deref().unwrap_or_default();
    let set = |name| env::var_os(name).is_some_and(|v| !v.is_empty());
    if args.focus_window == Some(false)
        || selector.is_empty()
        || selector.starts_with('@') && selector.contains('/')
        || args.group.is_some()
        || args.socket_name.is_some()
        || args.socket_path.is_some()
        || set("TTA_SOCKET_NAME")
        || set("TTA_SOCKET_PATH")
    {
        return Ok(None);
    }
    let Some(mut backend) = Umbriel::detect() else { return Ok(None) };
    let windows = match backend.windows() {
        Ok(windows) => windows,
        Err(error) => {
            tracing::info!(event = "window.lookup.unavailable", %error);
            return Ok(None);
        }
    };
    let Some(window) = unique_match(&windows, selector) else {
        return Ok(None);
    };
    tracing::info!(event = "window.selected", id = %window.handle.as_str());
    if args.print_shell {
        println!(
            "{}",
            window
                .handle
                .focus_plan()?
                .shell(if args.exec_shell { Handoff::Exec } else { Handoff::Run })?
        );
    } else {
        match backend.activate(&window.handle) {
            Ok(()) => (),
            Err(Error::Focus(status)) => {
                return Ok(Some(ExitCode::from(
                    status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0)) as u8,
                )));
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(Some(ExitCode::SUCCESS))
}
