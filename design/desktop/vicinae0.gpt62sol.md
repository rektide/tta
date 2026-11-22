---
type: ResearchNote
title: How Vicinae lists and activates Linux windows
description: Source trace of Vicinae’s compositor backends and what carries over to tta’s one-shot window shortcut, not to tmux client selection.
resource: /design/desktop/vicinae0.gpt62sol.md
status: research
author: model:openai/gpt-6.2-sol#high
date: 2026-11-22
sources:
  - resource: "opencode://ses_dfaa1c484ffe5X01Gqh06R0cvQ"
    title: Source-only trace of Vicinae’s window switcher and backend selection, compared with tta’s one-shot desktop routing
  - resource: https://github.com/vicinaehq/vicinae/commit/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b
    title: Vicinae revision inspected in the local archive checkout
  - resource: https://github.com/rektide/tta/commit/d36c34e4d7d750cf6f27d8e296594bbff19da108
    title: Pinned comparison point for tta’s native Umbriel and typed Niri adapters
  - resource: /design/launcher/launch-backends2.gpt6a.md
    title: Separate design for targeting an unambiguous attached tmux client
---

**Vicinae switches live toplevels, not processes.** Its generic Wayland path is a taskbar protocol with a connection-local handle and a seat. Niri takes a different path: typed compositor IPC with a numeric ID and optional PID. The resident launcher needs an inventory that stays fresh; a one-shot tta invocation generally does not. This is a source inspection of `~/a/vicinaehq/vicinae` at `0827a2f8cd8c5fec1c764a2d4a220fec319ab78b` (2026-09-15), not a live focus test.

## From launcher to backend

The [server creates `WindowManager`][server] once. On Linux its [factory][factory] constructs candidates in order **Hyprland → GNOME → KDE → X11 → Niri → generic Wayland**, starts the first `isActivatable()`, or uses dummy. No common health probe or second choice on failed `start()`: `isCapable()` means simply [not dummy][cache]. [Environment checks][env] use Qt QPA (`wayland`/`wayland-egl`, or `xcb`), not `XDG_SESSION_TYPE`; individual compositor checks differ below. Generic Wayland excludes COSMIC; there is no COSMIC candidate here.

[`switch-windows`][command] → [view host][view] calls `provider()->refresh()`, reads the service cache, decorates title/app class with application and workspace data, and listens for `windowsChanged`. The [model][model] attaches a `FocusWindowAction` to the selected object; [that action][action] calls `provider()->focusWindowSync(*m_window)`. The service fills its cache at startup and rebuilds it on provider invalidation, not on each keystroke. The [extension RPC][rpc] instead gets a list and focused ID directly from the provider and resolves a focus request’s ID against the service cache. Its `true` means “ID found and call made,” not “focus changed.” Separately, CLI [app launch IPC][launch] tries the first cached app match by class or display-name/title unless `newInstance`; that is not the switcher’s window selection policy.

## Generic Wayland versus Niri

- **Wayland:** [binds `zwlr_foreign_toplevel_manager_v1`][wlr-start] (client supports v3) on Qt’s existing display, captures Qt’s `wl_seat`, and does an initial `wl_display_roundtrip`. The compositor sends one proxy per toplevel. [Callbacks][wlr-events] maintain title, app ID as class, and the `activated` state; `done` invalidates the list, `closed` removes the object, and `finished` makes the manager inert. `focusChanged` only fires on entering `activated`; the [focused lookup and activation][wlr-focus] return the first active object and send `activate(seat)` on the **same still-listed proxy**, respectively. The decimal “ID” is the wrapper address assigned on `app_id`, not a cross-client identifier; [no PID or workspace is supplied][wlr-window]. The [wire spec][wlr-spec] has no seat in the state event and expressly does not guarantee that `activate` succeeds. Vicinae has no explicit multi-seat selection here. A Qt Wayland session can still select this backend without the global; `start()` then cannot populate it. This is **not** `ext_foreign_toplevel_list_v1` or token-based activation; [`XDG_ACTIVATION_TOKEN`][xdg-token] is used on a separate app-launch path.
- **Niri:** [selects on QPA Wayland and a nonempty existing `NIRI_SOCKET` path][niri-start], not desktop-name matching or the separate `Version` ping. `start()` subscribes to newline-delimited JSON `EventStream` on a persistent Unix socket. [`WindowsChanged` replaces the list][niri-events]; open/change and close update it by ID; focus/timestamp and workspace events update cached state. The list is [ordered by focus recency][niri-recency] and invalidations are throttled to 500 ms after the initial emission. [On stream loss][niri-disconnect] the notifier stops; the code neither reconnects nor clears inventory. Rows carry [a `u64` ID, optional PID/title/app ID/workspace, and focus metadata][niri-row]. [Null focus events][niri-recency] deliberately preserve the old focused mark; this is not proof of current input focus. For activation there is **no client seat argument**: [parse the ID and send `Action::FocusWindow { id }`][niri-focus] on a separate [one-request connection][niri-request]; `Handled` is a reply, not a confirming observation. Actions reread the environment socket path rather than use the event FD.

