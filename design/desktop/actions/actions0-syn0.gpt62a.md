---
type: Synthesis
title: From shell candidates to Vicinae actions
description: A first TTA picker, a focus constraint on window movement, and a path from a local activity query to optional peer discovery and columnar exchange.
resource: /design/desktop/actions/actions0-syn0.gpt62a.md
status: proposed
author: model:openai/gpt-6.2-astra
date: 2026-11-24
sources:
  - { resource: "opencode://ses_df42fc2f4ffe77hxWU8eTiLYHJ", title: Join three independent Terra High reports; check the selected-row behavior, installed Vicinae revision, active placement work and native ticket ownership }
  - { resource: /design/desktop/actions/launcher0.gpt61t.md, title: What shell completion and Vicinae can share; TTA entry and focus-dependent placement }
  - { resource: /design/desktop/actions/peers0.gpt61t.md, title: Non-stdio local invocation, peer identity, capability discovery and actual fabric standing }
  - { resource: /design/desktop/actions/data0.gpt61t.md, title: Resident activity views, recovery boundaries and Arrow-compatible representations }
  - { resource: /verification/trials/vicinae-selectors/README.md, title: A read-only two-root test of what TTA does with a previously listed row }
  - { resource: "https://github.com/vicinaehq/vicinae/blob/7f1d1d96e/src/typescript/api/src/api/utils.ts", title: Terminal argv API at the revision reported by the installed CLI }
  - { resource: "file:///home/rektide/src/zooming-kittens/doc/placement.md", title: Existing bounded JSON and one-use FD return channel for WinState-backed lookup }
  - { resource: "file:///home/rektide/src/handle-off/design/remote-resources/draft0.gpt6a.md", title: Earlier resource-kind and dataset/catalog ticket proposals }
  - { resource: "file:///home/rektide/src/handle-off/design/streams/quiver-custody-results0.gpt62s.md", title: Measured descriptor custody and replay across publisher exit, with negative controls }
---

# From shell candidates to Vicinae actions

**Start with “Find TTA workspace” in TTA.** Let Vicinae display the same live suggestions as the shell. Let TTA decide what entering a workspace means. The second example, Zooming Kittens, already demonstrates how a short-lived command can ask a resident process a question **without giving up its terminal**. Umbriations supplies a reason to keep such a process alive: several clients want the same answer about recent activity, without each replaying the journal.

## The first picker

1. Ship one Vicinae **view command** alongside TTA. On open or refresh, call `tta --completion-candidates session-aliases` and `tta --completion-candidates projects` with the same binary, ordered roots and tmux context. Keep the raw selector separate from the label, group by source, filter locally in a `List`, and offer **Copy selector**. Report missing or partial sources; cancel obsolete reads. No shell process is needed to interpret a user's search text.
2. What becomes automatic is *the supply of candidates*: a new project appears in both UIs. The Zsh function owns shell grammar, wildcard matching, and quoting. Vicinae's documented manifest arguments and static dropdowns have no corresponding dynamic shell-completion callback. Its `List` and `ActionPanel` own search, display and interaction. A fixed command such as **Show activity**, invoking `umbriations popup show`, can instead be a simple script command. See the [launcher comparison](launcher0.gpt61t.md#what-actually-transfers) and [Umbriations popup guide](file:///home/rektide/src/umbriations/README.md).
3. **Choose what Enter promises.** “Run TTA with this selector” can reuse normal matching. “Open this workspace” needs an exact, freshly checked selection. I recommend the latter for a desktop picker. TTA should expose enough identity to check the chosen project or session against the same roots/server, stop if it disappeared or was replaced, and never scaffold a missing directory or silently substitute a different workspace. Starting a tmux session for the *selected existing directory* is a legitimate operation. This is new TTA work; changing the label in the extension cannot supply it.

Why insist on the distinction? In the [reproducible CLI trial](/verification/trials/vicinae-selectors/README.md), both orders of two project roots gave **identical menu text**, yet `@1/shared` planned entry into different directories. After the listed `mini` disappeared, `tta mini` planned entry into `mini-other`, even with `--scaffold=false`. An unavailable root gave usable rows **and** a diagnostic at exit zero. Rechecking strings or exit status alone misses those cases.

