//! Desktop window backend using Umbriel's `windows --json` and `msg window-focus` CLI.
#![forbid(unsafe_code)]

use serde::Deserialize;
use std::{
    env,
    process::{Command, ExitStatus},
    time::Duration,
};
use tta_capture::{self as capture, Limits};
use tta_command::{Expression, Word};
use tta_window::{Window, WindowBackend};

pub struct Umbriel;

impl Umbriel {
    /// Detect the current desktop without starting a subprocess.
    pub fn detect() -> Option<Self> {
        let set = |name| env::var_os(name).is_some_and(|v| !v.is_empty());
        let desktop = set("WAYLAND_DISPLAY")
            && env::var("XDG_CURRENT_DESKTOP").is_ok_and(|v| v.split(':').any(|d| d.eq_ignore_ascii_case("umbriel")));
        (desktop || set("UMBRIEL_SOCKET")).then_some(Self)
    }
}

const PROGRAM: &str = "umbriel";

#[derive(Debug, Deserialize)]
pub struct WindowId(String);

impl WindowId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn focus_args(&self) -> [&str; 3] {
        ["msg", "window-focus", self.as_str()]
    }

    /// Umbriel IDs can also be handed off to another process on this compositor.
    pub fn focus_plan(&self) -> Result<Expression, tta_command::Error> {
        Ok(tta_command::Command::builder()
            .program(Word::new(PROGRAM)?)
            .args(self.focus_args().into_iter().map(Word::new).collect::<Result<Vec<_>, _>>()?)
            .build()
            .into())
    }
}

#[derive(Deserialize)]
struct Record {
    id: WindowId,
    title: String,
    app_id: String,
    active: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot run umbriel: {0}")]
    Io(#[from] std::io::Error),
    #[error("Umbriel inventory unavailable ({0:?}, {1:?})")]
    Inventory(Option<ExitStatus>, capture::Stop),
    #[error("invalid Umbriel window inventory: {0}")]
    Decode(#[from] serde_json::Error),
    #[error("Umbriel returned an invalid window ID")]
    InvalidId,
    #[error("umbriel window-focus: {0}")]
    Focus(ExitStatus),
}

impl WindowBackend for Umbriel {
    type Handle = WindowId;
    type Error = Error;

    fn windows(&mut self) -> Result<Vec<Window<WindowId>>, Error> {
        let limits = Limits {
            timeout: Duration::from_millis(750),
            per_stream: 1024 * 1024,
            ..Limits::default()
        };
        let out = capture::run(Command::new(PROGRAM).args(["windows", "--json"]), limits)?;
        if !out.success() {
            return Err(Error::Inventory(out.status, out.stop));
        }
        serde_json::from_slice::<Vec<Record>>(&out.stdout)?
            .into_iter()
            .map(|row| {
                if row.id.0.is_empty() || row.id.0.contains('\0') {
                    return Err(Error::InvalidId);
                }
                Ok(Window {
                    handle: row.id,
                    title: row.title,
                    app_id: row.app_id,
                    active: row.active,
                })
            })
            .collect()
    }

    fn activate(&mut self, handle: &WindowId) -> Result<(), Error> {
        let status = Command::new(PROGRAM).args(handle.focus_args()).status()?;
        if !status.success() {
            return Err(Error::Focus(status));
        }
        Ok(())
    }
}
