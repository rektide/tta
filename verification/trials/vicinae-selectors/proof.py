#!/usr/bin/env python3
"""Black-box check of what a picker can promise using TTA's existing text selectors."""

import os
import shlex
import subprocess
import tempfile
from pathlib import Path


def check(tta, fixture):
    first, second = fixture / "first", fixture / "second"
    roots = (first, second)
    literal = "-work ' [ø] ; $(printf marker)"
    for directory in (first / "shared", second / "shared", first / "mini",
                      first / "mini-other", first / literal):
        directory.mkdir(parents=True)
    missing = fixture / "missing-root"
    socket = fixture / "absent.sock"

    def observe(order, *args):
        argv = [tta, "--backend", "native", "--socket-path", socket, "--tmux", "/bin/false"]
        for root in order:
            argv.extend(("--root", root))
        result = subprocess.run(
            argv + list(args), stdin=subprocess.DEVNULL, capture_output=True,
            encoding="utf-8", check=True, timeout=5, cwd=fixture,
            env={"HOME": str(fixture), "XDG_RUNTIME_DIR": str(fixture), "PATH": os.defpath},
        )
        if os.path.lexists(socket):
            raise AssertionError("read-only observation created a tmux socket")
        return result.stdout, result.stderr

    def candidates(order):
        stdout, stderr = observe(order, "--completion-candidates", "projects")
        return stdout.splitlines(), stderr

    def target(order, selector):
        stdout, stderr = observe(order, "--focus-window=false", "--scaffold=false",
                                 "--print-shell", "--", selector)
        # Inspect the planned tmux working directory; never execute the plan.
        plan = shlex.split(stdout)
        assert not stderr and "new-session" in plan, (stdout, stderr)
        return Path(plan[plan.index("-c") + 1])

    rows, error = candidates(roots)
    assert not error and "@1/shared" in rows and "@2/shared" in rows and "shared" not in rows
    assert literal in rows and target(roots, literal) == first / literal
    print("literal selector: leading dash, space, quote, Unicode and shell punctuation survived")

    reverse = (second, first)
    assert candidates(reverse) == (rows, "")
    assert target(roots, "@1/shared") == first / "shared"
    assert target(reverse, "@1/shared") == second / "shared"
    print("root order: identical candidate lines; @1/shared plans entry in a different directory")

    assert "mini" in rows and target(roots, "mini") == first / "mini"
    (first / "mini").rmdir()
    assert target(roots, "mini") == first / "mini-other"
    print("stale selection: mini now plans entry in mini-other with scaffolding disabled")

    partial, error = candidates((first, missing))
    assert "@1/shared" in partial and str(missing) in error
    print("partial source: successful exit with qualified results and a missing-root diagnostic")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O: this probe uses assertions")
    repo = Path(__file__).resolve().parents[3]
    scratch = repo / ".test-agent"
    scratch.mkdir(mode=0o700, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="picker-", dir=scratch) as directory:
        check(repo / "target/debug/tta", Path(directory))
