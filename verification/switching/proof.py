#!/usr/bin/env python3
"""Positive inside-entry acceptance using two real terminals on private servers."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("terminal_helpers", ROOT / "verification/trials/independent-views/proof.py")
helpers = importlib.util.module_from_spec(spec)
spec.loader.exec_module(helpers)
Terminal, wait = helpers.Terminal, helpers.wait


def exercise(tta, backend, shell, consumer=None):
    scratch = ROOT / ".test-agent/switching"
    scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=f"{backend}-", dir=scratch) as temp:
        root = Path(temp)
        socket, config = root / "sock", root / "tmux.conf"
        config.write_text("set -g status off\nset -g default-shell /bin/sh\nset -g default-command '/bin/sh -i'\n")
        env = {k: v for k, v in os.environ.items() if not k.startswith("TTA_") and k not in {"TMUX", "TMUX_PANE", "ENV", "BASH_ENV", "PROJECTS_DIR"}}
        env.update(TERM="xterm-256color", PS1="proof> ", TTA_CONFIG=str(root / "absent"))
        prefix = [shutil.which("tmux"), "-S", str(socket), "-f", str(config)]
        base = [tta, "--backend", backend, "--socket-path", str(socket), "--tmux-config", str(config), "--scaffold=false"]
        clients, owned = [], False
        result = {"backend": backend, "mode": "shell" if shell else "direct", "success": False, "checks": []}

        def tmux(*args, check=True):
            return subprocess.run([*prefix, *args], env=env, text=True, capture_output=True, check=check, timeout=5)

        def membership():
            return {int(row[0]): dict(zip(["pid", "tty", "session", "session_id"], row)) for line in tmux("list-clients", "-F", "#{client_pid}\t#{client_name}\t#{session_name}\t#{session_id}").stdout.splitlines() if len(row := line.split("\t")) == 4}

        def panes(session):
            return sorted(tmux("list-panes", "-s", "-t", session, "-F", "#{window_id}\t#{pane_id}\t#{pane_pid}").stdout.splitlines())

        def window(session):
            return tmux("display-message", "-p", "-t", session + ":", "#{window_id}").stdout.strip()

        def facts():
            members = membership()
            return {
                "clients": members,
                "sessions": tmux("list-sessions", "-F", "#{session_id}\t#{session_name}\t#{session_group}\t#{session_attached}\t#{destroy-unattached}").stdout.splitlines(),
                "current_windows": {s: window(s) for s in sorted({c["session_id"] for c in members.values()} | {"=work"})},
                "panes": tmux("list-panes", "-a", "-F", "#{session_id}\t#{window_id}\t#{pane_id}\t#{pane_pid}").stdout.splitlines(),
            }

        def check(condition, message):
            assert condition, message
            result["checks"].append(message)

        def invoke(client, options, key):
            output, status = root / f"{key}.out", root / f"{key}.status"
            argv = [*base, *options, "work"]
            if shell:
                command = "plan=$(" + shlex.join([*argv, "--print-shell"]) + ') && eval "$plan"'
            else:
                command = shlex.join(argv)
            client.write("{ " + command + "; } > " + shlex.quote(str(output)) + " 2>&1; printf '%s' \"$?\" > " + shlex.quote(str(status)) + "\r")
            wait(lambda: status.exists() and status.read_text())
            result[key] = {"status": status.read_text(), "output": output.read_text(), "facts": facts()}
            check(status.read_text() == "0", key + " returns success")

        try:
            absent = tmux("list-sessions", check=False)
            check(absent.returncode != 0 and str(socket) in absent.stderr and not socket.exists(), "exact private socket absent before setup")
            owned = True
            for name in ["origin-a", "origin-b", "work"]:
                tmux("new-session", "-d", "-s", name)
            tmux("new-window", "-d", "-t", "=work:")
            work_panes = panes("=work")
            windows = sorted({line.split("\t")[0] for line in work_panes})
            for name in ["origin-a", "origin-b"]:
                client = Terminal([*prefix, "attach-session", "-t", "=" + name], env)
                clients.append(client)
                wait(lambda: client.pid in membership())
            result["before"] = facts()
            for index, client in enumerate(clients):
                invoke(client, [], f"plain-{index}")
            entered = membership()
            a, b = (entered[client.pid] for client in clients)
            check(a["session_id"] != b["session_id"] and all(c["session"].startswith("_work-") for c in [a, b]), "same real client PIDs enter distinct satellites")
            check(panes(a["session_id"]) == panes(b["session_id"]) == work_panes, "both satellites share every work window/pane/PID")
            for c in [a, b]:
                check(tmux("show-option", "-v", "-t", c["session_id"], "destroy-unattached").stdout.strip() == "keep-last", c["session"] + " uses keep-last")
            tmux("select-window", "-t", a["session_id"] + ":" + windows[0])
            tmux("select-window", "-t", b["session_id"] + ":" + windows[1])
            result["b-selects"] = facts()
            check(window(a["session_id"]) == windows[0] and window(b["session_id"]) == windows[1], "B selection leaves A unchanged (per-session display-message)")
            tmux("select-window", "-t", b["session_id"] + ":" + windows[0])
            tmux("select-window", "-t", a["session_id"] + ":" + windows[1])
            result["a-selects"] = facts()
            check(window(a["session_id"]) == windows[1] and window(b["session_id"]) == windows[0], "A selection leaves B unchanged (per-session display-message)")
            invoke(clients[0], ["--group=false"], "shared")
            check(membership()[clients[0].pid]["session"] == "work", "explicit shared entry switches the invoking real client into work")
            check(tmux("has-session", "-t", a["session_id"], check=False).returncode != 0, "leaving satellite A removes its unattached view")
            tmux("detach-client", "-t", b["tty"])
            wait(lambda: clients[1].pid not in membership())
            check(tmux("has-session", "-t", b["session_id"], check=False).returncode != 0, "detaching B removes its satellite")
            check(panes("=work") == work_panes, "group work and original pane PIDs survive inside detach")
            outside = Terminal([*base, "work"], env)
            clients.append(outside)
            wait(lambda: outside.pid in membership())
            c = membership()[outside.pid]
            check(c["session"].startswith("_work-") and panes(c["session_id"]) == work_panes, "outside plain entry remains an independent view over the same work")
            result["outside"] = facts()
            tmux("detach-client", "-t", c["tty"])
            wait(lambda: outside.pid not in membership())
            check(tmux("has-session", "-t", c["session_id"], check=False).returncode != 0 and panes("=work") == work_panes, "outside detach removes satellite and preserves work")
            if consumer and not shell:
                consumer_config = root / "consumer.toml"
                consumer_config.write_text("[launch]\ntmux_group = true\n")
                for shared in [False, True]:
                    before = set(membership())
                    argv = [consumer, "--config", str(consumer_config), "--tta", "work", "--session-backend", "tta-lib", "--tmux-socket", str(socket), "--tmux-program", prefix[0], "--session-root", str(root), "--shell", "/bin/sh", "--no-login", "--no-interactive", "--scaffold=false"]
                    if shared:
                        argv.append("--no-tmux-group")
                    consumer_env = dict(env, TTA_BACKEND=backend)
                    proxy = Terminal(argv, consumer_env)
                    clients.append(proxy)
                    joined = wait(lambda: rows if len(rows := {pid: c for pid, c in membership().items() if pid not in before}) == 1 else None)
                    embedded = next(iter(joined.values()))
                    label = "embedded-shared" if shared else "embedded-independent"
                    check((embedded["session"] == "work") == shared and panes(embedded["session_id"]) == work_panes, label + " preserves explicit consumer policy and work PIDs")
                    result[label] = facts()
                    tmux("detach-client", "-t", embedded["tty"])
                    wait(lambda: set(membership()) == before)
                    wait(lambda: b"space=retry" in proxy.transcript)
                    proxy.write("q")
                    check(panes("=work") == work_panes and (shared or tmux("has-session", "-t", embedded["session_id"], check=False).returncode != 0), label + " detach preserves work and selected lifecycle")
            result["after"] = facts()
            result["success"] = True
        except Exception as error:
            result["error"] = repr(error)
            if owned:
                result["error-facts"] = facts()
        finally:
            if owned:
                result["cleanup"] = tmux("kill-server", check=False).returncode
                absent = tmux("list-sessions", check=False)
                result["cleanup_absence"] = absent.returncode != 0 and str(socket) in absent.stderr
                result["success"] &= result["cleanup"] == 0 and result["cleanup_absence"]
            result["transcripts"] = [c.transcript.decode(errors="replace") for c in clients]
            for client in clients:
                client.stop()
        return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tta", default=str(ROOT / "target/debug/tta"))
    parser.add_argument("--report", type=Path)
    parser.add_argument("--consumer", help="also prove explicit Shared/Independent through a rebuilt term-preserver real PTY")
    args = parser.parse_args()
    report = {"version": subprocess.check_output(["tmux", "-V"], text=True).strip(), "cases": []}
    for backend in ["native", "cli"]:
        for shell in [False, True]:
            case = exercise(str(Path(args.tta).resolve()), backend, shell, str(Path(args.consumer).resolve()) if args.consumer else None)
            report["cases"].append(case)
            if not case["success"]:
                break
        if not report["cases"][-1]["success"]:
            break
    text = json.dumps(report, indent=2) + "\n"
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(text)
    else:
        print(text, end="")
    return 0 if len(report["cases"]) == 4 and all(c["success"] for c in report["cases"]) else 1


if __name__ == "__main__":
    raise SystemExit(main())