The [Rust catalog](/session/launcher/src/entry/catalog.rs) already distinguishes `View`, `WorkspaceAlias` and `Project` and retains view references and project routes. Expose a deliberate projection of that information for exact entry rather than rebuilding it in TypeScript. For another CLI with generated completions, take fixed choices from its argument definition where practical; have both the shell adapter and picker call the same read-only provider for changing values. This gives each new utility a small integration point without having to interpret its shell completion script.

An interactive attach belongs in a **new terminal**. The installed `vicinae version` reports `v0.29.1` / `7f1d1d96e`; its [terminal API](https://github.com/vicinaehq/vicinae/blob/7f1d1d96e/src/typescript/api/src/api/utils.ts) accepts an argv array and `workingDirectory`. The trial verified TTA's `--` boundary with a leading dash, spaces, a quote, Unicode and shell punctuation. Use the selected executable and explicit context, never interpolate a row into shell code. For an explicitly tmux entry, turn off TTA's preceding desktop-focus route. Test with a fake terminal receiver, then with an actual disposable tmux/PTY and extension. A Vicinae launch acknowledgment means the terminal was requested; it does not establish attachment. No GUI entry was exercised in this inquiry.

## Two more actions reveal what to share

| User action | Existing owner and interface | What would make a picker useful |
| --- | --- | --- |
| **Place this window below that one** | `zk place` applies Umbriel moves; WinState supplies layout facts. In the current checkout, `--oneshot --dry-run` returns a preview. The anchor can be an exact native ID, but the **source is the currently active window**. | Opening the launcher can change the source. Capture or explicitly select the intended source and anchor in one compositor instance; revalidate focus and identities before moving or refuse. Prove this with launcher open/close and a focus change before enabling **Move**. Keep placement in `zk`; WinState need not become a plugin. See [placement](file:///home/rektide/src/zooming-kittens/doc/placement.md#what-moves). |
| **What was I working on in the last 30 minutes?** | Umbrielog reads retained journal events; Umbriations derives accepted-window spans and totals. Its popup retains memory while hidden, but its socket controls the UI and its [input adapter](file:///home/rektide/src/umbriations/src/source.rs) discards delivery cursors. The UI settings file is not an activity database. | Propose a bounded `recent` CLI query: e.g. 20 rows, observation range, generation, gaps/coverage and the last **proven** input cut (otherwise unknown). CLI, GUI and picker should read one generation from one owner for the feed. Pin it for pagination; distinguish empty from catching up. History rows do not grant permission to focus a live window. See the [query and restart design](data0.gpt61t.md#first-useful-action-and-one-owner). |

The common plugin code worth extracting after a second adapter is small: run a bounded read, present rows, and dispatch an explicitly chosen action with its result or error. **Stop sharing at the point where identity or the effect changes.** TTA binds a session or project (and already uses WinState for its [desktop shortcut](/app/cli/src/desktop.rs)); `zk` verifies compositor transitions; Umbriations describes the period and input its rows cover. A generic “execute this label” interface loses all three guarantees.

## When the provider is a process

There is already a first-party example of the JSON channel in the original question. In the [Zooming Kittens oracle](file:///home/rektide/src/zooming-kittens/doc/placement.md#how-the-oracle-answers) (checkout `5b2b5a54`), the client sends a bounded JSON request and **one end of a fresh Unix datagram pair** using Handle-Off's `SCM_RIGHTS` primitive. The daemon replies on that FD with layout facts; the caller keeps stdin/stdout/stderr and performs any movement itself. It is explicitly started and scoped to a compositor. This is an implemented query in a work-in-progress feature, not a generic action registry. Handle-Off's older prototype was `prefork` → `clid`; fdstore custody is another job again.

There are three different things to enumerate:

| Question | Appropriate place to answer |
| --- | --- |
| **Which peers exist, and who is at the other end?** | Start locally with an explicit socket in a private runtime directory and a defined peer policy. For a remote requirement, [Open Screen and Endpoint Fabric](peers0.gpt61t.md#the-actual-endpoint-fabric-and-adjacent-implementations) supply a design sequence: discover a candidate, authenticate/pair, exchange agent info and compatible capabilities, then authorize an operation. Discovery alone grants nothing. `osp-endpoint` is the design-only **Endpoint Fabric Protocol** project. `openscreendoor` has protocol components but the inspected daemon doesn't bind and serve OSP; raw QUIC is not WebTransport. |
| **What methods and versions does this provider offer me?** | Start with known local commands. When a second independent client needs runtime description, compare a private Unix stream with Varlink's `GetInfo` / `GetInterfaceDescription` against the existing small application-specific protocol. The `zk` datagram wire is not Varlink. Each side can describe its own interfaces if both need to act as providers. Authorize and revalidate each invocation separately; never retry a movement just because the reply was lost. |
| **Which values are good suggestions right now?** | Ask the utility to query its catalog or materialized view. Knowing an interface accepts a window ID doesn't list the live windows; knowing a host speaks OSP doesn't tell Vicinae how to enter a TTA workspace. Keep shell and launcher adapters equally able to ask that last question. |

## When an answer is bigger than a menu

For Umbriations, **first make the answer reproducible**. A reducer checkpoint is state plus the exact delivery it has applied, feed identity, schema version and coverage. A saved span table or memory mapping can paint a first frame; neither proves where to resume. On restart, restore a validated generation and apply the suffix, or reconstruct from retained events and label any gap. Private titles should not land in launcher logs or a long-lived cache by default. Compare cold first *correct* page, warm repeat, memory/page faults and restored-versus-uninterrupted answers on the [same synthetic workload](data0.gpt61t.md#decision-fixture-before-migration).

For a small answer use JSON. For an independent bulk reader, Arrow **record batches** define a typed memory representation; **IPC stream** is sequential exchange; **IPC file** adds a footer for batch access and may be mapped or passed by FD. **Flight** is an RPC service, not the file encoding. Parquet is a candidate for compressed analytical files. **Lance is Arrow-compatible** through its readers/writers; a Lance file is not an Arrow IPC file. A versioned Lance dataset adds manifests/fragments and table operations; a catalog answers how another client finds a named table and version. Pay those costs only for a named reader or workload. Handle-Off has already demonstrated [descriptor-backed Quiver replay after unlink and publisher exit](file:///home/rektide/src/handle-off/design/streams/quiver-custody-results0.gpt62s.md); that result proves custody, not zero-copy, durable storage, or activity cursor recovery.

## Suggested ticket homes

These are filing recommendations, checked against the native boards; no tickets were opened or changed in this inquiry.

| Order / owner | Smallest useful scope and completion evidence |
| --- | --- |
| **First — TTA:** propose `tta-vicinae-workspaces` | Deliver the searchable local selector view, source health and Copy. For the **Open this workspace** milestone, bind exact targets in TTA; demonstrate stale-row refusal, literal argv and entry in a disposable real terminal. `tta-zsh-completion` and `tta-entry-attempt-hosts` are delivered dependencies, not tickets to reopen. |
| **Alongside the picker — Zooming Kittens** | Feed the launcher focus/anchor fixture into in-progress `zk-place-window`. Keep a mutating picker action behind that result; a verified source is worth more than a long list of anchors. |
| **Next resident consumer — Umbriations / Umbrielog:** propose `ution-recent-query` | Two clients get identical bounded rows from one generation; exercise gaps, interrupted history and empty replay followed by append. Reuse `ution-focus-range` / `ution-focus-resume` and `umblog-history` for backfill, replay-end and cursor continuity. Decide feed versus per-Wayland-session ownership before promising a headless resident. |
| **Shared protocols — Handle-Off / Endpoint Fabric** | Use existing `handoff-completion-introspection` with `handoff-completion-shell` and `handoff-completion-offline` for a second consumer demonstrating useful discovery and disconnected behavior. Existing `handoff-varlink-research` / `handoff-varlink-interop` cover an optional local IDL experiment. Bring `osp-endpoint-fabric-osp` / `osp-endpoint-fabric-webtransport` into play when a real second peer needs discovery and a transport; then prove authentication, capability/version changes and revocation end to end. |
| **Bulk data — split by question** | Umbriations owns the private workload and recovery comparison. Handle-Off's open `handoff-inspection-exports` and `handoff-coordination-shared-readers-grants` are homes for an independent Arrow reader and its FD lifetime. Its [resource design](file:///home/rektide/src/handle-off/design/remote-resources/draft0.gpt6a.md#proposed-epics-and-tickets) proposed `handoff-datasets`; it is not a current ticket. If there is a real table consumer, file **one** comparison there of IPC/Parquet export versus a version-pinned Lance dataset, including reopen from a second process, first-page cost and discoverability. A result favoring plain files is useful. |

The immediate product decision is what selecting a row commits to. My recommendation is to deliver search and Copy first, then make **Open** enter the exact selection. The service and storage work can advance on their own proof points without delaying either the picker or a simple popup command.
