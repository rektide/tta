//! Local CLI routing: explicit tmux targeting bypasses the desktop shortcut.
use anyhow::Result;
use clap::ValueEnum;
use std::{env, process::ExitCode};

use crate::Args;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub(super) enum Backend {
    #[default]
    Auto,
    #[cfg(feature = "umbriel-native")]
    Umbriel,
    #[cfg(feature = "niri")]
    Niri,
    #[cfg(feature = "umbriel-cli")]
    UmbrielCli,
    #[cfg(feature = "wayland")]
    Wayland,
}

#[cfg(any(feature = "niri", feature = "umbriel-native", feature = "umbriel-cli", feature = "wayland"))]
impl Backend {
    fn kind(self) -> Option<winstate::discovery::BackendKind> {
        use winstate::discovery::BackendKind;
        match self {
            #[cfg(feature = "umbriel-native")]
            Self::Umbriel => Some(BackendKind::Umbriel),
            #[cfg(feature = "niri")]
            Self::Niri => Some(BackendKind::Niri),
            #[cfg(feature = "umbriel-cli")]
            Self::UmbrielCli => Some(BackendKind::UmbrielCli),
            #[cfg(feature = "wayland")]
            Self::Wayland => Some(BackendKind::Wayland),
            Self::Auto => None,
        }
    }
}

fn set(name: &str) -> bool {
    env::var_os(name).is_some_and(|v| !v.is_empty())
}

pub(super) fn eligible(args: &Args) -> bool {
    let selector = args.argument.as_deref().unwrap_or_default();
    !(args.focus_window == Some(false)
        || selector.is_empty()
        || selector.starts_with('@') && selector.contains('/')
        || std::path::Path::new(selector).is_absolute()
        || args.group.is_some()
        || args.socket_name.is_some()
        || args.socket_path.is_some()
        || set("TTA_SOCKET_NAME")
        || set("TTA_SOCKET_PATH"))
}

#[derive(Clone, Debug, serde::Serialize)]
pub(super) struct ListedWindow {
    pub backend: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub socket: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub title: String,
    pub short_title: String,
    pub app_id: String,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub(super) struct WindowListing {
    pub ok: bool,
    pub backend: Option<String>,
    pub error: Option<String>,
    pub windows: Vec<ListedWindow>,
}

fn short_title(title: &str) -> String {
    title.split_once(" - ").map_or(title, |(short, _)| short).to_owned()
}

#[cfg(not(any(feature = "niri", feature = "umbriel-native", feature = "umbriel-cli", feature = "wayland")))]
pub(super) fn try_focus(_: &Args) -> Result<Option<ExitCode>> {
    Ok(None)
}

#[cfg(not(any(feature = "niri", feature = "umbriel-native", feature = "umbriel-cli", feature = "wayland")))]
pub(super) fn list_windows(_: &Args) -> WindowListing {
    WindowListing {
        ok: false,
        backend: None,
        error: Some("no desktop window backends compiled".into()),
        windows: Vec::new(),
    }
}

#[cfg(any(feature = "niri", feature = "umbriel-native", feature = "umbriel-cli", feature = "wayland"))]
pub(super) fn list_windows(args: &Args) -> WindowListing {
    let choice = args.window_backend.unwrap_or_default();
    let mut last_error: Option<String> = None;
    let mut probe = |kind: winstate::discovery::BackendKind| match kind.probe() {
        Ok(found) => Some(found),
        Err(error) => {
            last_error = Some(error.to_string());
            tracing::info!(event = "window.lookup.unavailable", backend = ?kind, %error);
            None
        }
    };
    let found = match choice.kind() {
        Some(kind) => probe(kind),
        None => winstate::discovery::candidates()
            .filter(|kind| Backend::value_variants().iter().any(|option| option.kind() == Some(*kind)))
            .find_map(probe),
    };
    match found {
        Some(found) => implementations::collect(found),
        None => WindowListing {
            ok: false,
            backend: None,
            error: last_error.or_else(|| Some("no desktop window backend available".into())),
            windows: Vec::new(),
        },
    }
}

#[cfg(any(feature = "niri", feature = "umbriel-native", feature = "umbriel-cli", feature = "wayland"))]
pub(super) fn try_focus(args: &Args) -> Result<Option<ExitCode>> {
    if !eligible(args) {
        return Ok(None);
    }
    let selector = args.argument.as_deref().expect("eligible entry has a selector");
    let choice = args.window_backend.unwrap_or_default();
    let probe = |kind: winstate::discovery::BackendKind| match kind.probe() {
        Ok(found) => Some(found),
        Err(error) => {
            tracing::info!(event = "window.lookup.unavailable", backend = ?kind, %error);
            None
        }
    };
    let found = match choice.kind() {
        Some(kind) => probe(kind),
        None => winstate::discovery::candidates()
            .filter(|kind| Backend::value_variants().iter().any(|option| option.kind() == Some(*kind)))
            .find_map(probe),
    };
    match found {
        Some(found) => implementations::select(found, args, selector),
        None => Ok(None),
    }
}

#[cfg(any(feature = "niri", feature = "umbriel-native", feature = "umbriel-cli", feature = "wayland"))]
#[path = "desktop_match.rs"]
mod matching;

#[cfg(any(feature = "niri", feature = "umbriel-native", feature = "umbriel-cli", feature = "wayland"))]
mod implementations {
    use super::matching::unique_match;
    use super::*;
    use tta_command::{Expression, Handoff};
    use winstate::WindowBackend;
    use winstate::discovery::{Detected, Inventory};

