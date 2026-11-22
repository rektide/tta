use std::{
    fs,
    process::{Command, Output},
};

mod common;

fn invocation() -> (tempfile::TempDir, Command) {
    let temp = common::scratch_dir("tta-wm-");
    fs::create_dir_all(temp.path().join("src/atlas")).unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_tta"));
    cmd.env_clear()
        .env("HOME", temp.path())
        .env("TMUX_TMPDIR", temp.path())
        .env("PATH", "/usr/bin:/bin")
        .current_dir(temp.path());
    (temp, cmd)
}

fn printed(output: Output) -> String {
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

fn assert_tmux(output: Output) {
    let plan = printed(output);
    assert!(plan.contains("'new-session'"), "{plan}");
}

#[test]
fn window_backend_choices_reflect_the_build_without_desktop_lookup() {
    let (_temp, mut cmd) = invocation();
    let actual = printed(
        cmd.env("TTA_WINDOW_BACKEND", "invalid-for-entry")
            .args(["--completion-candidates", "window-backends"])
            .output()
            .unwrap(),
    );
    let expected = [
        "auto\n",
        if cfg!(feature = "niri") { "niri\n" } else { "" },
        if cfg!(feature = "umbriel-native") { "umbriel\n" } else { "" },
        if cfg!(feature = "umbriel-cli") { "umbriel-cli\n" } else { "" },
        if cfg!(feature = "wayland") { "wayland\n" } else { "" },
    ]
    .concat();
    assert_eq!(actual, expected);
}

#[test]
fn headless_auto_preserves_tmux_export_and_ignores_disabled_desktop_settings() {
    let (_temp, mut cmd) = invocation();
    assert_tmux(cmd.args(["--print-shell", "atlas"]).output().unwrap());
    let (_temp, mut cmd) = invocation();
    assert_tmux(
        cmd.env("TTA_WINDOW_BACKEND", "invalid-for-entry")
            .args(["--focus-window=false", "--print-shell", "atlas"])
            .output()
            .unwrap(),
    );
    let (_temp, mut cmd) = invocation();
    let output = cmd
        .env("TTA_WINDOW_BACKEND", "invalid-for-entry")
        .args(["--print-shell", "atlas"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("TTA_WINDOW_BACKEND"));
}

#[cfg(any(feature = "niri", feature = "umbriel-native"))]
mod native {
    use super::*;
    use serde_json::{Value, json};
    use std::{
        io::{self, BufRead, BufReader, Read, Write},
        os::unix::net::{UnixListener, UnixStream},
        path::Path,
        thread::{self, JoinHandle},
        time::{Duration, Instant},
    };

    fn listen(path: impl AsRef<Path>) -> UnixListener {
        let listener = UnixListener::bind(path.as_ref()).unwrap();
        listener.set_nonblocking(true).unwrap();
        listener
    }

    fn accept(listener: &UnixListener) -> UnixStream {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match listener.accept() {
                Ok((stream, _)) => return stream,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("expected an IPC connection: {e}"),
            }
        }
    }

    enum Reply {
        Json(Value),
        Raw(Vec<u8>),
        Stall,
    }

    fn serve(listener: &UnixListener, exchanges: Vec<(Value, Reply)>) -> JoinHandle<()> {
        let listener = listener.try_clone().unwrap();
        thread::spawn(move || {
            for (expected, reply) in exchanges {
                let mut stream = accept(&listener);
                stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                stream.set_write_timeout(Some(Duration::from_secs(3))).unwrap();
                let mut request = String::new();
                BufReader::new(&mut stream).read_line(&mut request).unwrap();
                assert!(request.ends_with('\n'));
                assert_eq!(serde_json::from_str::<Value>(&request).unwrap(), expected);
                match reply {
                    Reply::Json(value) => writeln!(stream, "{value}").unwrap(),
                    Reply::Raw(bytes) => stream.write_all(&bytes).unwrap(),
                    Reply::Stall => assert_eq!(stream.read(&mut [0]).unwrap(), 0),
                }
            }
        })
    }

    fn assert_idle(listener: &UnixListener) {
        assert_eq!(listener.accept().unwrap_err().kind(), io::ErrorKind::WouldBlock);
    }

    #[cfg(feature = "umbriel-native")]
    fn umbriel_inventory(id: &str) -> (Value, Reply) {
        (
            json!({"cmd":"windows"}),
            Reply::Json(json!({"ok":[
                {"id":"active", "title":"atlas", "app_id":"kitty", "active":true, "focused":true},
                {"id":id, "title":"atlas - editor", "app_id":"kitty", "active":false, "focused":true},
            ]})),
        )
    }

    #[cfg(feature = "umbriel-native")]
    fn umbriel_focus(id: &str) -> Value {
        json!({"cmd":"action", "action":"window-focus", "window":id})
    }

    #[cfg(feature = "umbriel-native")]
    #[test]
    fn umbriel_auto_resolves_wayland_endpoint_and_uses_global_activation() {
        let (temp, mut cmd) = invocation();
        let listener = listen(temp.path().join("umbriel-wayland-test.sock"));
        let server = serve(
            &listener,
            vec![umbriel_inventory("elsewhere"), (umbriel_focus("elsewhere"), Reply::Json(json!({"ok":null})))],
        );
        let output = cmd
            .env("XDG_RUNTIME_DIR", temp.path())
            .env("WAYLAND_DISPLAY", "wayland-test")
            .env("XDG_CURRENT_DESKTOP", "Other:UmbRiel")
            .env("PATH", temp.path())
            .arg("atlas")
            .output()
            .unwrap();
        server.join().unwrap();
        assert_eq!(printed(output), "");
        assert_idle(&listener);
    }

    #[cfg(feature = "umbriel-native")]
    #[test]
    fn invalid_or_unavailable_umbriel_inventory_falls_back_to_tmux() {
        for reply in [
            Reply::Json(json!({"ok":[
                {"id":"", "title":"atlas", "app_id":"app", "active":false},
            ]})),
            Reply::Raw(b"not-json\n".to_vec()),
            Reply::Stall,
        ] {
            let (temp, mut cmd) = invocation();
            let path = temp.path().join("umbriel-wayland-test.sock");
            let listener = listen(&path);
            let server = serve(&listener, vec![(json!({"cmd":"windows"}), reply)]);
            let output = cmd
                .env("XDG_RUNTIME_DIR", temp.path())
                .env("WAYLAND_DISPLAY", "wayland-test")
                // Explicit selection bypasses the auto desktop-name hint.
                .args(["--window-backend=umbriel", "--print-shell", "atlas"])
                .output()
                .unwrap();
            server.join().unwrap();
            assert_tmux(output);
            assert_idle(&listener);
        }
    }

    #[cfg(feature = "umbriel-native")]
    #[test]
    fn explicit_umbriel_wins_over_env_and_exports_pinned_native_run_and_exec_plans() {
        const ID: &str = "--odd':雪 id";
        const SOCKET: &str = "wm ' sock";
        for exec in [false, true] {
            let (temp, mut cmd) = invocation();
            let listener = listen(temp.path().join(SOCKET));
            let server = serve(&listener, vec![umbriel_inventory(ID)]);
            cmd.env("UMBRIEL_SOCKET", SOCKET)
                .env("TTA_WINDOW_BACKEND", "invalid-for-entry")
                .args(["--window-backend=umbriel", "--print-shell"]);
            if exec {
                cmd.arg("--exec-shell");
            }
            let plan = printed(cmd.arg("atlas").output().unwrap());
            server.join().unwrap();
            assert_idle(&listener);
            assert_eq!(plan.starts_with("exec "), exec);
            assert!(plan.contains("'--internal-window-focus' 'umbriel'"));

            let server = serve(&listener, vec![(umbriel_focus(ID), Reply::Json(json!({"ok":null})))]);
            let output = Command::new("/bin/sh")
                .env_clear()
                .env("PATH", temp.path())
                .env("UMBRIEL_SOCKET", "not-the-plan-socket")
                .env("TTA_WINDOW_BACKEND", "invalid-for-entry")
                .current_dir(temp.path().join("src"))
                .args(["-c", &format!("{plan}printf 'still here'")])
                .output()
                .unwrap();
            server.join().unwrap();
            assert_eq!(printed(output), if exec { "" } else { "still here" });
            assert_idle(&listener);
        }
    }

    #[cfg(feature = "niri")]
    fn niri_inventory() -> (Value, Reply) {
        let row = |id, title: Option<&str>, app_id: Option<&str>, is_focused| {
            json!({
                "id":id, "title":title, "app_id":app_id, "is_focused":is_focused,
                "pid":null, "workspace_id":8, "is_floating":false, "is_urgent":false,
                "layout":{"pos_in_scrolling_layout":[1, 1], "tile_size":[640,480],
                          "window_size":[640,480], "tile_pos_in_workspace_view":[0,0],
                          "window_offset_in_tile":[0,0]},
                "focus_timestamp":null,
            })
        };
        (
            json!("Windows"),
            Reply::Json(json!({"Ok":{"Windows":[
                row(1, Some("atlas"), None, true),
                row(2, None, None, false),
                row(31, None, Some("atlas-tools"), false),
                row(42, Some("atlas - editor"), Some("kitty"), false),
            ]}})),
        )
    }

    #[cfg(feature = "niri")]
    fn niri_focus() -> (Value, Reply) {
        (json!({"Action":{"FocusWindow":{"id":42}}}), Reply::Json(json!({"Ok":"Handled"})))
    }

    #[cfg(feature = "niri")]
    #[test]
    fn niri_handles_nullable_fields_and_plans_activate_by_numeric_id_once() {
        let (temp, mut cmd) = invocation();
        let path = temp.path().join("niri.sock");
        let listener = listen(&path);
        let server = serve(&listener, vec![niri_inventory()]);
        let plan = printed(
            cmd.env("NIRI_SOCKET", &path)
                .env("TTA_WINDOW_BACKEND", "niri")
                .args(["--print-shell", "atlas"])
                .output()
                .unwrap(),
        );
        server.join().unwrap();
        assert_idle(&listener);
        assert!(plan.contains("'--internal-window-focus' 'niri'"));
        let server = serve(&listener, vec![niri_focus()]);
        let output = Command::new("/bin/sh")
            .env_clear()
            .env("PATH", temp.path())
            .args(["-c", &plan])
            .output()
            .unwrap();
        server.join().unwrap();
        assert_eq!(printed(output), "");
        assert_idle(&listener);
    }

    #[cfg(feature = "niri")]
    #[test]
    fn invalid_or_unavailable_niri_inventory_falls_back_to_tmux() {
        for reply in [
            Reply::Json(json!({"Ok":"Handled"})),
            Reply::Raw(br#"{"Ok":{"Windows":[]}}"#.to_vec()), // missing LF
            Reply::Raw(vec![b'x'; 1024 * 1024 + 1]),
            Reply::Stall,
        ] {
            let (temp, mut cmd) = invocation();
            let path = temp.path().join("niri.sock");
            let listener = listen(&path);
            let server = serve(&listener, vec![(json!("Windows"), reply)]);
            let output = cmd.env("NIRI_SOCKET", path).args(["--print-shell", "atlas"]).output().unwrap();
            server.join().unwrap();
            assert_tmux(output);
            assert_idle(&listener);
        }
    }

    #[cfg(all(feature = "niri", feature = "umbriel-native", feature = "umbriel-cli"))]
    mod auto {
        use super::*;
        use std::os::unix::fs::PermissionsExt;

        fn cli_fixture(temp: &tempfile::TempDir, cmd: &mut Command) {
            let script = temp.path().join("umbriel");
            fs::write(
                &script,
                r#"#!/bin/sh
case "$1:$2:$#" in
  windows:--json:2) echo inventory >> vendor; printf '[{"id":"cli","title":"atlas","app_id":"app","active":false}]';;
  msg:window-focus:3) echo "focus $3" >> vendor;;
  *) exit 9;;
esac
"#,
            )
            .unwrap();
            fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
            cmd.env("PATH", format!("{}:/usr/bin:/bin", temp.path().display()));
        }

        #[test]
        fn auto_never_falls_through_a_clean_inventory_miss_or_tie() {
            for inventory in [
                json!([]),
                json!([
                    {"id":"a", "title":"atlas", "app_id":"app", "active":false},
                    {"id":"b", "title":"atlas", "app_id":"app", "active":false},
                ]),
            ] {
                let (temp, mut cmd) = invocation();
                cli_fixture(&temp, &mut cmd);
                let umbriel = listen(temp.path().join("u"));
                let niri = listen(temp.path().join("n"));
                let server = serve(&umbriel, vec![(json!({"cmd":"windows"}), Reply::Json(json!({"ok":inventory})))]);
                let output = cmd
                    .env("UMBRIEL_SOCKET", temp.path().join("u"))
                    .env("NIRI_SOCKET", temp.path().join("n"))
                    .args(["--print-shell", "atlas"])
                    .output()
                    .unwrap();
                server.join().unwrap();
                assert_tmux(output);
                assert_idle(&niri);
                assert!(!temp.path().join("vendor").exists());
            }
        }

        #[test]
        fn availability_falls_back_to_hinted_niri_before_the_opted_in_cli() {
            let (temp, mut cmd) = invocation();
            cli_fixture(&temp, &mut cmd);
            let niri = listen(temp.path().join("n"));
            let server = serve(&niri, vec![niri_inventory(), niri_focus()]);
            let output = cmd
                .env("UMBRIEL_SOCKET", temp.path().join("missing"))
                .env("NIRI_SOCKET", temp.path().join("n"))
                .arg("atlas")
                .output()
                .unwrap();
            server.join().unwrap();
            assert_eq!(printed(output), "");
            assert_idle(&niri);
            assert!(!temp.path().join("vendor").exists());
        }

        #[test]
        fn auto_uses_cli_last_but_an_explicit_unavailable_backend_goes_to_tmux() {
            for explicit in [false, true] {
                let (temp, mut cmd) = invocation();
                cli_fixture(&temp, &mut cmd);
                cmd.env("UMBRIEL_SOCKET", temp.path().join("missing"))
                    .env("NIRI_SOCKET", temp.path().join("also-missing"));
                if explicit {
                    cmd.arg("--window-backend=umbriel");
                }
                let output = cmd.args(["--print-shell", "atlas"]).output().unwrap();
                if explicit {
                    assert_tmux(output);
                    assert!(!temp.path().join("vendor").exists());
                } else {
                    assert_eq!(printed(output), "'umbriel' 'msg' 'window-focus' 'cli'\n");
                    assert_eq!(fs::read_to_string(temp.path().join("vendor")).unwrap(), "inventory\n");
                }
            }
        }

        #[test]
        fn a_rejected_unacknowledged_or_timed_out_focus_is_never_retried() {
            for (reply, diagnostic) in [
                (Reply::Json(json!({"err":"stale ID"})), "stale ID"),
                (Reply::Raw(vec![]), "incomplete or oversized IPC reply"),
                (Reply::Stall, "deadline elapsed"),
            ] {
                let (temp, mut cmd) = invocation();
                cli_fixture(&temp, &mut cmd);
                let umbriel = listen(temp.path().join("u"));
                let niri = listen(temp.path().join("n"));
                let server = serve(&umbriel, vec![umbriel_inventory("selected"), (umbriel_focus("selected"), reply)]);
                let output = cmd
                    .env("UMBRIEL_SOCKET", temp.path().join("u"))
                    .env("NIRI_SOCKET", temp.path().join("n"))
                    .env("TTA_TRACE", "1")
                    .arg("atlas")
                    .output()
                    .unwrap();
                server.join().unwrap();
                let stderr = String::from_utf8_lossy(&output.stderr);
                assert!(!output.status.success());
                assert!(stderr.contains(diagnostic), "{stderr}");
                assert!(!stderr.contains("lookup.start"), "{stderr}");
                assert_idle(&umbriel);
                assert_idle(&niri);
                assert!(!temp.path().join("vendor").exists());
            }
        }
    }
}
