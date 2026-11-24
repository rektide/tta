---
type: ResearchNote
title: Local action invocation, resource handoff, and peer fabrics
description: Evidence-led boundaries and a minimal local interaction for TTA action providers, with optional peer discovery and transport.
resource: /design/desktop/actions/peers0.gpt61t.md
status: draft
generated: { by: "model:openai/gpt-6.1-terra#high", at: 2026-11-24 }
sources:
  - { resource: "opencode://ses_df42e9711ffebBN3jpxB4apaEO", title: "Independent local invocation and peer-fabric investigation and synthesis" }
  - { resource: "https://github.com/rektide/handle-off/blob/1b3cdd4b6e75fa1648fb23f1353854f36686dc4c/README.md", title: "Handle-off implemented capabilities and limits at inspected revision" }
  - { resource: "https://github.com/rektide/handle-off/blob/0485727/clid-client/src/lib.rs", title: "Historical clid datagram invocation and stdio transfer" }
  - { resource: "https://github.com/rektide/osp-endpoint/blob/8cc1360f875a52f26f794a11b4e81a848e7a8b30/README.md", title: "Design-only Endpoint Fabric and provisional EFP name" }
  - { resource: "https://github.com/rektide/openscreendoor/blob/82a36c48a07f6de0dc9ee394a45e2c481a4a4bfa/crates/osd-daemon/src/runtime.rs", title: "OSD startup implementation and explicit no-bind boundary" }
  - { resource: "https://github.com/youtube/openscreen-rs/tree/f8bfc2ce62ed71bdcc8cea1d1c8fdf55dca696f5", title: "OpenScreen Rust prototype source tree" }
  - { resource: "https://github.com/w3c/openscreenprotocol/tree/af86b9e03dfebbc8036ccc28021d3b63487854f2", title: "Open Screen Protocol source at inspected revision" }
  - { resource: "https://github.com/varlink/varlink.github.io/blob/974ce5184b0a60c13fd59a9ba86087aec82495bc/Service.md", title: "Varlink service introspection interface" }
  - { resource: /.beads/issues.jsonl, title: "TTA working snapshot of tracked scope, including entry and optional remote carrier" }
  - { resource: /session/launcher/src/entry/action.rs, title: "TTA semantic bound actions are distinct from public remote action APIs" }
---

# Local action invocation and peers

## Finding and recommendation

An action provider can be a library or an explicitly addressed local service;
**it does not need stdio, descriptor handoff, a network stack, peer discovery,
or Endpoint Fabric**. Start with one actual consumer and a local interface that
exposes read/list and invocation separately. Consider a Varlink service over an
AF_UNIX stream when runtime interface description is useful. A passed fresh
socketpair is an alternative bootstrap, not a prerequisite. Discovery, identity,
capability description, authorization and transport are independent choices.
The public action contract is TTA/provider work; generic descriptor movement
is handle-off work; discovery, trust and session composition are peer/fabric
work. These are recommendations, not implemented contracts or ticket approval.

Scope: source and saved ticket snapshots only; no live services, interoperability
tests, code changes, ticket mutations, or same-wave peer outputs. Revision links
identify inspected commits, not proof that those commits are published remotely.
The TTA ticket snapshot was already modified in the shared working copy; it is
not necessarily the live beads database. Check native tracking before decisions.

## Lineage: passing an invocation is not a service protocol

