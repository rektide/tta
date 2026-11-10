---
type: VerificationToolkit
title: Plain inside entry — independent views through tmux current-client switching
description: Positive two-real-terminal native/CLI acceptance of the shipped detached-create/switch/keep-last queue, explicit shared policy and unchanged outside, SSH and embedded entry
resource: /verification/switching/README.md
status: implemented
author: model:openai/gpt-6.1-sol#high
date: 2026-11-10
sources:
  - resource: opencode://ses_e38d2e6e8ffeixqmPPpKz3zUQ8
    title: Implement final inside default, retain the existing grouped queue and verify actual two-terminal native/CLI, SSH and consumer outcomes
  - resource: /verification/switching/proof.py
    title: Positive private-server real-terminal driver with independently queried membership, windows and pane PIDs
  - resource: /session/launcher/src/entry/prepare.rs
    title: Auto settles to independent inside and outside without replacing explicit policy
  - resource: /session/launcher/src/entry/action.rs
    title: Existing grouped detached-create, attach/switch and keep-last lower into one tmux command queue
  - resource: /session/launcher/src/entry/bind.rs
    title: Existing fresh anchor check, satellite allocation and TerminalBlock choice remain in the same binding path
  - resource: /session/launcher/src/entry/tests.rs
    title: Six supplied-policy/client combinations and exact inside queue ordering assertions
  - resource: /verification/driver/src/lib.rs
    title: Existing single-terminal driver now expects an independent view for inside existing-work entry
  - resource: /verification/driver/src/ssh.rs
    title: Actual private sshd/SSH and term-preserver real-terminal regression driver
  - resource: file:///home/rektide/src/term-preserver/src/launcher.rs
    title: Both embedded call sites explicitly map consumer grouping to Independent or Shared, never Auto
  - resource: /verification/trials/attached-new-session/README.md
    title: Historical attached-new-session nesting-guard rejection, not the final selected mechanism
---

# Inside plain-entry acceptance

Work anchor: **tta-launch-backends-switching**. Final operator decision:
plain inside entry chooses `OpenView`, using the already-shipped inside
`--group` lowering — **one tmux queue**:

```text
new-session -d -t ANCHOR_ID -s SATELLITE ; switch-client -t =SATELLITE ; set-option -t =SATELLITE: destroy-unattached keep-last
```

Which client moves is **tmux's current-client rule for `switch-client`**.
There is no client lookup, identification, guard, refusal or compensation.
The [entry contract](/doc/entry/README.md#independent-view-allocation-and-lifecycle)
owns the maintained behavior; the [guide's action matrix](/README.md#action-matrix)
describes inside, outside and explicit shared entry.

## Run

```sh
cargo build -p tta --all-features
python3 verification/switching/proof.py --report .test-agent/switching/acceptance.json

# Also exercise the actual embedded consumer's explicit Shared/Independent policy:
cargo build --manifest-path ../term-preserver/Cargo.toml --all-features --bin tper
python3 verification/switching/proof.py --consumer ../term-preserver/target/debug/tper \
  --report .test-agent/switching/acceptance-consumer.json
```

The script runs native/CLI × direct/evaluated-shell. Each case proves exact
private-socket absence before setup, owns two real attached terminal clients in
distinct origin panes, and types ordinary tta into their foreground shells.
`list-clients` proves session membership; per-session `display-message` proves
current windows; `list-panes -s/-a` proves identical window/pane/process IDs.
The optional consumer cases use real term-preserver proxy PTYs, both observers,
explicit grouping configuration and `--no-tmux-group`, then detach and quit.
No control-mode substitute or launcher trace is used as terminal evidence.

Scratch is exclusively under `.test-agent/switching`; timeouts bound commands
and observations. Cleanup stops only the private server/clients and checks
endpoint absence. JSON records all facts, transcripts, assertions and cleanup.
Failure exits nonzero, not a passing expected-failure test.

## Recorded result — tmux 3.8, 2026-11-10

All four combinations passed (**64 assertions**); with the optional consumer,
all four passed with **72 assertions**, including four explicit-policy real
consumer launches. One native/direct witness:

| Observation | Client A, PID 163546 | Client B, PID 163554 |
| --- | --- | --- |
| Plain entry from distinct origin panes | `_work-1`, `$3` | `_work-2`, `$4` |
| B selects second window | `@2` | `@3` |
| B reset, then A selects second window | `@3` | `@2` |
| A runs `--group=false` | `work`, `$2` | `_work-2`, `$4` |

Both satellites and base `work` contained exactly `@2 / %2 / PID 163542` and
`@3 / %3 / PID 163544`. Leaving A removed `$3`; detaching B removed `$4`;
those original panes/PIDs survived. Outside plain entry created another
independent satellite and detach removed it without losing work. Embedded
Independent attached client PID **163663** to `_work-1/$6`; embedded Shared
attached PID **163686** directly to `work/$2`, preserving the same work PIDs.
All owned-server cleanups succeeded.

Complementary checks in this session:

- Workspace all-feature nextest: **243/243**, including inside/outside
  direct/shell acceptance, outside two-terminal views, explicit queue/lifecycle
  regression, supplied explicit policies and runner-free purity.
- Actual private SSH plus consumer toolkit: **19 checks, 204 probes, 13 real
  terminal runs**; unchanged fresh SSH attach/independent behavior, target-prefix
  overrides and native/CLI local plus SSH embedded retries. Exactly **16**
  authorized new-session invocations; cleanup succeeded.
- Actual term-preserver launcher suite: **35/35** against current path dependencies.
- Workspace all-target/all-feature clippy (`--no-deps -- -D warnings`), owned
  package formatting and launcher no-default-features check passed. Existing
  dependency-owned tmax warnings remain.
- Entry/catalog graphs regenerated; both `--check` commands and **5/5** graph
  tests passed. Native policy changed, not the chart topology.

Broad checks used `TTA_TEST_TMPDIR="$PWD/.test-agent/tmp"`. The first unconfigured
workspace run passed 169 tests then hit the already-known `/tmp/opencode`
permission issue in the purity fixture; no code change or permission alteration
was used to hide it. Reports/logs are ephemeral under `.test-agent/switching`.

## Retained and discarded partial work

Retained: Auto→independent policy, its directive wiring, the Auto documentation
and explicit-policy unit matrix. Replaced: cancelled attached-new-session
lowering and attached-only assertions with the original detached-create/switch
queue; restored the shipped runner label unchanged. Removed the incidental
Python bytecode artifact. Client-identification machinery was already absent
and stays absent. No public Rust types/signatures or CLI options changed, so
there is **no API version bump or receiving-lock change**. No install or push.
The unrelated `.beads/issues.jsonl` is never included in the commits.

## Honest limits and historical evidence

Independent session/window selection is not a copy of the panes/processes.
Two clients viewing the same shared pane share its shell/environment/tty. A
delayed invocation followed by activity in the other terminal can make tmux's
current-client rule move that other terminal. The
[historical two-terminal trial](/verification/trials/independent-views/README.md)
preserves that corner; this contract adds no compensation.

Attached `new-session` without `-d` from a pane-shell subprocess hits tmux's
nesting guard. The [attached-command diagnostic](/verification/trials/attached-new-session/README.md)
preserves the rejected mechanism and successful command-prompt control; it is
not the current acceptance script. Outside/orphan lifecycle coverage remains
with the [outside-view suite](/verification/views/README.md), actual remote
coverage with the [SSH toolkit](/verification/ssh/README.md).
