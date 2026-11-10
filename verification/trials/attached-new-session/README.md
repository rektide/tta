---
type: VerificationTrial
title: Attached new-session — pane-shell versus client-owned command queue
description: Historical real-terminal rejection of attached new-session from pane shells on tmux 3.8; the final decision instead uses the shipped detached-create and switch queue
resource: /verification/trials/attached-new-session/README.md
status: historical
author: model:openai/gpt-6.1-sol#high
date: 2026-11-10
sources:
  - resource: opencode://ses_e38d2e6e8ffeixqmPPpKz3zUQ8
    title: Mark the rejected attached mechanism historical after final operator decision and link separate passing detached-create/switch acceptance
  - resource: opencode://ses_e38f2a334ffe71nqClgRzlwbiH
    title: Retain the selected minimal policy/lowering and verify its shell rejection against literal tmux and command-prompt controls
  - resource: /session/launcher/src/entry/action.rs
    title: Working-copy lowering of inside OpenView to attached new-session followed by keep-last in one queue
  - resource: /session/launcher/src/entry/prepare.rs
    title: Working-copy Auto policy selects OpenView both inside and outside
  - resource: /verification/trials/attached-new-session/proof.py
    title: Repeatable private-server two-terminal diagnostic across native and CLI backend selections
  - resource: file:///home/rektide/archive/tmux/tmux/cmd-new-session.c
    title: new-session uses its command client and checks nesting for a new terminal client
---

# Historical attached primitive — rejected at the pane-shell boundary

**Superseded by the final operator decision:** production plain inside entry now
uses the already-shipped `new-session -d` → `switch-client` → `keep-last` queue,
not attached `new-session`. The [positive inside-entry suite](/verification/switching/README.md)
records its passing real-terminal acceptance. Everything below preserves the
earlier attached-mechanism investigation; “working copy”, “selected” and “blocked”
describe that historical attempt, not the present tree or ticket disposition.
The script's plain-tta cases follow whichever binary is built now; its literal
attached-command control still distinguishes the nesting-guard boundary. It is
not the current positive acceptance suite.

Work: **tta-launch-backends-switching**. The operator's 2026-11-10 decision
supersedes the earlier visibility guard: inside plain entry chooses `OpenView`
and lowers to **one queue**, attached `new-session -t ANCHOR -s SATELLITE`
(no `-d`), then `set-option ... destroy-unattached keep-last`. No client lookup,
mapping, guard, refusal policy, or alternative transport was added.

The inherited working copy already contained only this minimal policy/lowering,
its policy unit assertions, and the operation label. `switch.rs` and all guard
machinery were already absent. Those minimal changes remain uncommitted pending
resolution of the blocker below; **this is not a release or a deployment-ready
implementation**. The supplied working-copy description was stale: the actual
parent was `8c2613ed`, with working-copy commit `91ffe618` when inspected.

This complements the [outside independent-view acceptance](/verification/views/README.md)
and the [maintained entry contract](/doc/entry/README.md): neither earlier account
establishes the newly selected attached shell primitive's runtime behavior.

## Actual terminal result — tmux 3.8

Two real terminal clients attach to distinct origin sessions on each exclusively
owned server. The selected `work` session contains two windows. Ordinary tta
is typed into each pane shell. Facts come from independent `list-clients`,
`list-sessions`, and `list-panes -a`, not launcher traces.

| Invocation | Native backend selection | CLI backend selection |
| --- | --- | --- |
| Plain inside tta, terminal A | Exit 1; no client movement or satellite | Same |
| Plain inside tta, terminal B | Exit 1; no client movement or satellite | Same |
| Literal attached tmux queue from A's shell, no tta | Exit 1; no client movement or satellite | Same |
| `tta --group=false work` from A | Exit 0; same client PID moves to `work` | Same |
| Identical attached queue entered at B's tmux command prompt | Same client PID moves to `_prompt-1`; shares both work panes/PIDs; option is `keep-last` | Same |
| Detach B after prompt control | `_prompt-1` removed; `work` and its pane PIDs survive | Same |

Every failing attached shell command prints:

```text
sessions should be nested with care, unset $TMUX to force
```

In the initial native witness, clients **4174895** and **4174900** remained in
`origin-a/$0` and `origin-b/$1` after both plain entries and the literal queue.
Shared entry moved **4174895** into `work/$2`. The command-prompt control moved
**4174900** into `_prompt-1/$3` in group `work`, sharing
`@2 / %2 / PID 4174892` and `@3 / %3 / PID 4174894`. On detach `$3` disappeared
while `$2` and those processes survived. CLI witness clients **4174988** and
**4174997** showed the same distinction with work PIDs **4174984**, **4174987**.
Both owned servers were explicitly stopped successfully.

The promoted script repeated the same result on both backends. The targeted
`shared_and_independent_policy_settles_once_with_explicit_override_and_same_queue`
unit test passes (one test): it proves the selected policy and expression shape,
not a successful tmux terminal action. Markdown structure/provenance checking
also passed.

This is not the exotic same-pane/delayed-invocation corner: the clients have
distinct origin panes, ordinary foreground invocation, and no competing input.
It cannot honestly be documented as successful tmux-owned current-client
resolution from a pane-shell subprocess.

## Source explanation, not a replacement design

In local tmux source, `cmd-new-session.c` takes `c = cmdq_get_client(item)`
(line 75), checks whether **that client** is already attached (176–179), and
performs the nesting check for a new non-control terminal client (196–203).
The attached branch later calls `server_client_set_session(c, s)` (344–352).
A tmux command-prompt queue belongs to the already-attached client; the new
`tmux` subprocess launched by a pane shell is a new command client. Identical
command text does not make these the same execution context.

No unsetting of `TMUX`, nested terminal attachment, key injection, client
selection, or switch-client substitution was attempted as a production fix.
The operator-selected mechanism remains the decision; its claimed shell
behavior is not established. The next useful input is the exact manually
proven invocation and its execution boundary (pane shell versus command
prompt/key binding), not another speculative implementation.

## Reproduce

Build the current selected lowering, then:

```sh
cargo build -p tta --all-features
python3 verification/trials/attached-new-session/proof.py
```

The script emits JSON facts and exits **nonzero** when plain inside entry
fails. It is not wired as a passing expected-failure test. It reuses only the
historical trial's terminal/wait helpers, not its scenarios or assertions.
Scratch lives under `.test-agent/attached-new-session`; `finally` stops only
the owned server/terminal clients. No user server is queried or changed.

## Disposition

The ticket remains open. No installation, push, version bump or receiving-lock
change was made for this unaccepted source checkpoint. The requested README
contract replacement, release/consumer verification, full outside/SSH regression
matrix, and diagrams are not claimed complete: publishing them as successful
inside behavior would contradict this test. The unrelated beads JSONL remains
uncommitted. No identification machinery remains in the working copy.