## Other Linux backends

| Backend | Detection, inventory and activation |
| --- | --- |
| Hyprland | `HYPRLAND_INSTANCE_SIGNATURE` present (no QPA requirement). [`-j/clients` and `-j/activewindow`][hypr-query] over [native `.socket.sock`][hypr-socket], not a `hyprctl` subprocess; [`.socket2.sock`][hypr-events] supplies open/close/focus invalidation. Focus dispatches `hl.dsp.focus` by `address:<id>`; [client PID][hypr-pid] is optional metadata. Frontmost is separately estimated from active workspace and focus history. |
| GNOME | GNOME in `XDG_CURRENT_DESKTOP` or `GDMSESSION` plus a usable [Shell extension D-Bus interface][gnome-bus] and a nonempty `List` reply. [Calls][gnome-query] are `List`, `GetFocusedWindowSync`, `Activate(uint32 id)`; [bus signals][gnome-events] feed cache invalidation/focus. [PID, if given][gnome-pid], is from JSON. No extension means no GNOME provider, not a general Shell API. |
| KDE Plasma | QPA Wayland + desktop `kde`. [KWin script][kde-script] seeds a resident D-Bus tracker from normal windows in `stackingOrder`, tracks active ID and add/remove/caption events, and supplies `internalId`/PID. [A separate one-shot script][kde-focus] matches the UUID and assigns `workspace.activeWindow`. The [KWin service watcher][kde-start] clears/reseeds on loss/return. |
| X11 | QPA `xcb`; [XCB event listener][x11-start] invalidates fresh property snapshots. [_NET_CLIENT_LIST / _NET_ACTIVE_WINDOW][x11-query] give XIDs; [_NET_WM_PID][x11-pid] is optional. [Activation][x11-focus] may request a workspace change, maps and raises, sends `_NET_ACTIVE_WINDOW` and also sets input focus directly. This is not an inventory of native Wayland windows. |

The other build targets are separate too: macOS [scans Accessibility windows][mac-list] and [raises the AX window][mac-focus]; Windows [caches `EnumWindows` results][win-list] and [restores/activates by `HWND`][win-focus].

## What tta can borrow

1. **Keep the short-lived selection and mutation on the same backend.** At tta `d36c34e4`, [Niri already uses `Windows` then `FocusWindow(id)`][tta-niri], with a [bounded exchange][tta-ipc], not a resident event cache. Use environment hints to decide what to query, but distinguish protocol availability, a usable empty inventory, and a selected target. Preserve tta’s routing: [unavailable may try the next backend; no unique match goes to tmux][tta-route]. [After selection][tta-attempt], activation refusal, timeout, or lost acknowledgment cannot trigger tmux or another focus attempt. Vicinae’s startup and void-focus contracts are not good models for that distinction.
2. **A future Wayland adapter can be one-shot, but not two independent invocations.** Probe for the management global and a usable seat on the actual display, collect through an initial bounded sync barrier and per-window `done`, and keep that connection/seat/live proxy until the activation request is flushed. Discard closed proxies. A display-global probe is not just a desktop-name check, a Wayland proxy is not serializable into [tta’s exact exported focus plan][tta-export], and successful dispatch is not observed focus. Keep [tta’s unique matching and active-window exclusion][tta-match]; neither remembered/frontmost focus (which [Vicinae may substitute][memory]) nor an unknown active state is proof a candidate is not the invoking terminal.
3. **A desktop PID is evidence about the GUI owner, not the tmux input origin.** Vicinae’s [own-window check][memory] uses PID when available and class otherwise; neither is a unique window key. A terminal process may own several toplevels and need not be the pane shell, tmux client, or server. Two tmux clients showing the same pane share the child’s tty, ancestry and `TMUX_PANE`; foreground observations can change before the switch. Keep explicit tmux routing separate, resolve the invoking pane within the bound tmux server, and use authoritative client context or the [unique-visible-client guard][tmux], not a desktop PID/title/seat join.

