//! Spawn a new terminal emulator running `tta` inside the user's default shell.
//!
//! Desktop window focus (`desktop::try_focus`) runs *before* this path, so
//! `tta --new-terminal <selector>` focuses an existing window directly without
//! opening a terminal and only launches a terminal when tmux entry is needed.
use std::env;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};

use anyhow::{Context, Result};
use clap::ValueEnum;
use tta_command::{Command as CmdExpr, Expression, Handoff, Word};

use crate::Args;

const DEFAULT_TERMINAL_EXEC: &str = "xdg-terminal-exec";
/// Shell wrapper that forwards every positional argument literally to `tta`,
/// closes cleanly on exit 0 (normal tmux detach), and drops into an interactive
/// shell if `tta` fails so diagnostics remain visible.
const SHELL_WRAPPER: &str = "\"$@\" || { s=$?; printf '\\ntta exited (%d)\\n' \"$s\" >&2; exec \"${SHELL:-/bin/sh}\" -i; }";

fn terminal_launcher(args: &Args) -> OsString {
    if let Some(program) = &args.terminal_program {
        return program.clone();
    }
    if let Some(env_term) = env::var_os("TTA_TERMINAL").filter(|v| !v.is_empty()) {
        return env_term;
    }
    if has_executable_on_path(DEFAULT_TERMINAL_EXEC) {
        return OsString::from(DEFAULT_TERMINAL_EXEC);
    }
    if let Some(term) = env::var_os("TERMINAL").filter(|v| !v.is_empty()) {
        return term;
    }
    OsString::from(DEFAULT_TERMINAL_EXEC)
}

fn has_executable_on_path(program: &str) -> bool {
    let Some(paths) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&paths).any(|dir| {
        let candidate = dir.join(program);
        candidate.is_file()
    })
}

fn user_shell() -> OsString {
    env::var_os("SHELL")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| OsString::from("/bin/sh"))
}

/// Reconstruct the inner `tta` invocation to execute inside the new terminal:
/// strips `--new-terminal` / `--terminal-program` / `--print-shell`, forces
/// `--no-focus-window` (desktop focus was already checked), and forwards every
/// selector and startup command literally after `--`.
pub(crate) fn inner_tta_args(args: &Args) -> Vec<OsString> {
    let mut out = Vec::new();
    if let Some(ssh) = &args.ssh {
        out.push("--ssh".into());
        out.push(ssh.into());
        for opt in &args.ssh_option {
            let mut flag = OsString::from("--ssh-option=");
            flag.push(opt);
            out.push(flag);
        }
        if let Some(prog) = &args.ssh_program {
            out.push("--ssh-program".into());
            out.push(prog.clone());
        }
        if let Some(timeout) = args.ssh_probe_timeout {
            out.push("--ssh-probe-timeout".into());
            out.push(timeout.to_string().into());
        }
        if let Some(retention) = args.ssh_probe_retention {
            out.push("--ssh-probe-retention".into());
            out.push(retention.to_string().into());
        }
        if let Some(shell) = &args.target_shell {
            out.push("--target-shell".into());
            out.push(shell.into());
        }
        if let Some(login) = args.target_login {
            out.push(format!("--target-login={login}").into());
        }
        if args.target_interactive {
            out.push("--target-interactive".into());
        }
        if let Some(cwd) = &args.target_cwd {
            out.push("--target-cwd".into());
            out.push(cwd.clone().into_os_string());
        }
        for pair in &args.target_env {
            out.push("--target-env".into());
            out.push(pair.into());
        }
        for name in &args.target_unset {
            out.push("--target-unset".into());
            out.push(name.into());
        }
    }

    for root in &args.root {
        out.push("--root".into());
        out.push(root.clone().into_os_string());
    }
    if let Some(session_name) = &args.session_name {
        out.push("--session-name".into());
        out.push(session_name.into());
    }
    if let Some(window_name) = &args.window_name {
        out.push(format!("--window-name={window_name}").into());
    }
    if let Some(scaffold) = &args.scaffold {
        if scaffold == "default" {
            out.push("--scaffold".into());
        } else {
            out.push(format!("--scaffold={scaffold}").into());
        }
    }
    if let Some(config) = &args.scaffold_config {
        out.push("--scaffold-config".into());
        out.push(config.clone().into_os_string());
    }
    if let Some(group) = args.group {
        out.push(format!("--group={group}").into());
    }
    if let Some(prefix) = &args.satellite_prefix {
        out.push("--satellite-prefix".into());
        out.push(prefix.into());
    }
    if let Some(dir) = &args.dir {
        out.push("--dir".into());
        out.push(dir.clone().into_os_string());
    }
    if let Some(backend) = args.backend
        && let Some(val) = backend.to_possible_value()
    {
        out.push("--backend".into());
        out.push(val.get_name().into());
    }
    if let Some(socket_name) = &args.socket_name {
        out.push("--socket-name".into());
        out.push(socket_name.clone());
    }
    if let Some(socket_path) = &args.socket_path {
        out.push("--socket-path".into());
        out.push(socket_path.clone().into_os_string());
    }
    if let Some(tmux) = &args.tmux {
        out.push("--tmux".into());
        out.push(tmux.clone());
    }
    if let Some(tmux_config) = &args.tmux_config {
        out.push("--tmux-config".into());
        out.push(tmux_config.clone().into_os_string());
    }
    if let Some(trace) = args.trace {
        out.push(format!("--trace={trace}").into());
    }

    // Desktop focus was already evaluated before launching a terminal.
    out.push("--no-focus-window".into());
    out.push("--".into());
    if let Some(argument) = &args.argument {
        out.push(argument.into());
    }
    out.extend(args.command.iter().cloned());
    out
}

pub(crate) fn spawn(args: &Args) -> Result<ExitCode> {
    let terminal = terminal_launcher(args);
    let shell = user_shell();
    let tta_exe: PathBuf = env::current_exe().context("resolve current tta executable")?;

    let mut term_args: Vec<OsString> = vec![
        shell,
        OsString::from("-i"),
        OsString::from("-c"),
        OsString::from(SHELL_WRAPPER),
        OsString::from("_"),
        tta_exe.into_os_string(),
    ];
    term_args.extend(inner_tta_args(args));

    if args.print_shell {
        let expr: Expression = CmdExpr::builder()
            .program(Word::new(terminal)?)
            .args(term_args.into_iter().map(Word::new).collect::<Result<_, _>>()?)
            .build()
            .into();
        let handoff = if args.exec_shell { Handoff::Exec } else { Handoff::Run };
        println!("{}", expr.shell(handoff)?);
        return Ok(ExitCode::SUCCESS);
    }

    let mut command = Command::new(&terminal);
    command
        .args(&term_args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
        .spawn()
        .with_context(|| format!("failed to launch terminal {:?}", terminal))?;
    Ok(ExitCode::SUCCESS)
}
