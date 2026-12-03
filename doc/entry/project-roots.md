---
type: ArchitectureContract
title: Ordered project roots — identity, selection and safe creation
description: Multi-root input and observation contract with explicit root selectors and physical-directory provenance, implemented and verified across CLI, environment, completion, SSH and the consumer
resource: /doc/entry/project-roots.md
status: implemented
author: model:openai/gpt-6.1-sol#high
date: 2026-11-09
updated: {by: "model:zai-coding-plan/glm-5.3#max", at: 2026-12-03}
sources:
  - resource: "opencode://ses_dc269c9acffeI079cyfn5Zyyau"
    title: Record absolute-path arguments as the one direct-selection exception to fragment matching, local-only with fail-closed destination checks
  - resource: "opencode://ses_df47fc663ffe4AkHusPfFEYLTT"
    title: Document project discovery concurrent with session lookup and the shared ranking rules
  - resource: opencode://ses_e3cf482d5ffeyD5hefdVDZGmbe
    title: Rebind the root contract's progression section to the 0.8.0 owned-attempt chart after the cutover
  - resource: opencode://ses_e3e3170d4ffeij7U00lUlwaZg7
    title: Establish the commissioned multi-root contract and core/API slice before surface integration
  - resource: opencode://ses_e3e1e7340ffeqbKYojX8Zvxx4L
    title: Implement the remaining CLI, environment, completion, SSH and consumer surfaces with acceptance evidence
  - resource: opencode://ses_e4e2be9c6ffe1NOXcKTwKGp6fj
    title: Parent commissions rotating Sol/G implementation after accepting the capability-ticket pitch
  - resource: /doc/entry/README.md
    title: Retained eight-stage supplied-facts graph and session-first guard
  - resource: /design/entry/ticket-surface0.gpt6a.md
    title: Accepted commission and pre-coding duplicate, configuration and destination decisions
  - resource: /design/entry/architecture0.gpt61sol.md
    title: Preserve native facts, immutable replay and the observation boundary
  - resource: /doc/consumer/term-preserver.md
    title: Actual embedded caller owns explicit launch policy and transport
---

# Ordered roots, not implicit priority

Work anchor: `tta-project-roots`. This declaration preceded implementation:
declared in commit `3247ce5e` before code, implemented by the establishing
slice `89c70249` (core policy and observer/API coherence) and completed by the
integration slice — repeated CLI roots, the `TTA_ROOTS` environment layer,
identity-aware Zsh completion with qualified selectors, target-local SSH
acceptance, the external-rekon multi-root boundary and the consumer's local
plural adoption. The [integration checkpoint](/design/entry/project-roots1.glm53max.md)
records the final verification; the sections below are the delivered contract.

## Input contract

The final command surface is repeated `--root PATH`, preserving occurrence order:

```sh
tta --root /work/personal --root /work/team project
tta --root /work/personal --root /work/team @2/project
tta --root /work/personal --root /work/team --scaffold=mine @2/new-project
```

One active layer replaces the entire list, never appends to a lower layer:
**repeated `--root` > `TTA_ROOTS` > `TTA_ROOT` > `PROJECTS_DIR` > `$HOME/src`.**
`TTA_ROOTS` is a JSON array of nonempty path strings, e.g.
`TTA_ROOTS='["/work/personal","/work/team"]'`. An active empty array, non-array,
empty element or malformed JSON is an error. Empty environment strings remain
unset. JSON avoids splitting valid paths at colons or spaces. No new roots table
is added to the scaffold registry. One `--root`, `TTA_ROOT`, and the dtachment
`PROJECTS_DIR` convention retain their existing meaning.

Relative explicit roots, `TTA_ROOTS` and `TTA_ROOT` are frozen against invocation
cwd. Relative `PROJECTS_DIR` is HOME-relative; its absolute form needs no HOME.
No embedded tilde/variable expansion. No available default root yields an empty
list, which allows session-only matching. Invalid active configuration fails
before lookup, but a session can match without configured roots or HOME.

One deliberate exception records where a second path grammar **does** exist
now: an argument that is already an absolute path (the shell expanded
`~/ff` or `${HOME}/ff`; tta never expands) selects that directory directly
with no root inventories. An exact session named the path's basename binds
existing work; otherwise the path must resolve to an existing directory and a
new session is named after its basename, entering through the given spelling.
A missing or non-directory path fails closed and never scaffolds: the argument
is an explicit destination, not a fragment. Path arguments are local-only;
SSH attempts reject them before any read. Root-inventory matching is
unchanged for every other input.

SSH uses **target-local** environment, cwd and HOME for the same layering. Explicit
caller roots replace target defaults and are resolved on the target. Caller-host
`TTA_ROOTS`, `TTA_ROOT`, `PROJECTS_DIR` and HOME never become SSH defaults.

## Matching, physical identity and selectors

1. Observe tmux sessions and the scoped project roots concurrently. An exact
   session name or alias wins regardless of project results.
2. `@N/FRAGMENT` selects the **one-based configured root slot**
   N. It is an explicit project selector, not a new session alias. N must be in
   range and FRAGMENT a nonempty immediate basename. Numeric `@N/` syntax is
   reserved for project matching; it does not rewrite the literal session input.
   Other slash-bearing inputs are not arbitrary filesystem traversal: an
   absolute-path argument is the one recorded direct-selection form (see the
   input contract above), and for ambiguous basenames an explicit `@N/name`
   selector remains the disambiguation API.
3. Unqualified matching observes every configured root in order. A qualified
   selector observes only its selected root. Any required observation failure
   stops; an inaccessible root is never an empty root or permission to scaffold.