    pub(super) fn collect(found: Detected) -> WindowListing {
        match found {
            #[cfg(feature = "umbriel-native")]
            Detected::Umbriel(Inventory { windows, backend }) => {
                let socket = std::path::absolute(backend.socket_path())
                    .ok()
                    .and_then(|path| path.to_str().map(str::to_owned));
                WindowListing {
                    ok: true,
                    backend: Some("umbriel".into()),
                    error: None,
                    windows: windows
                        .into_iter()
                        .map(|win| ListedWindow {
                            backend: "umbriel".into(),
                            socket: socket.clone(),
                            id: Some(win.handle.as_str().to_owned()),
                            short_title: short_title(&win.title),
                            title: win.title,
                            app_id: win.app_id,
                            active: win.active,
                        })
                        .collect(),
                }
            }
            #[cfg(feature = "niri")]
            Detected::Niri(Inventory { windows, backend }) => {
                let socket = std::path::absolute(backend.socket_path())
                    .ok()
                    .and_then(|path| path.to_str().map(str::to_owned));
                WindowListing {
                    ok: true,
                    backend: Some("niri".into()),
                    error: None,
                    windows: windows
                        .into_iter()
                        .map(|win| ListedWindow {
                            backend: "niri".into(),
                            socket: socket.clone(),
                            id: Some(win.handle.to_string()),
                            short_title: short_title(&win.title),
                            title: win.title,
                            app_id: win.app_id,
                            active: win.active,
                        })
                        .collect(),
                }
            }
            #[cfg(feature = "umbriel-cli")]
            Detected::UmbrielCli(Inventory { windows, .. }) => WindowListing {
                ok: true,
                backend: Some("umbriel-cli".into()),
                error: None,
                windows: windows
                    .into_iter()
                    .map(|win| ListedWindow {
                        backend: "umbriel-cli".into(),
                        socket: None,
                        id: None,
                        short_title: short_title(&win.title),
                        title: win.title,
                        app_id: win.app_id,
                        active: win.active,
                    })
                    .collect(),
            },
            #[cfg(feature = "wayland")]
            Detected::Wayland(Inventory { windows, .. }) => WindowListing {
                ok: true,
                backend: Some("wayland".into()),
                error: None,
                windows: windows
                    .into_iter()
                    .map(|win| ListedWindow {
                        backend: "wayland".into(),
                        socket: None,
                        id: None,
                        short_title: short_title(&win.title),
                        title: win.title,
                        app_id: win.app_id,
                        active: win.active,
                    })
                    .collect(),
            },
            #[allow(unreachable_patterns)]
            _ => unreachable!("discovery only probes backends enabled in this CLI"),
        }
    }

    pub(super) fn select(found: Detected, args: &Args, selector: &str) -> Result<Option<ExitCode>> {
        match found {
            #[cfg(feature = "umbriel-native")]
            Detected::Umbriel(inventory) => attempt(
                Backend::Umbriel,
                args,
                selector,
                inventory,
                |backend, id| super::native::plan(Backend::Umbriel, backend.socket_path(), id.as_str()),
                native_status,
            ),
            #[cfg(feature = "niri")]
            Detected::Niri(inventory) => attempt(
                Backend::Niri,
                args,
                selector,
                inventory,
                |backend, id| super::native::plan(Backend::Niri, backend.socket_path(), id.to_string()),
                native_status,
            ),
            #[cfg(feature = "umbriel-cli")]
            Detected::UmbrielCli(inventory) => attempt(
                Backend::UmbrielCli,
                args,
                selector,
                inventory,
                |_, id| {
                    use tta_command::{Command, Word};
                    Ok(Command::builder()
                        .program(Word::new(winstate::umbriel_cli::PROGRAM)?)
                        .args(id.focus_args().into_iter().map(Word::new).collect::<Result<_, _>>()?)
                        .build()
                        .into())
                },
                cli_status,
            ),
            #[cfg(feature = "wayland")]
            Detected::Wayland(inventory) => attempt(
                Backend::Wayland,
                args,
                selector,
                inventory,
                |_, _| anyhow::bail!("cannot export a live Wayland window handle; run tta directly to focus it or use --focus-window=false for a tmux plan"),
                native_status,
            ),
            #[allow(unreachable_patterns)]
            _ => unreachable!("discovery only probes backends enabled in this CLI"),
        }
    }