The historical [prefork demo README](https://github.com/rektide/handle-off/blob/5994df2/README.md)
describes a small client passing command, args, cwd and descriptors to a daemon,
then terminating. By [clid's client at `0485727`](https://github.com/rektide/handle-off/blob/0485727/clid-client/src/lib.rs),
the serialized execution context and descriptors 0, 1, 2 travel in a Unix
datagram using `send_with_fd`; the historical
[review](https://github.com/rektide/handle-off/blob/1b3cdd4b6e75fa1648fb23f1353854f36686dc4c/REVIEW-0.md)
describes rkyv, daemon registry dispatch and missing local authentication. The
present README explicitly calls clid, renamed from prefork, retired and not a
compatibility constraint. I found no substantiated separate “RFD” named lineage
in the inspected local history; RPC is a useful description of the request/dispatch
idea, not evidence that this prototype implemented a general RPC standard.

The [current toolkit](https://github.com/rektide/handle-off/blob/1b3cdd4b6e75fa1648fb23f1353854f36686dc4c/README.md)
implements distinct native argv/env/cwd snapshots, stdio roles, handles/bundles,
datagram `SCM_RIGHTS`, sample correlated bundle delivery, rendezvous, and
optional manager custody and handover. `local` is only invocation plus stdio;
the [local example](https://github.com/rektide/handle-off/blob/1b3cdd4b6e75fa1648fb23f1353854f36686dc4c/examples/local/src/main.rs)
calls an in-process handler, not a ready-made remote command service. The
[rights primitive](https://github.com/rektide/handle-off/blob/1b3cdd4b6e75fa1648fb23f1353854f36686dc4c/handles/unix-rights/src/lib.rs)
transfers descriptors, not a portable numeric FD identity. `SCM_RIGHTS` gives
the receiver another reference to an open file description; lifetime and
shared offsets/flags matter. A returned delivery ACK does not prove an action
ran or that execution authority transferred.

Systemd fdstore retains resources for a managed unit across supported lifecycle
events; it is not a general invocation broker or arbitrary fetch-by-name API.
Keeping an FD is not keeping handler state, exactly-once action semantics, or
authority to execute. See [custody boundaries](https://github.com/rektide/handle-off/blob/1b3cdd4b6e75fa1648fb23f1353854f36686dc4c/design/fd-handoff/systemd-native-adoption0.gpt6a.md)
and [cooperative lifecycle](https://github.com/rektide/handle-off/blob/1b3cdd4b6e75fa1648fb23f1353854f36686dc4c/design/fd-handoff/lifecycle0.gpt6a.md).
No fdstore or systemd is needed for a normal local service.

The [sample resolver](https://github.com/rektide/handle-off/blob/1b3cdd4b6e75fa1648fb23f1353854f36686dc4c/rendezvous/local/src/lib.rs)
selects unverified candidates from configured sources. A path is a locator, not
an authenticated principal, running service, or authority; an already-connected
endpoint can bypass resolution. OS credentials and protected directory policy
can support local authorization, but same UID is not proof of application
identity or user intent, particularly with untrusted same-user processes.

## The actual Endpoint Fabric and adjacent implementations

The user's Endpoint Fabric is [osp-endpoint](https://github.com/rektide/osp-endpoint/blob/8cc1360f875a52f26f794a11b4e81a848e7a8b30/README.md):
its README explicitly says **design project, not working implementation**;
Endpoint Fabric Protocol (EFP) is an earlier, provisional name and its
identifiers provisional. Its model separates create/find/setup/connect control
from native data planes. The [composition draft](https://github.com/rektide/osp-endpoint/blob/8cc1360f875a52f26f794a11b4e81a848e7a8b30/design/endpoint-composition/draft0.gpt56axh.md)
proposes actionable endpoint handles, discovery modules and projections; it does
not demonstrate an operational directory or bridge. An endpoint descriptor is
not itself a grant; a capability returned after policy can be actionable. A
provider can offer an existing service without owning or deleting it.

| Layer | Evidence and limitation |
| --- | --- |
| Rendezvous/discovery | OSD's [`discovery.rs`](https://github.com/rektide/openscreendoor/blob/82a36c48a07f6de0dc9ee394a45e2c481a4a4bfa/crates/osd-osp/src/discovery.rs) defines `_openscreen._udp.local.` mDNS records, host, port, fingerprint, metadata version and auth token; discovered records are explicitly untrusted. This locates candidates, not permission. |
| Connection and identity | OSD's [`transport.rs`](https://github.com/rektide/openscreendoor/blob/82a36c48a07f6de0dc9ee394a45e2c481a4a4bfa/crates/osd-osp/src/transport.rs) wraps Quinn QUIC/TLS, ALPN `osp`, fingerprint and SPAKE2; transport links are returned after authentication. Matching an advertised fingerprint alone is not independent trust in the advertiser; PSK provisioning and any identity/pairing policy remain decisive. |
| Enumeration and negotiation | [`negotiation.rs`](https://github.com/rektide/openscreendoor/blob/82a36c48a07f6de0dc9ee394a45e2c481a4a4bfa/crates/osd-peer/src/negotiation.rs) starts with no outbound capability until authenticated `agent-info`, resets on state-token change and tracks raw codes; its own comment says the current upstream decoder rejects unknown codes first. Extension storage exists but extension encoding is not yet defined. These are peer protocol capabilities, not a TTA action registry or permission to run an action. |
| Integration reality | OSD has implementation crates and tests for these seams, but [daemon startup](https://github.com/rektide/openscreendoor/blob/82a36c48a07f6de0dc9ee394a45e2c481a4a4bfa/crates/osd-daemon/src/runtime.rs) explicitly plans OSP and does **not** bind mDNS/QUIC or answer messages. Its [README](https://github.com/rektide/openscreendoor/blob/82a36c48a07f6de0dc9ee394a45e2c481a4a4bfa/README.md) is older about phases; use code for current boundary. No end-to-end daemon or TTA interop is established here. |

The archived [youtube/openscreen-rs prototype](https://github.com/youtube/openscreen-rs/tree/f8bfc2ce62ed71bdcc8cea1d1c8fdf55dca696f5)
contains discovery, mDNS, protocol and Quinn crates and calls itself experimental,
not production ready. OSD's [workspace manifest](https://github.com/rektide/openscreendoor/blob/82a36c48a07f6de0dc9ee394a45e2c481a4a4bfa/Cargo.toml)
instead points to `~/src/openscreen-rs-fingerprint`. The fingerprint and quic
directories have **no Git metadata of their own**: the apparent enclosing
`~/src` Git HEAD is not their revision. The inspected `openscreen-quinn/src/lib.rs`
has SHA-256 `7bf19400f2285bdad1fe6e58753c7a1b0bccd00953719517b46401411b172348`
in both copies and in the archive; this identifies that file only, not either
whole tree. OSD source's transport and negotiation claims above are scoped to
its pinned revision, not a claim that its external path dependency is immutable.
The [W3C source](https://github.com/w3c/openscreenprotocol/tree/af86b9e03dfebbc8036ccc28021d3b63487854f2)
is a protocol reference, not proof of conformance by either prototype.

**QUIC is not WebTransport.** OSP's Quinn QUIC connection with its own ALPN and
protocol framing is not automatically an HTTP/3 WebTransport session.
WebTransport additionally needs its HTTP/3 session/negotiation and stream and
datagram associations. A *virtual* local or remote WebTransport-shaped session
would be an adapter preserving declared stream, datagram, close and flow-control
semantics; it is not evidence of a real QUIC connection, nor a mandatory plugin
substrate. The fabric's [comparison](https://github.com/rektide/osp-endpoint/blob/8cc1360f875a52f26f794a11b4e81a848e7a8b30/doc/architecture/realization-comparison.md)
and [network analysis](https://github.com/rektide/osp-endpoint/blob/8cc1360f875a52f26f794a11b4e81a848e7a8b30/design/kubernetes-composition/gateway0.gpt56sxh.md)
distinguish these proposals and transport layers.

## Minimal non-stdio local-only interaction — a proposed slice

1. A separately running provider owns an AF_UNIX stream listener in a private
   runtime directory. An embedding host gives a consumer an **explicit socket
   path**; no scan, mDNS, daemon activation, internet or fabric is required.
   Optionally use the handle-off candidate resolver, then authenticate/authorize
   the connected peer under a declared policy. Avoid blindly unlinking an
   existing path; verify ownership and startup race handling.
2. The consumer connects and uses existing Varlink framing and the service's
   `org.varlink.service.GetInfo` and `GetInterfaceDescription` to learn the
   implemented interfaces and typed method/error definitions. These standard
   introspection methods and the service version are documented in [Varlink's
   service interface](https://github.com/varlink/varlink.github.io/blob/974ce5184b0a60c13fd59a9ba86087aec82495bc/Service.md).
   The service version is not automatically an action schema compatibility
   guarantee: choose a namespaced interface/version policy and reject unknown
   required versions. Static compiled IDL is a simpler alternative.
3. A **provider-defined** interface has read/list operations for offered action
   descriptors and an invoke operation with typed input, typed result and
   documented errors. No names or JSON envelope are claimed as an existing
   standard here. List is filtered according to policy, and invocation is
   independently authorized and validates target freshness. An introspected
   method or listed action is description, not authorization. Publicly callable
   means explicitly exported to the intended audience, not exposed to everyone.
4. Surface not-found, denied, unsupported-version, invalid-input, unavailable,
   and provider-specific failures distinctly. Disconnect or timeout after submit
   can mean **unknown outcome**, not safe automatic retry. For mutation, define
   idempotency/correlation only with an actual consumer requirement. Do not
   assert rollback or exactly-once. Bound messages and concurrency.
5. The provider owns listener, advertised action objects and cleanup of its own
   socket path; each side owns and closes its connection. Disconnect releases
   connection-scoped resources, not the underlying external application. A host
   must define shutdown/drain behavior and whether in-flight calls continue.

Varlink is one concrete candidate, not a selected dependency: its
[interface definition](https://github.com/varlink/varlink.github.io/blob/974ce5184b0a60c13fd59a9ba86087aec82495bc/Interface-Definition.md)
specifies methods, types and errors; introspection tells what a service claims,
not action permission or provider discovery. D-Bus with introspection and a
session bus is another plausible desktop-native comparison, but bus naming,
activation and policy are extra choices not evaluated in this inquiry. Plain
JSON-RPC is viable with a separately agreed schema/introspection and framing,
but does not supply the Varlink IDL merely by using JSON. No standard grants
TTA-specific action semantics automatically.

If the client needs a dedicated full-duplex reply channel after a datagram
handoff, create a **fresh socketpair**, keep one end, and pass the other via
SCM_RIGHTS; use a defined stream protocol such as Varlink on that connection.
Two unidirectional pipes also work for one-way channels, with explicit framing,
EOF, cancellation, ownership and inheritance rules. This is not the original
stdio and neither is needed for an explicitly addressed service. Validate the
association between request and FD, reject truncation, close both ends on error,
and handle ambiguous delivery; an FD is a capability whose delegation policy
must be explicit. No current handle-off example proves this particular complete
action interaction.

## Existing work and possible scopes

The handle-off working snapshot, based on its [committed tracking snapshot](https://github.com/rektide/handle-off/blob/1b3cdd4b6e75fa1648fb23f1353854f36686dc4c/.beads/issues.jsonl),
has a local modification and already records `handoff-direct-rendezvous`, `handoff-direct-rights`,
`handoff-cli-local`, `handoff-cli-continuity`, `handoff-completion-introspection`,
`handoff-varlink-research`, `handoff-varlink-adapter`, and
`handoff-varlink-interop`. The first group concerns primitives/CLI; the latter
three are open Varlink research/adapter work, not a shipped bridge. Avoid
duplicating them. `handoff-coordination-compatibility` concerns application
handover compatibility; it should not be casually equated with a peer action
capability directory.

The [osp-endpoint snapshot](https://github.com/rektide/osp-endpoint/blob/8cc1360f875a52f26f794a11b4e81a848e7a8b30/.beads/issues.jsonl)
already has open `osp-endpoint-fabric-domain`, `-webtransport`, `-native`,
`-osp`, and `osp-varlink-webtransport-{introspection,bridge,wire}`. Some old
ticket language calls OSP-over-WebTransport the baseline; reconcile against the
newer README's separate independent fabric/optional OSP posture before use.
TTA's `tta-entry-attempt` and its action/binding implementation already own
native entry decisions; `tta-launch-backends-remote-carrier` is explicitly
optional and concerns a stale remote CLI contract, not peer discovery. Neither
is evidence of a public action service. These are overlap checks, not a claim
that no relevant ticket exists in every store.

Possible bounded work, only if commissioned:

| Owner / candidate | Proof or deferral trigger |
| --- | --- |
| TTA: local action interface and two-process consumer | Specify read/list/invoke, audience, version, failures, ownership and fresh binding; test allowed/denied, stale target, disconnect ambiguity and no stdio/network. Defer generic registry until a real second provider needs it. |
| handle-off: optional connected-FD example | Extend existing Varlink research/interop only if a consumer needs delegated socketpair or arbitrary resource transfer. Prove FD association, CLOEXEC, malformed/truncated paths and close behavior. Do not make a JSON action protocol or manager custody core dependencies. |
| peer/OSD: authenticated action adapter | Only when a peer must actually call an exported action; bridge identities to policy, preserve protocol capability floor and state-token resets, and test no authorization from advertisement. Requires real daemon/network integration, not just model tests. |
| osp-endpoint: optional directory/projection | Only when multiple independently owned endpoints or remote/local projection justify it. Prove actual Varlink list/invoke and revocation through the chosen binding, identity mapping and cleanup; reuse existing tickets. Defer WebTransport, virtual sessions and generalized fabric for purely local use. |

No change here commits the project to a transport, daemon, identity system,
schema, ticket, or remote peer. A future source-bound interop test should record
both revisions and actual transport and trust configuration.
