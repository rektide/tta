//! Local CLI-value collection only. Whole-layer environment precedence,
//! conflict detection and default selection belong to the shared entry
//! context policy; the CLI never pre-expands an environment into arguments.
use std::ffi::OsString;

use anyhow::{Result, anyhow, bail};
use clap::ValueEnum;

use crate::{Args, Backend, desktop};

fn value(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|value| !value.is_empty())
}

pub(crate) fn configure(mut args: Args) -> Result<Args> {
    args.normalize();
    // A transport target is a distinct environment: acquisition limits and
    // tracing stay local; launch defaults come from target facts in policy.
    if args.ssh.is_some() {
        if args.ssh_probe_timeout.is_none()
            && let Some(value) = value("TTA_SSH_PROBE_TIMEOUT")
        {
            args.ssh_probe_timeout = Some(
                value
                    .to_str()
                    .ok_or_else(|| anyhow!("TTA_SSH_PROBE_TIMEOUT must be UTF-8"))?
                    .parse()
                    .map_err(|error| anyhow!("TTA_SSH_PROBE_TIMEOUT must be positive integer milliseconds: {error}"))?,
            );
        }
        if args.ssh_probe_retention.is_none()
            && let Some(value) = value("TTA_SSH_PROBE_RETENTION")
        {
            args.ssh_probe_retention = Some(
                value
                    .to_str()
                    .ok_or_else(|| anyhow!("TTA_SSH_PROBE_RETENTION must be UTF-8"))?
                    .parse()
                    .map_err(|error| anyhow!("TTA_SSH_PROBE_RETENTION must be positive integer bytes: {error}"))?,
            );
        }
        configure_trace(&mut args)?;
        return Ok(args);
    }
    if args.backend.is_none()
        && let Some(value) = value("TTA_BACKEND")
    {
        let text = value.to_str().ok_or_else(|| anyhow!("TTA_BACKEND must be UTF-8"))?;
        args.backend = Some(Backend::from_str(text, false).map_err(|error| anyhow!("TTA_BACKEND: {error}"))?);
    }
    if args.focus_window.is_none() && args.completion_candidates.is_none() {
        args.focus_window = boolean("TTA_FOCUS_WINDOW")?;
    }
    if args.window_backend.is_none()
        && args.completion_candidates.is_none()
        && (desktop::eligible(&args) || args.inventory.is_some())
        && let Some(value) = value("TTA_WINDOW_BACKEND")
    {
        let text = value.to_str().ok_or_else(|| anyhow!("TTA_WINDOW_BACKEND must be UTF-8"))?;
        args.window_backend = Some(desktop::Backend::from_str(text, false).map_err(|error| anyhow!("TTA_WINDOW_BACKEND: {error}"))?);
    }
    configure_trace(&mut args)?;
    Ok(args)
}

fn configure_trace(args: &mut Args) -> Result<()> {
    if args.trace.is_none() {
        args.trace = boolean("TTA_TRACE")?;
    }
    Ok(())
}

fn boolean(name: &str) -> Result<Option<bool>> {
    value(name)
        .map(|value| match value.to_str() {
            Some("true" | "1") => Ok(true),
            Some("false" | "0") => Ok(false),
            _ => bail!("{name} must be true, false, 1, or 0"),
        })
        .transpose()
}
