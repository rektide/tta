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
    const AUTO_ORDER: &[Self] = &[
        #[cfg(feature = "umbriel-native")]
        Self::Umbriel,
        #[cfg(feature = "niri")]
        Self::Niri,
        #[cfg(feature = "umbriel-cli")]
        Self::UmbrielCli,
        #[cfg(feature = "wayland")]
        Self::Wayland,
    ];

    fn hinted(self) -> bool {
        match self {
            #[cfg(feature = "umbriel-native")]
            Self::Umbriel => umbriel_hint(),
            #[cfg(feature = "niri")]
            Self::Niri => set(window_activation::niri::SOCKET_PATH_ENV),
            #[cfg(feature = "umbriel-cli")]
            Self::UmbrielCli => umbriel_hint(),
            #[cfg(feature = "wayland")]
            Self::Wayland => set("WAYLAND_DISPLAY"),
            Self::Auto => false,
        }
    }
}

fn set(name: &str) -> bool {
    env::var_os(name).is_some_and(|v| !v.is_empty())
}

#[cfg(any(feature = "umbriel-native", feature = "umbriel-cli"))]
fn umbriel_hint() -> bool {
    set("UMBRIEL_SOCKET")
        || set("XDG_RUNTIME_DIR")
            && set("WAYLAND_DISPLAY")
            && env::var("XDG_CURRENT_DESKTOP").is_ok_and(|value| value.split(':').any(|desktop| desktop.eq_ignore_ascii_case("umbriel")))
}

pub(super) fn eligible(args: &Args) -> bool {
    let selector = args.argument.as_deref().unwrap_or_default();
    !(args.focus_window == Some(false)
        || selector.is_empty()
        || selector.starts_with('@') && selector.contains('/')
        || args.group.is_some()
        || args.socket_name.is_some()
        || args.socket_path.is_some()
        || set("TTA_SOCKET_NAME")
        || set("TTA_SOCKET_PATH"))
}

#[cfg(not(any(feature = "niri", feature = "umbriel-native", feature = "umbriel-cli", feature = "wayland")))]
pub(super) fn try_focus(_: &Args) -> Result<Option<ExitCode>> {
    Ok(None)
}

#[cfg(any(feature = "niri", feature = "umbriel-native", feature = "umbriel-cli", feature = "wayland"))]
pub(super) fn try_focus(args: &Args) -> Result<Option<ExitCode>> {
    if !eligible(args) {
        return Ok(None);
    }
    let selector = args.argument.as_deref().expect("eligible entry has a selector");
    let choice = args.window_backend.unwrap_or_default();
    let candidates = if choice == Backend::Auto {
        Backend::AUTO_ORDER
    } else {
        std::slice::from_ref(&choice)
    };
    for &candidate in candidates {
        if choice == Backend::Auto && !candidate.hinted() {
            continue;
        }
        match implementations::probe(candidate, args, selector)? {
            Probe::Unavailable => continue,
            Probe::Miss => break,
            Probe::Selected(status) => return Ok(Some(status)),
        }
    }
    Ok(None)
}

#[cfg(any(feature = "niri", feature = "umbriel-native", feature = "umbriel-cli", feature = "wayland"))]
enum Probe {
    Unavailable,
    Miss,
    Selected(ExitCode),
}

#[cfg(any(feature = "niri", feature = "umbriel-native", feature = "umbriel-cli", feature = "wayland"))]
#[path = "desktop_match.rs"]
mod matching;

#[cfg(any(feature = "niri", feature = "umbriel-native", feature = "umbriel-cli", feature = "wayland"))]
mod implementations {
    use super::matching::unique_match;
    use super::*;
    use tta_command::{Expression, Handoff};
    use window_activation::WindowBackend;

