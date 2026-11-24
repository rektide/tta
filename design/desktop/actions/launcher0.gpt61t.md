---
type: ResearchNote
title: TTA and window actions in a launcher
description: Evidence and a small picker proposal separating shell completion, TTA entry, and anchor-relative window placement.
resource: /design/desktop/actions/launcher0.gpt61t.md
status: research
author: model:openai/gpt-6.1-terra#high
date: 2026-11-24
sources:
  - resource: "opencode://ses_df42e9721ffeq5PRgzba0T7iba"
    title: Independent workflow inquiry into TTA, Vicinae and Zooming Kittens
  - resource: /app/cli/src/main.rs
    title: CLI grammar, completion inventories and effect dispatch
  - resource: /shell/zsh/functions/_tta
    title: Existing Zsh completion adapter
  - resource: /doc/entry/README.md
    title: Entry and catalog ownership, fresh binding and effect semantics
  - resource: /design/desktop/vicinae0.gpt62sol.md
    title: Earlier window-switching source trace, not an extension design
  - resource: "file:///home/rektide/src/zooming-kittens/doc/placement.md"
    title: In-flight Umbriel placement implementation and limits
  - resource: https://github.com/vicinaehq/vicinae/commit/18c6f09525084986eefe758e603acc1d21900128
    title: Upstream revision consulted for current terminal API and manifest schema
  - resource: https://docs.vicinae.com/llms.txt
    title: Vicinae documentation index consulted for extension and script APIs
---

# A picker is not a shell completion engine

**Recommendation, not implemented:** make a small Vicinae view command that lists TTA's existing local session aliases and project selectors, lets the user filter, and opens the chosen selector in a **new terminal** using TTA's normal entry path. Offer **Copy selector** as the second action. A separate promising quick action is Zooming Kittens' anchor-relative placement, but it needs an explicit answer to source focus before a launcher can safely perform it. No extension, runtime experiment, installation or live desktop mutation was performed in this inquiry.

## What actually transfers