4. Rank entry basenames using literal, case-sensitive exact, prefix, then
   substring matching **across all observed roots**; shorter names win within
   a class, and equal ranks favor sessions. Collapse tied project winners by
   their observed canonical physical directory. Different physical directories
   remain ambiguous even with identical basenames. Errors offer `@N/name`
   selectors. Root order is presentation and deterministic representative order,
   **not first-root-wins priority**.
5. Inventories retain configured/requested root, physical root, entry basename
   and physical entry directory. Selected project provenance retains every
   observed route to the physical winner, including aliases. Repeated roots,
   symlinked roots and child symlinks can therefore identify one candidate without
   losing their routes. Overlapping roots are not recursively scanned: a parent
   entry and a nested root's children are separate immediate entries unless their
   observed physical directory is actually equal. Bind-mount/inode equivalence is
   not inferred from canonical path equality.

Launch uses the first winning entry route in configured-root order, then basename
order; its basename remains the default session name. Provenance exposes physical
identity separately. Inventory order within a directory must not affect a winner.
Duplicate-name projects still create ordinary basename sessions: if that name is
already live, unqualified entry returns to it. To create the other project's
session deliberately, use its qualified selector and a distinct `--session-name`;
session collision guards still apply. No inferred directory-to-live-session map.

Completion must use the same pure inventory/identity helpers. It offers ordinary
basenames only when launch can select them unambiguously, and qualified selectors
for ambiguous basenames (qualified alternatives may also be offered for all
entries). Session aliases remain independently available and win equal-ranked
launch matches. Line-oriented completion still omits control characters and shell-escapes
insertions. `@N/name` allows wildcard/substring filtering by its basename without
pretending `name` alone is unique.

## Safe scaffold destination

A miss with an active generator is not a destination decision. `@N/new-name`
explicitly selects that root. Unqualified creation is allowed only when all
observed root slots refer to **one physical root**; otherwise fail with an
actionable destination-ambiguity error offering `@N/new-name`. List order never
authorizes creation in the first root. There is no implicit create-root default,
and `--dir` remains pane cwd, not project destination.

Validate the new name and tmux session name/collision before asking for destination
absence. Observe the exact physical-root/name path with lstat semantics; present
files and dangling symlinks fail. Only supplied absence can authorize a Create
selection. Its provenance records the selected configured slot and physical root.
Generator planning and mutation retain their existing short-circuit boundaries.

## Progression and diagrams

The [entry chart](/doc/entry/README.md#the-executable-chart) owns this
progression: `select.candidates_read` parses optional `@N/` qualification and
issues the session request and each scoped root request in one batch. The host
runs the project reads in parallel with the session read. `select.candidates_rank`
joins the results and applies the match and identity guards. Native paths,
inventory and provenance never enter machine serialization.

The existing argument-filtered observation policy is preserved: launch inventories
inspect matching basenames, while completion requests an empty filter. Physical
provenance covers every supplied route to a selected project, not undiscovered
aliases elsewhere on the filesystem. Failure inspecting a required matching entry
stops; unrelated broken symlinks do not poison fragment-specific discovery.

```mermaid
flowchart TD
    sessionGuard["Session resolution ? on original argument"] --> sessionHit{"Existing selection?"}
    sessionHit -->|Yes| existing["Existing-work planning; no root observation"]
    sessionHit -->|No| scope["Parse optional @N/fragment; determine required root slots"]
    scope --> rootFacts{"All required inventories supplied?"}
    rootFacts -->|No| observeRoot["Request next root; observe requested root + physical root + physical entries"]
    observeRoot --> rootFacts
    rootFacts -->|Yes| rank["Shortest basename ranking → physical winner collapse ?"]
    rank --> projectHit{"Unique physical project?"}
    projectHit -->|Yes| project["Select deterministic entry route; retain all observed provenance"]
    projectHit -->|No match| scaffold{"Generator active?"}
    scaffold -->|No| missing["Missing error"]
    scaffold -->|Yes| destinationGuard["Guard explicit slot OR one physical root; safe name + collision ?"]
    destinationGuard --> destination["Observe exact physical-root/name absence; present/error stops"]
    destination --> create["Create selection; then generator/defaults/plan stages"]
```

## Acceptance and handoff

Core tests cover cross-root shortest matching, actionable duplicate ambiguity,
physical alias collapse and provenance, ordered deterministic routes, rootless
session hits, qualified selection, wrong-root replies, and destination ambiguity
before any absence/defaults/mutation request. Local and emitted-probe inventories
agree about canonical identity, symlinks, empty roots and failures. The
integration slice added: repeated CLI roots with whole-layer environment
precedence (invalid lower layers ignored by explicit roots, invalid active
layers failing before lookup), identity-aware completion offering bare names
only for physically unique winners plus qualified `@N/name` selectors through
real Zsh PTYs, actual target-local SSH `TTA_ROOTS`/explicit-override/qualified
creation checks with real terminals, the external `rekon` adapter failing
closed for multi-root creation, and the term-preserver consumer's local plural
environment/completion adoption.

The [establishing checkpoint](/design/entry/project-roots0.gpt61sol.md) records
the core slice; the [integration checkpoint](/design/entry/project-roots1.glm53max.md)
records the delivered surfaces and verification. The legacy external `rekon`
adapter boundary is implemented as the parent's decision: safe multi-root
**generation** fails closed for that adapter — the name-only script ignores the
chosen root — while `rekon-native` receives and honors the root. Changing that
adapter's real destination contract remains the alternative to the guard.