    pub(super) fn probe(choice: Backend, args: &Args, selector: &str) -> Result<Probe> {
        match choice {
            #[cfg(feature = "umbriel-native")]
            Backend::Umbriel => attempt(
                choice,
                args,
                selector,
                window_activation::umbriel::Umbriel::from_env(),
                |backend, id| super::native::plan(choice, backend.socket_path(), id.as_str()),
                native_status,
            ),
            #[cfg(feature = "niri")]
            Backend::Niri => attempt(
                choice,
                args,
                selector,
                window_activation::niri::Niri::from_env(),
                |backend, id| super::native::plan(choice, backend.socket_path(), id.to_string()),
                native_status,
            ),
            #[cfg(feature = "umbriel-cli")]
            Backend::UmbrielCli => attempt(
                choice,
                args,
                selector,
                Ok(window_activation::umbriel_cli::Umbriel),
                |_, id| {
                    use tta_command::{Command, Word};
                    Ok(Command::builder()
                        .program(Word::new(window_activation::umbriel_cli::PROGRAM)?)
                        .args(id.focus_args().into_iter().map(Word::new).collect::<Result<_, _>>()?)
                        .build()
                        .into())
                },
                cli_status,
            ),
            #[cfg(feature = "wayland")]
            Backend::Wayland => attempt(
                choice,
                args,
                selector,
                window_activation::wayland::Wayland::from_env(),
                |_, _| {
                    anyhow::bail!(
                        "cannot export a live Wayland window handle; run tta directly to focus it or use --focus-window=false for a tmux plan"
                    )
                },
                native_status,
            ),
            Backend::Auto => unreachable!("auto is expanded into concrete candidates"),
        }
    }

    fn attempt<B: WindowBackend>(
        choice: Backend,
        args: &Args,
        selector: &str,
        backend: Result<B, B::Error>,
        plan: impl FnOnce(&B, &B::Handle) -> Result<Expression>,
        status: impl FnOnce(Result<(), B::Error>) -> Result<ExitCode>,
    ) -> Result<Probe>
    where
        B::Handle: std::fmt::Debug,
        B::Error: std::fmt::Display,
    {
        let observed = backend.and_then(|mut backend| Ok((backend.windows()?, backend)));
        let (windows, mut backend) = match observed {
            Ok(observed) => observed,
            Err(error) => {
                tracing::info!(event = "window.lookup.unavailable", backend = ?choice, %error);
                return Ok(Probe::Unavailable);
            }
        };
        let Some(window) = unique_match(&windows, selector) else {
            return Ok(Probe::Miss);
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
        Ok(Probe::Selected(result))
    }

    #[cfg(any(feature = "niri", feature = "umbriel-native", feature = "wayland"))]
    fn native_status(result: Result<(), impl Into<anyhow::Error>>) -> Result<ExitCode> {
        result.map(|()| ExitCode::SUCCESS).map_err(Into::into)
    }

    #[cfg(feature = "umbriel-cli")]
    fn cli_status(result: Result<(), window_activation::umbriel_cli::Error>) -> Result<ExitCode> {
        use std::os::unix::process::ExitStatusExt;
        use window_activation::umbriel_cli::Error;
        match result {
            Ok(()) => Ok(ExitCode::SUCCESS),
            Err(Error::Focus(status)) => Ok(ExitCode::from(
                status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0)) as u8
            )),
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
    use window_activation::WindowBackend;

    const ACTION: &str = "--internal-window-focus";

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
    #[command(name = "tta --internal-window-focus")]
    struct Focus {
        #[arg(value_enum)]
        backend: Backend,
        socket: PathBuf,
        id: String,
    }

    /// Exported plans carry the exact backend, socket and ID. The helper has
    /// no lookup, environment configuration, or alternate mutation path.
    pub(crate) fn run_plan() -> Option<Result<ExitCode>> {
        let mut argv = env::args_os().skip(1);
        (argv.next()?.as_os_str() == ACTION).then(|| apply(Focus::parse_from(std::iter::once(OsString::from(ACTION)).chain(argv))))
    }

    fn apply(focus: Focus) -> Result<ExitCode> {
        match focus.backend {
            #[cfg(feature = "niri")]
            Backend::Niri => window_activation::niri::Niri::new(focus.socket)?.activate(&focus.id.parse()?)?,
            #[cfg(feature = "umbriel-native")]
            Backend::Umbriel => {
                window_activation::umbriel::Umbriel::new(focus.socket)?.activate(&window_activation::umbriel::WindowId::new(focus.id)?)?
            }
            _ => anyhow::bail!("not a native window backend"),
        }
        Ok(ExitCode::SUCCESS)
    }
}
