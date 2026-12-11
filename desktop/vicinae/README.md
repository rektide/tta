# TTA Vicinae Extension

A thin, stateless [Vicinae](https://vicinae.com/) UI over the Rust `tta` CLI so you can focus desktop windows, inspect and attach to tmux workspaces (with attached state and last-activity times), open project directories, or invoke `tta` directly without opening a terminal first.

## How it integrates with Rust `tta`

- **Single Rust inventory query:** calls `tta --inventory=json` to fetch live desktop windows (via `winstate`), grouped tmux workspaces (attached count, window count, creation/activity timestamps sorted by recency), and project directories (with physical paths and `@N/name` root slots). Falls back to Vicinae's `WindowManagement` only if `tta`'s window backend is unavailable, and falls back to `--completion-candidates` if running against an older `tta` binary.
- **Stateless dispatch:**
  - Selecting a desktop window focuses it directly via `tta --focus-window-id` (no terminal spawned).
  - Selecting a tmux session, project, or direct query calls `tta --new-terminal ... -- <selector>`. Rust `tta` checks desktop focus first (if eligible) and otherwise spawns the user's default terminal (`xdg-terminal-exec` / `TTA_TERMINAL`) running `tta` inside `$SHELL`.
- **Literal argv:** selectors are always passed after `--` (never shell-interpolated).

## Build & Install

First build/install `tta` so `tta --inventory=json` and `tta --new-terminal` are available, then build the extension:

```sh
cd desktop/vicinae
pnpm install
pnpm run build
```

Link the built extension into Vicinae's local extensions directory:

```sh
ln -sfn "$(pwd)/build" "${XDG_DATA_HOME:-$HOME/.local/share}/vicinae/extensions/tta"
```

Deeplink for compositor keybindings (e.g. Umbriel):

```
vicinae://extensions/rektide/tta/open?toggle=true
```

## Preferences

| Preference | Purpose |
| --- | --- |
| **TTA Binary** | Path or executable name for `tta` (auto-discovers `PATH`, `~/.local/bin/tta`, `~/.cargo/bin/tta`) |
| **Project Roots** | Optional colon- or newline-separated ordered `--root` paths |
| **tmux Socket Name / Path** | Optional `--socket-name` or `--socket-path` |
| **Desktop Windows** | Toggle inclusion of live desktop windows (default on) |
| **Terminal Launcher** | Optional `--terminal-program` override (defaults to `TTA_TERMINAL` or `xdg-terminal-exec`) |

## Development & Verification

```sh
pnpm run dev        # live development session with Vicinae
pnpm run typecheck  # TypeScript check
pnpm run lint       # Vicinae manifest validation
pnpm run test       # domain + Rust tta adapter tests
```
