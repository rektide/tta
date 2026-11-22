#![cfg(feature = "umbriel-cli")]

use std::{fs, os::unix::fs::PermissionsExt, process::Command};

mod common;

const WINDOWS: &str =
    r#"[{"id":"a","title":"atlas-tools","app_id":"kitty","active":false},{"id":"b","title":"atlas - editor","app_id":"kitty","active":false}]"#;

fn fixture() -> (tempfile::TempDir, Command) {
    let temp = common::scratch_dir("tta-umbriel-");
    let path = temp.path();
    fs::create_dir_all(path.join("src/atlas")).unwrap();
    let script = path.join("umbriel");
    fs::write(
        &script,
        r#"#!/bin/sh
case "$1:$2:$#" in
  windows:--json:2) echo query >> calls; printf '%s' "$WINDOWS";;
  msg:window-focus:3) echo "focus $3" >> calls; exit "${FOCUS_STATUS:-0}";;
  *) exit 9;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(script, fs::Permissions::from_mode(0o700)).unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_tta"));
    cmd.env_clear()
        .current_dir(path)
        .env("HOME", path)
        .env("TMUX_TMPDIR", path)
        .env("UMBRIEL_SOCKET", path.join("wm"))
        .env("PATH", format!("{}:/usr/bin:/bin", path.display()))
        .env("WINDOWS", WINDOWS);
    (temp, cmd)
}

#[test]
fn opted_in_cli_shortcuts_tmux_and_preserves_action_status() {
    for code in [0, 7] {
        let (temp, mut cmd) = fixture();
        let output = cmd
            .env("TTA_WINDOW_BACKEND", "umbriel-cli")
            .env("FOCUS_STATUS", code.to_string())
            .arg("atla")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code));
        assert_eq!(fs::read_to_string(temp.path().join("calls")).unwrap(), "query\nfocus b\n");
    }
}

#[test]
fn invoking_terminals_command_title_is_never_a_destination() {
    let active = r#"{"id":"self","title":"tta atlas","app_id":"kitty","focused":true,"active":true}"#;
    let elsewhere = r#"{"id":"away","title":"work on atlas","app_id":"kitty","focused":true,"active":false}"#;
    for (windows, expected) in [
        (format!("[{active}]"), "'new-session'"),
        (format!("[{active},{elsewhere}]"), "'window-focus' 'away'"),
    ] {
        let (_temp, mut cmd) = fixture();
        let output = cmd.env("WINDOWS", windows).args(["--print-shell", "atlas"]).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert!(String::from_utf8_lossy(&output.stdout).contains(expected));
    }
}

#[test]
fn export_observes_but_never_focuses() {
    let (temp, mut cmd) = fixture();
    let output = cmd
        .env("TTA_FOCUS_WINDOW", "0")
        .args(["--focus-window", "--print-shell", "--exec-shell", "atlas"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"exec 'umbriel' 'msg' 'window-focus' 'b'\n");
    assert_eq!(fs::read_to_string(temp.path().join("calls")).unwrap(), "query\n");
}

#[test]
fn no_unique_match_or_unavailable_inventory_resumes_tmux() {
    let tied = WINDOWS.replace("atlas-tools", "atlas");
    for inventory in ["[]", "compositor offline", &tied] {
        let (temp, mut cmd) = fixture();
        let output = cmd.env("WINDOWS", inventory).args(["--print-shell", "atlas"]).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert!(String::from_utf8_lossy(&output.stdout).contains("'new-session'"));
        assert_eq!(fs::read_to_string(temp.path().join("calls")).unwrap(), "query\n");
    }
}

#[test]
fn explicit_tmux_entry_and_headless_runs_skip_desktop_lookup() {
    for flag in ["--focus-window=false", "--group", "--socket-path=sock", "headless", "env-off"] {
        let (temp, mut cmd) = fixture();
        match flag {
            "headless" => cmd.env_remove("UMBRIEL_SOCKET"),
            "env-off" => cmd.env("TTA_FOCUS_WINDOW", "false"),
            _ => cmd.arg(flag),
        };
        let output = cmd.args(["--print-shell", "atlas"]).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert!(String::from_utf8_lossy(&output.stdout).contains("'new-session'"));
        assert!(!temp.path().join("calls").exists());
    }
}
