use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use tempfile::TempDir;

fn tta() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_tta"));
    for key in [
        "TTA_ROOT",
        "TTA_ROOTS",
        "PROJECTS_DIR",
        "TTA_SOCKET_NAME",
        "TTA_SOCKET_PATH",
        "TTA_TMUX",
        "TTA_TMUX_CONFIG",
        "TTA_BACKEND",
        "TTA_WINDOW_BACKEND",
        "TTA_FOCUS_WINDOW",
        "TTA_SCAFFOLD",
        "TTA_CONFIG",
        "TTA_SATELLITE_PREFIX",
        "TTA_TRACE",
        "TTA_TERMINAL",
        "TMUX",
        "TMUX_PANE",
    ] {
        cmd.env_remove(key);
    }
    cmd
}

#[test]
fn inventory_json_reports_projects_with_paths_and_qualified_slots() {
    let temp = TempDir::new().unwrap();
    let root1 = temp.path().join("r1");
    let root2 = temp.path().join("r2");
    fs::create_dir_all(root1.join("alpha")).unwrap();
    fs::create_dir_all(root1.join("shared")).unwrap();
    fs::create_dir_all(root2.join("shared")).unwrap();
    fs::create_dir_all(root2.join("beta")).unwrap();

    let output = tta()
        .env("HOME", temp.path())
        .arg("--root")
        .arg(&root1)
        .arg("--root")
        .arg(&root2)
        .arg("--socket-path")
        .arg(temp.path().join("no-such-tmux.sock"))
        .arg("--no-focus-window")
        .arg("--inventory=json")
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let payload: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(payload["schema_version"], 1);
    assert!(payload["now"].as_i64().unwrap() > 0);
    assert_eq!(payload["health"]["projects"]["ok"], true);
    assert_eq!(payload["health"]["projects"]["complete"], true);

    let projects = payload["projects"].as_array().unwrap();
    let selectors: Vec<&str> = projects.iter().map(|p| p["selector"].as_str().unwrap()).collect();
    assert!(selectors.contains(&"alpha"));
    assert!(selectors.contains(&"beta"));
    assert!(selectors.contains(&"@1/shared"));
    assert!(selectors.contains(&"@2/shared"));

    let shared1 = projects.iter().find(|p| p["selector"] == "@1/shared").unwrap();
    assert_eq!(shared1["root_slot"], 1);
    assert_eq!(shared1["name"], "shared");
    assert_eq!(shared1["path"], fs::canonicalize(root1.join("shared")).unwrap().to_str().unwrap());
}

#[test]
fn inventory_table_prints_tmuxlsd_header() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("src");
    fs::create_dir_all(&root).unwrap();

    let output = tta()
        .env("HOME", temp.path())
        .arg("--root")
        .arg(&root)
        .arg("--socket-path")
        .arg(temp.path().join("no-such-tmux.sock"))
        .arg("--no-focus-window")
        .arg("--inventory")
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let header = stdout.lines().next().unwrap();
    assert!(header.contains("name"));
    assert!(header.contains("wins"));
    assert!(header.contains("activity_rel"));
    assert!(header.contains("det"));
}

#[test]
fn new_terminal_wraps_tta_in_user_shell_with_literal_selector() {
    let temp = TempDir::new().unwrap();
    let capture = temp.path().join("captured-argv.txt");
    let fake_term = temp.path().join("fake-terminal");
    fs::write(
        &fake_term,
        format!(
            "#!/bin/sh\nfor arg in \"$@\"; do printf '%s\\n' \"$arg\"; done > '{}'\n",
            capture.display()
        ),
    )
    .unwrap();
    let mut perms = fs::metadata(&fake_term).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&fake_term, perms).unwrap();

    let output = tta()
        .env("HOME", temp.path())
        .env("SHELL", "/bin/zsh")
        .arg("--new-terminal")
        .arg("--terminal-program")
        .arg(&fake_term)
        .arg("--no-focus-window")
        .arg("--no-scaffold")
        .arg("--root")
        .arg(temp.path())
        .arg("--")
        .arg("--dash 'quoted' project")
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));

    // Wait briefly for the detached fake terminal script to finish writing.
    for _ in 0..50 {
        if capture.exists() && fs::metadata(&capture).unwrap().len() > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }

    let recorded = fs::read_to_string(&capture).unwrap();
    let lines: Vec<&str> = recorded.lines().collect();
    assert_eq!(lines[0], "/bin/zsh");
    assert_eq!(lines[1], "-i");
    assert_eq!(lines[2], "-c");
    assert_eq!(lines[4], "_");
    assert!(lines.contains(&"--no-focus-window"));
    assert!(lines.contains(&"--scaffold=false"));
    assert!(!lines.contains(&"--new-terminal"));
    assert_eq!(lines.last().copied(), Some("--dash 'quoted' project"));
}