| Surface | Existing behavior and limits |
| --- | --- |
| TTA Zsh | [`_tta`](/shell/zsh/functions/_tta) supplies hand-authored option grammar, queries `tta --completion-candidates` for live domains, forwards ordered roots and endpoint settings, and uses Zsh matching, menu and shell escaping. Its documented wildcard replacement is **completion**, not TTA launch semantics. This is a Zsh module, not a shell-independent completion definition. See [Zsh guide](/README.md#zim--zsh-completion). |
| TTA CLI | [`Args`](/app/cli/src/main.rs) is Clap grammar, not a generic completion service. Hidden line-oriented inventories provide `projects`, `sessions`, `session-aliases`, `scaffolds`, `backends`, and `window-backends`. Names with control characters are omitted; output is sorted/deduplicated, not structured identity records. SSH conflicts with inventory. A shell adapter for another shell could call these same local inventories but must implement its own option parsing, escaping, matching and menu UX; none is established here. |
| Vicinae extension | [Arguments](https://docs.vicinae.com/extensions/arguments.md) are up to three text, password or manifest-defined dropdown values, passed in `LaunchProps`; the [upstream schema at 18c6f095](https://github.com/vicinaehq/vicinae/blob/18c6f09525084986eefe758e603acc1d21900128/extra/schemas/extension.json) describes dropdown `data` in the manifest. I found no documented shell-completion callback or live dropdown provider. A dynamic **view** instead uses [`List`](https://docs.vicinae.com/extensions/api/list.md), items, search and [`ActionPanel`](https://docs.vicinae.com/extensions/api/action-panel.md). Controlled `onSearchTextChange` disables built-in filtering: the extension must then do its own. This is a separate UI, not shell Tab or a faithful parser of arbitrary command lines. |
| Script command | [Script arguments](https://docs.vicinae.com/scripts/arguments.md) document three text/password inputs passed as argv, not a dynamic completion callback. [Output modes](https://docs.vicinae.com/scripts/modes.md) include terminal and displayed output, not a structured interactive list. The local `vicinae-vici` fork at `85d1ab09aa925be2c855cae0d5054311aca52cf8` parses static dropdowns too, contrary to the current script-argument documentation; do not depend on fork-only behavior without checking the installed version. Neither observation establishes dynamic script completion. |
| Built-ins | [`vicinae dmenu`](https://docs.vicinae.com/dmenu.md) displays newline-delimited stdin and can return a selection: useful for a minimal external read-only prototype, but labels alone lose identity and separate actions. [Window management](https://docs.vicinae.com/window.md) lists/focuses/closes supported windows; it is not TTA session entry or a shell completion provider. The [earlier local trace](/design/desktop/vicinae0.gpt62sol.md) explains backend identity and focus limits. |

The archive paths `~/archive/vicinaehq/{vicinae,docs,extensions}` are dangling mount links in this environment, so I could not inspect their `llms.txt` or checkout. I used the current published [documentation index](https://docs.vicinae.com/llms.txt), current upstream sources at the pinned revision above, and the local fork as explicitly qualified evidence. The first-party [`vicinae-reffy` search view](file:///home/rektide/src/vicinae-reffy/src/commands/search-web-terms.tsx) is a concrete local `List`/detail/action example, not proof of shell-completion integration. Installed Vicinae/API versions were not tested.

## TTA: what a row can promise

The [inventory implementation](/app/cli/src/main.rs) runs a separate read-only `CatalogQuery`: successful sources can produce names alongside stderr diagnostics; registry/policy failures are fatal. Project bare names are emitted only when root evidence establishes unique physical identity; collisions use `@N/name`. Session aliases can still be ambiguous across actual tmux groups; raw names are available separately. Root ordering is part of selector meaning. The [matching contract](/README.md#matching-and-failure-behavior) ranks literal exact, prefix, then substring across sessions/projects, with session tie precedence; a project row's bare name can therefore resolve to a session. Window matching may precede tmux entry unless explicitly disabled; `@N/name`, explicit group/socket choices and other eligibility rules change that path. Never label a line as a guaranteed exact physical object merely because it was listed as a project.

An invocation of `tta` starts a **new** [owned entry attempt](/doc/entry/README.md#backbone-lifecycle). It re-observes and freshly binds its chosen target, rather than executing the catalog result as an already-bound effect. Failures and partial effects are meaningful; successful process replacement does not return a completion receipt. A project disappearing or a new exact session appearing between list and action can change what a plain selector resolves to. Re-query on selection can narrow staleness but does not make selection-to-effect atomic. Do not silently retry after an uncertain mutation. Avoid scaffold/create affordances in the first picker: a stale missing selector must not accidentally turn into a creation request due to inherited scaffold configuration. The existing line protocol cannot by itself prove a row is still the same target; a stronger no-create, typed identity-bound entry contract would be new TTA work.

**Small first proof:** list `session-aliases` and `projects` in distinct sections, annotate them as *selectors*, retain the exact original string as the value, and preserve/report stderr and exit status separately from empty results. Display `@N/` and context; refresh, and do not automatically act on a stale or failed lookup. Launch through `runInTerminal(["tta", "--focus-window=false", "--", selector])` only after validating actual Clap parsing for leading hyphens, and verify that desired scaffold configuration cannot create unexpectedly. `--focus-window=false` makes the action honestly about tmux entry rather than an unexpectedly matching desktop window; a separate explicitly named focus action can come later. The actual context must be the same on both inventory and entry: selected binary, environment, ordered roots, tmux socket/backend, prefix and config; terminal startup can change environment, so this is a test requirement, not an assumed invariant. If any of these cannot be held coherent or safe, stop at **Copy selector** and let the user run it.

The [current upstream API](https://github.com/vicinaehq/vicinae/blob/18c6f09525084986eefe758e603acc1d21900128/src/typescript/api/src/api/utils.ts) says `runInTerminal` takes an argv array, not shell syntax; terminal options such as hold are best-effort. [Actions](https://docs.vicinae.com/extensions/api/actions.md) expose `Action.RunInTerminal` and copy actions. Do not interpolate selectors into `sh -c`; spaces, quotes, metacharacters and leading hyphens must remain single literal arguments. A terminal opens a new outside-tmux client; it is not the caller's existing tmux client and cannot promise an inside-client switch. A terminal-launch acknowledgment is not a TTA success receipt, and a held terminal is only a hint. For immediate diagnostics a custom action may await a bounded read-only subprocess and display failures; it must not detach an interactive attach or misreport its eventual status. `--print-shell` exports a plan for a suitable shell, not an effect-free plan that remains valid indefinitely or something to `eval` in the extension process.

## Second action path: place beside an anchor

**Existing, in-flight local implementation:** [`zk place`](file:///home/rektide/src/zooming-kittens/doc/placement.md) takes the *currently active source window*, and an exact title (optionally app ID) or native anchor ID; default below, `--direction above` for above. `--oneshot --dry-run` needs no resident oracle and returns a JSON preview; the resident `zk oracle` is a distinct explicitly started local service. Its WinState desktop supplies current joined read-only layout facts; WinState is an observation/lookup oracle, **not** a generic placement actuator. The application drives Umbriel-specific actions and verifies transitions. Its working checkout records this feature as implemented, not evidence it is installed/deployed. Niri and generic Wayland actuation are not implemented for this command.

A possible dedicated **Place active window above/below…** picker would show anchor title, app, workspace/output and native ID, capture compositor identity, then invoke `zk place --oneshot --direction above ID` (or below) as a detached, bounded command with surfaced stdout/stderr. ID is scoped to its compositor instance; titles can collide. However, invoking Vicinae can alter focus, and running in a new terminal can make that terminal the source. Do not present this action as ready until the active-source identity and focus behavior are proven for the installed compositor/launcher, including focus changing between picker and execution. Current CLI has no explicit source-ID argument; silently assuming previously focused or last-focused is unsafe. A compositor keybinding that preserves source focus is the existing intended invocation route; a future explicit source-bound, revalidated API would be new work, not a feature of WinState or Vicinae.

Placement rejects missing/tied/self anchors, missing active source and unsupported layouts. It validates before each action and reads back transitions, but cannot lock the desktop; interruption or failure can leave a partial move with no rollback. Show an actionable error and advise inspection, not auto-retry. Selection must be refreshed after anchor removal or compositor restart; dry-run is a snapshot, not permission to blindly replay. Longcat and Zoomer are ongoing controllers, not equivalent one-shot actions; their startup/configuration and lifecycle should not be hidden behind a quick action.

## Owner follow-ups / evidence gates

1. **TTA owner:** define and test a read-only structured catalog with source health, stable endpoint-bound identities and display metadata, plus an explicit no-create selected-target entry path if the UX requires selection fidelity. Cover same-name sessions/projects, duplicated aliases, root reorder, source failure, name beginning `-`, unusual Unicode and deletion/replacement between read and bind. Decide whether rejection or explicit reconfirmation is the desired stale result.
2. **Launcher owner:** with fake inventory and fake terminal executable first, verify argv boundaries, context propagation, failure versus empty, cancellation, refresh and duplicate labels. Then, only with permission, test a disposable tmux server and actual terminal; document that launch is not completion. Compare a dmenu spike with the extension view before choosing the integration. No generic dynamic dropdown claim without an installed-version test.
3. **Zooming Kittens owner:** exercise source focus and anchor identity using an isolated compositor, including launcher opening/closing, self-match, source focus loss, stale ID, socket mismatch, partial move and both directions. Decide whether a source-ID-bound invocation is warranted before any launcher integration. Retain current oracle versus actuator distinction.

This inquiry is source/documentation evidence only; it does not claim the GUI works on the user's installed version, that a terminal preserves the launcher's context, or that placement is safe from a picker today.
