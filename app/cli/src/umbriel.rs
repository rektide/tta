//! Optional local desktop shortcut, before starting a tmux entry attempt.
use std::{env, process::Command, time::Duration};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use tta_command::{Expression, Word};
use tta_runner::capture::{self, Limits};

use crate::Args;

#[derive(Deserialize)]
struct Window {
    id: String,
    title: String,
    app_id: String,
    active: bool,
}

fn inventory() -> Result<Vec<Window>> {
    let limits = Limits {
        timeout: Duration::from_millis(750),
        per_stream: 1024 * 1024,
        ..Limits::default()
    };
    let output = capture::run(Command::new("umbriel").args(["windows", "--json"]), limits)?;
    ensure!(
        output.success(),
        "Umbriel inventory unavailable ({:?}, {:?})",
        output.status,
        output.stop
    );
    serde_json::from_slice(&output.stdout).context("invalid Umbriel window inventory")
}

fn unique_match<'a>(windows: &'a [Window], selector: &str) -> Option<&'a Window> {
    // A tmux terminal commonly advertises "session - current window".
    // Rank the session itself, rather than letting a long current title penalize it.
    let mut candidates: Vec<_> = windows
        .iter()
        // Shell integration may title the invoking terminal "tta <selector>".
        // `active` is global; `focused` also marks windows on inactive workspaces.
        .filter(|window| !window.active)
        .filter_map(|window| {
            let name = window.title.split_once(" - ").map_or(window.title.as_str(), |(name, _)| name);
            let rank = [name, &window.title, &window.app_id]
                .into_iter()
                .filter(|field| field.contains(selector))
                .map(|field| field.chars().count())
                .min()?;
            Some((rank, window))
        })
        .collect();
    candidates.sort_unstable_by_key(|(rank, _)| *rank);
    match candidates.as_slice() {
        [(rank, _), (next, _), ..] if rank == next => None,
        [(_, window), ..] if !window.id.is_empty() => Some(window),
        _ => None,
    }
}

fn env_set(name: &str) -> bool {
    env::var_os(name).is_some_and(|v| !v.is_empty())
}

pub(super) fn focus_plan(args: &Args) -> Result<Option<Expression>> {
    let selector = args.argument.as_deref().unwrap_or_default();
    if args.focus_window == Some(false)
        || selector.is_empty()
        || selector.starts_with('@') && selector.contains('/')
        || args.group.is_some()
        || args.socket_name.is_some()
        || args.socket_path.is_some()
        || env_set("TTA_SOCKET_NAME")
        || env_set("TTA_SOCKET_PATH")
    {
        return Ok(None);
    }
    let umbriel_desktop = env_set("WAYLAND_DISPLAY")
        && env::var("XDG_CURRENT_DESKTOP").is_ok_and(|v| v.split(':').any(|d| d.eq_ignore_ascii_case("umbriel")));
    if !env_set("UMBRIEL_SOCKET") && !umbriel_desktop {
        return Ok(None);
    }
    let windows = match inventory() {
        Ok(windows) => windows,
        Err(error) => {
            tracing::info!(event = "window.lookup.unavailable", %error);
            return Ok(None);
        }
    };
    let Some(window) = unique_match(&windows, selector) else {
        return Ok(None);
    };
    tracing::info!(event = "window.selected", id = %window.id);
    Ok(Some(
        tta_command::Command::builder()
            .program(Word::new("umbriel")?)
            .args(vec![Word::new("msg")?, Word::new("window-focus")?, Word::new(&window.id)?])
            .build()
            .into(),
    ))
}
