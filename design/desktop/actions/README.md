---
type: Index
title: Desktop actions from Vicinae
description: TTA-hosted inquiry into completing desktop commands, finding a service that can act, and sharing activity views across clients.
resource: /design/desktop/actions/README.md
status: research
author: model:openai/gpt-6.2-astra
date: 2026-11-24
sources:
  - resource: "opencode://ses_df42fc2f4ffe77hxWU8eTiLYHJ"
    title: Commission three grouped Terra High inquiries and bring the desktop-action threads together in TTA
  - resource: /doc/consumer/term-preserver.md
    title: Earlier consumer using TTA's catalog for completion while owning its terminal handoff
  - resource: /design/desktop/vicinae0.gpt62sol.md
    title: Earlier investigation of Vicinae as a source of window-backend precedents
---

# Desktop actions from Vicinae

What should happen when someone opens Vicinae, types part of a workspace name,
and chooses it? This is the first case. Moving a window relative to another
and asking where today's time went are two others. They put different demands
on the same interaction: choose a target, then get a result from the utility
that knows what the choice means.

**[Read the synthesis: From shell candidates to Vicinae actions](actions0-syn0.gpt62a.md)**
for the first picker, the existing no-stdio oracle, and suggested ticket homes.
The [CLI trial](/verification/trials/vicinae-selectors/README.md) shows why
copying a selector and opening an exact workspace are different operations.

## Three questions for the first inquiry

| Question | Why these belong together | What the answer must identify |
| --- | --- | --- |
| What can the launcher complete and run today? | TTA has a mature shell and terminal workflow; Zooming Kittens has desktop quick actions under development. WinState may already serve them as a library. | The real source of suggestions, what Vicinae supplies itself, and a first action whose outcome can be checked. |
| How do two local processes learn what they can do together? | Handle-Off invocation, private pipes, Open Screen rendezvous and Endpoint Fabric address different parts of establishing a useful connection. | An exchange that keeps the caller's terminal, the role of peer identity and authority, and what is specific to a remote transport. |
| Who can answer an activity query, and what should cross the boundary? | The Umbriations GUI, a CLI and a launcher can ask the same time question. Resident memory, restart checkpoints, columnar exchange and historical storage satisfy different readers. | The current owner of truth, a bounded answer and its freshness, and evidence that would justify Arrow, Lance or a catalog. |

All three Terra High reports are available independently:

- [Launcher and completion](launcher0.gpt61t.md): real CLI inventories, Vicinae argument and view APIs, TTA terminal entry and source focus for placement.
- [Local actions and peer discovery](peers0.gpt61t.md): Handle-Off lineage, explicit local connections, service introspection and the status of Endpoint Fabric.
- [Activity materialization and data exchange](data0.gpt61t.md): current projection and cache limits, a shared query owner, and how to compare Arrow, Parquet and Lance on the same workload.

Two precedents help interpret the results. The [term-preserver consumer account](/doc/consumer/term-preserver.md)
shows an existing consumer using a read-only catalog while owning its terminal.
The [previous Vicinae inquiry](../vicinae0.gpt62sol.md) studied how its window
switcher reaches a compositor; the question here is how *our* actions appear
inside its launcher.
