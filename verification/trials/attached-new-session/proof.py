#!/usr/bin/env python3
"""Observe the selected attached queue; exit nonzero if plain inside entry fails.

This is a diagnostic trial, not an expected-failure acceptance test. Every case
uses its own server and two real terminal clients. No user server is queried.
"""
import importlib.util
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location("terminal_trial", ROOT / "verification/trials/independent-views/proof.py")
trial = importlib.util.module_from_spec(spec)
spec.loader.exec_module(trial)
Terminal, wait = trial.Terminal, trial.wait


def exercise(backend):
    scratch = ROOT / ".test-agent/attached-new-session"
    scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=f"{backend}-", dir=scratch) as temp:
        root = Path(temp)
        socket = root / "sock"
        config = root / "tmux.conf"
        config.write_text("set -g status off\nset -g default-shell /bin/sh\nset -g default-command '/bin/sh -i'\n")
        env = {k: v for k, v in os.environ.items() if not k.startswith("TTA_") and k not in {"TMUX", "TMUX_PANE", "ENV", "BASH_ENV", "PROJECTS_DIR"}}
        env.update(TERM="xterm-256color", PS1="proof> ", TTA_CONFIG=str(root / "absent"))
        prefix = [shutil.which("tmux"), "-S", str(socket), "-f", str(config)]

        def tmux(*args, check=True):
            return subprocess.run([*prefix, *args], env=env, text=True, capture_output=True, check=check, timeout=5)

        def facts():
            return {kind: tmux(*args).stdout.splitlines() for kind, args in {
                "clients": ["list-clients", "-F", "#{client_pid}\t#{client_name}\t#{session_name}\t#{session_id}\t#{window_id}\t#{pane_id}"],
                "sessions": ["list-sessions", "-F", "#{session_id}\t#{session_name}\t#{session_group}\t#{session_attached}\t#{destroy-unattached}"],
                "panes": ["list-panes", "-a", "-F", "#{session_id}\t#{window_id}\t#{pane_id}\t#{pane_pid}"],
            }.items()}

        clients = []
        result = {"backend": backend, "acceptance": False}
        try:
            assert not socket.exists()
            for name in ["origin-a", "origin-b", "work"]:
                tmux("new-session", "-d", "-s", name)
            tmux("new-window", "-d", "-t", "=work:")
            for name in ["origin-a", "origin-b"]:
                client = Terminal([*prefix, "attach-session", "-t", "=" + name], env)
                clients.append(client)
                wait(lambda: any(row.startswith(f"{client.pid}\t") for row in facts()["clients"]))
            result["before"] = facts()

            def run(client, argv, key):
                output, status = root / f"{key}.out", root / f"{key}.status"
                client.write(shlex.join(argv) + " > " + shlex.quote(str(output)) + " 2>&1; printf '%s' \"$?\" > " + shlex.quote(str(status)) + "\r")
                wait(lambda: status.exists())
                result[key] = {"status": status.read_text(), "output": output.read_text(), "facts": facts()}

            tta = [str(ROOT / "target/debug/tta"), "--backend", backend, "--socket-path", str(socket), "--tmux-config", str(config), "--scaffold=false"]
            for index, client in enumerate(clients):
                run(client, [*tta, "work"], f"plain-{index}")
            run(clients[0], [*prefix, "new-session", "-t", "=work", "-s", "_literal-1", ";", "set-option", "-t", "=_literal-1:", "destroy-unattached", "keep-last"], "literal")
            run(clients[0], [*tta, "--group=false", "work"], "shared")
            # The same queue on a client-owned command prompt, not a subprocess.
            clients[1].write("\x02:")
            time.sleep(0.2)
            clients[1].write("new-session -t =work -s _prompt-1 ; set-option -t =_prompt-1: destroy-unattached keep-last\r")
            wait(lambda: any(row.split("\t")[2] == "_prompt-1" for row in facts()["clients"]))
            result["prompt-attached"] = facts()
            tmux("detach-client", "-t", next(row.split("\t")[1] for row in facts()["clients"] if row.split("\t")[2] == "_prompt-1"))
            wait(lambda: all(row.split("\t")[1] != "_prompt-1" for row in facts()["sessions"]))
            result["prompt-detached"] = facts()
            result["acceptance"] = all(result[f"plain-{i}"]["status"] == "0" for i in [0, 1])
        except Exception as error:
            result["error"] = str(error)
            result["error-facts"] = facts()
            result["transcripts"] = [c.transcript.decode(errors="replace") for c in clients]
        finally:
            result["cleanup"] = tmux("kill-server", check=False).returncode
            for client in clients:
                client.stop()
        return result


if __name__ == "__main__":
    report = {"version": subprocess.check_output(["tmux", "-V"], text=True).strip(), "cases": [exercise(backend) for backend in ["native", "cli"]]}
    print(json.dumps(report, indent=2))
    raise SystemExit(0 if all(case["acceptance"] for case in report["cases"]) else 1)