[server]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/server.cpp#L258-L275
[factory]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/window-manager.cpp#L25-L60
[cache]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/window-manager.cpp#L136-L166
[env]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/utils/environment.hpp#L35-L72
[command]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/builtins/wm/wm-extension.cpp#L86-L94
[view]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/builtins/wm/switch-windows-view-host.cpp#L6-L48
[model]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/builtins/wm/switch-windows-model.cpp#L23-L29
[action]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/actions/window-actions.hpp#L8-L23
[rpc]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/extension/api/wm-service.hpp#L16-L76
[launch]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/ipc/ipc-command-server.cpp#L196-L219
[wlr-start]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/wayland/wayland.cpp#L89-L113
[wlr-events]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/wayland/wayland.cpp#L11-L59
[wlr-focus]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/wayland/wayland.cpp#L64-L78
[wlr-window]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/wayland/wayland.hpp#L27-L49
[wlr-spec]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/wayland-protocols/wlr-foreign-toplevel-management-unstable-v1.xml#L139-L176
[xdg-token]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/app-service/xdg/xdg-app-database.cpp#L500-L518
[niri-start]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/niri/niri.cpp#L362-L409
[niri-events]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/niri/niri.cpp#L451-L549
[niri-recency]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/niri/niri.cpp#L587-L632
[niri-disconnect]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/niri/niri.cpp#L412-L440
[niri-row]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/niri/niri.hpp#L10-L51
[niri-focus]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/niri/niri.cpp#L316-L350
[niri-request]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/niri/niri.cpp#L245-L271
[hypr-query]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/hyprland/hyprland.cpp#L19-L77
[hypr-socket]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/hyprland/hyprctl.cpp#L3-L54
[hypr-events]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/hyprland/hypr-listener.cpp#L20-L73
[hypr-pid]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/hyprland/hyprland.hpp#L9-L19
[gnome-bus]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/gnome/gnome-window-manager.hpp#L12-L25
[gnome-query]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/gnome/gnome-window-manager.cpp#L161-L274
[gnome-events]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/gnome/gnome-listener.cpp#L33-L72
[gnome-pid]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/gnome/gnome-window.cpp#L5-L21
[kde-script]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/kde/kde-window-manager.cpp#L18-L86
[kde-start]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/kde/kde-window-manager.cpp#L137-L172
[kde-focus]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/kde/kde-window-manager.cpp#L214-L265
[x11-start]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/x11/x11-window-manager.cpp#L25-L71
[x11-query]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/x11/x11-window-manager.cpp#L150-L233
[x11-pid]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/x11/x11-window.cpp#L108-L116
[x11-focus]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/x11/x11-window-manager.cpp#L235-L314
[mac-list]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/macos/macos-window-manager.mm#L243-L282
[mac-focus]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/macos/macos-window-manager.mm#L453-L469
[win-list]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/windows/windows-window-manager.cpp#L178-L201
[win-focus]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/windows/windows-window-manager.cpp#L299-L317
[tta-niri]: https://github.com/rektide/tta/blob/d36c34e4d7d750cf6f27d8e296594bbff19da108/desktop/niri/src/lib.rs#L60-L84
[tta-ipc]: https://github.com/rektide/tta/blob/d36c34e4d7d750cf6f27d8e296594bbff19da108/desktop/ipc/src/lib.rs#L13-L37
[tta-route]: https://github.com/rektide/tta/blob/d36c34e4d7d750cf6f27d8e296594bbff19da108/app/cli/src/desktop.rs#L56-L96
[tta-attempt]: https://github.com/rektide/tta/blob/d36c34e4d7d750cf6f27d8e296594bbff19da108/app/cli/src/desktop.rs#L144-L178
[tta-export]: https://github.com/rektide/tta/blob/d36c34e4d7d750cf6f27d8e296594bbff19da108/app/cli/src/desktop.rs#L210-L250
[tta-match]: https://github.com/rektide/tta/blob/d36c34e4d7d750cf6f27d8e296594bbff19da108/desktop/window/src/lib.rs#L15-L65
[memory]: https://github.com/vicinaehq/vicinae/blob/0827a2f8cd8c5fec1c764a2d4a220fec319ab78b/src/server/src/services/window-manager/window-manager.cpp#L66-L103
[tmux]: /design/launcher/launch-backends2.gpt6a.md