    fn attempt<B: WindowBackend>(
        choice: Backend,
        args: &Args,
        selector: &str,
        Inventory { windows, mut backend }: Inventory<B>,
        plan: impl FnOnce(&B, &B::Handle) -> Result<Expression>,
        status: impl FnOnce(Result<(), B::Error>) -> Result<ExitCode>,
    ) -> Result<Option<ExitCode>>
    where
        B::Handle: std::fmt::Debug,
        B::Error: std::fmt::Display,
    {
        let Some(window) = unique_match(&windows, selector) else {
            return Ok(None);
        };
        tracing::info!(event = "window.selected", backend = ?choice, id = ?window.handle);
        // A selected window terminates routing, even if rendering fails or an
        // activation is rejected, times out, or loses its acknowledgment.
        let result = if args.print_shell {
            let handoff = if args.exec_shell { Handoff::Exec } else { Handoff::Run };
            println!("{}", plan(&backend, &window.handle)?.shell(handoff)?);
            ExitCode::SUCCESS
        } else {
            status(backend.activate(&window.handle))?
        };
        Ok(Some(result))
    }

    #[cfg(any(feature = "niri", feature = "umbriel-native", feature = "wayland"))]
    fn native_status(result: Result<(), impl Into<anyhow::Error>>) -> Result<ExitCode> {
        result.map(|()| ExitCode::SUCCESS).map_err(Into::into)
    }

    #[cfg(feature = "umbriel-cli")]
    fn cli_status(result: Result<(), winstate::umbriel_cli::Error>) -> Result<ExitCode> {
        use std::os::unix::process::ExitStatusExt;
        use winstate::umbriel_cli::Error;
        match result {
            Ok(()) => Ok(ExitCode::SUCCESS),
            Err(Error::Focus(status)) => Ok(ExitCode::from(status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0)) as u8)),
            Err(error) => Err(error.into()),
        }
    }
}

#[cfg(any(feature = "niri", feature = "umbriel-native"))]
pub(super) mod native {
    use super::*;
    use clap::Parser;
    use std::{
        ffi::OsString,
        path::{Path, PathBuf},
    };
    use tta_command::{Expression, Word};
    use winstate::WindowBackend;

    const ACTION: &str = "--internal-window-focus";
    const PUBLIC_ACTION: &str = "--focus-window-id";

    pub(super) fn plan(choice: Backend, socket: &Path, id: impl Into<OsString>) -> Result<Expression> {
        let socket = std::path::absolute(socket)?;
        let name = choice.to_possible_value().expect("backend has a name");
        Ok(tta_command::Command::builder()
            .program(Word::new(env::current_exe()?)?)
            .args(vec![
                Word::new(ACTION)?,
                Word::new(name.get_name())?,
                Word::new("--")?,
                Word::new(socket.into_os_string())?,
                Word::new(id)?,
            ])
            .build()
            .into())
    }

    #[derive(Parser)]
    #[command(name = "tta --focus-window-id")]
    struct Focus {
        #[arg(value_enum)]
        backend: Backend,
        socket: PathBuf,
        id: String,
    }

    /// Direct window activation carrying an exact backend, socket and ID. Has
    /// no lookup, environment configuration, or alternate mutation path.
    /// Accepts both `--focus-window-id` and the legacy `--internal-window-focus`
    /// emitted by exported `--print-shell` plans.
    pub(crate) fn run_plan() -> Option<Result<ExitCode>> {
        let mut argv = env::args_os().skip(1);
        let first = argv.next()?;
        (first.as_os_str() == PUBLIC_ACTION || first.as_os_str() == ACTION)
            .then(|| apply(Focus::parse_from(std::iter::once(first).chain(argv))))
    }

    fn apply(focus: Focus) -> Result<ExitCode> {
        match focus.backend {
            #[cfg(feature = "niri")]
            Backend::Niri => winstate::niri::Niri::new(focus.socket)?.activate(&focus.id.parse()?)?,
            #[cfg(feature = "umbriel-native")]
            Backend::Umbriel => winstate::umbriel::Umbriel::new(focus.socket)?.activate(&winstate::umbriel::WindowId::new(focus.id)?)?,
            _ => anyhow::bail!("not a native window backend"),
        }
        Ok(ExitCode::SUCCESS)
    }
}
