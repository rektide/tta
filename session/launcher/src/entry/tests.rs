use super::*;
use action::{BoundOperation, EntryDecision};
use protocol::{DestinationEvidence, RootSlot};
use select::{MatchReason, WorkspaceKey};
use std::error::Error as _;
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use tta_command::{Expression, Handoff};

fn invocation(selector: &str) -> Invocation {
    invocation_roots(selector, Vec::new())
}

fn invocation_roots(selector: &str, roots: Vec<PathBuf>) -> Invocation {
    Invocation {
        context: SuppliedContext {
            host: "supplied:test-host".into(),
            cwd: "/does/not/need/to/exist".into(),
            socket: crate::socket::Resolved::path("/no/socket/read/by/core"),
            program: "tmux".into(),
            config: None,
            client: ClientEntry::AttachTerminal,
        },
        intent: EntryIntent {
            selector: selector.into(),
            view: ViewPreference::Auto,
            satellite_prefix: "view-".into(),
            view_directory: None,
            roots,
            session_name: None,
            startup: Vec::new(),
            directory: None,
            window: InitialWindow::default(),
        },
        registry: crate::scaffold::Config::parse(None, None).unwrap(),
        generator: crate::scaffold::Choice::Off,
    }
}

fn session(id: u32, name: &str, group: Option<&str>) -> crate::Session {
    crate::Session {
        id: format!("${id}").parse().unwrap(),
        name: name.into(),
        group: group.map(str::to_owned),
        attached: 1,
        metrics: Default::default(),
    }
}

fn orphan() -> crate::Session {
    session(42, "view-project-42", Some("project"))
}

fn acquired() -> EntryAttempt {
    EntryAttempt::acquire(context::Acquisition {
        scope: context::Scope {
            origin: context::Origin::Ssh {
                host: "supplied:no-host-I/O".into(),
                setup: crate::target::TargetSetup::default(),
            },
            cwd: None,
        },
        overrides: context::Overrides {
            satellite_prefix: Some("view-".into()),
            ..Default::default()
        },
        intent: EntryIntent::selector("project"),
        default_scaffold: "false".into(),
    })
    .unwrap()
}

#[test]
fn acquisition_is_in_the_same_attempt_and_exact_setup_echo_is_checked_before_consumption() {
    let mut attempt = acquired();
    let pending = request(&attempt);
    assert!(matches!(pending.kind, ReadKind::TargetContext));
    assert!(attempt.snapshot().target.is_none());
    for change in 0..3 {
        let mut wrong = pending.clone();
        match change {
            0 => wrong.scope.cwd = Some("/wrong".into()),
            1 => {
                let context::Origin::Ssh { setup, .. } = &mut wrong.scope.origin else {
                    panic!()
                };
                setup.login = true;
            }
            _ => {
                let context::Origin::Ssh { host, .. } = &mut wrong.scope.origin else {
                    panic!()
                };
                *host = "wrong".into();
            }
        }
        let before = attempt.snapshot();
        assert!(matches!(
            attempt.advance(Event::Observed(ReadCompletion {
                request: wrong,
                result: Ok(Observation::Registry(None))
            })),
            Err(ProtocolError::ReadMismatch { .. })
        ));
        assert_eq!(attempt.snapshot().journal, before.journal);
        assert_eq!(request(&attempt), pending);
    }
    supply_observation(
        &mut attempt,
        Ok(Observation::Context(context::Facts {
            cwd: "/poison/path/no-core-read".into(),
            uid: 4321,
            environment: Default::default(),
        })),
    );
    let registry = request(&attempt);
    assert!(matches!(registry.kind, ReadKind::Registry { path: None }));
    assert_eq!(registry.scope.cwd, Some("/poison/path/no-core-read".into()));
    let context::Origin::Ssh { setup, .. } = &registry.scope.origin else {
        panic!()
    };
    assert_eq!(setup.cwd, registry.scope.cwd);
    supply_observation(&mut attempt, Ok(Observation::Registry(None)));
    assert!(matches!(request(&attempt).kind, ReadKind::Sessions { .. }));
    supply(&mut attempt, vec![orphan()]);
    assert!(matches!(plan(&attempt).decision(), EntryDecision::OpenView { .. }));
    assert_eq!(plan(&attempt).target().client, ClientEntry::AttachTerminal);
}

#[test]
fn acquired_registry_error_precedes_sessions_and_physical_endpoint_mismatch_stops() {
    let mut attempt = acquired();
    supply_observation(
        &mut attempt,
        Ok(Observation::Context(context::Facts {
            cwd: "/target".into(),
            uid: 1,
            environment: Default::default(),
        })),
    );
    supply_observation(&mut attempt, Ok(Observation::Registry(Some("invalid registry".into()))));
    assert!(matches!(stopped(&attempt).1, EntryError::Registry(_)));
    assert!(!reads(&attempt).iter().any(|r| matches!(r.kind, ReadKind::Sessions { .. })));

    let mut attempt = EntryAttempt::acquire(context::Acquisition {
        scope: context::Scope {
            origin: context::Origin::Local { host: "local".into() },
            cwd: None,
        },
        overrides: context::Overrides {
            socket: Some(crate::socket::Selection::Path("/chosen".into())),
            ..Default::default()
        },
        intent: EntryIntent::selector("work"),
        default_scaffold: "false".into(),
    })
    .unwrap();
    supply_observation(
        &mut attempt,
        Ok(Observation::Context(context::Facts {
            cwd: "/target".into(),
            uid: 1,
            environment: [("TMUX".into(), "/current,1,1".into())].into(),
        })),
    );
    assert!(matches!(request(&attempt).kind, ReadKind::EndpointIdentity { .. }));
    supply_observation(
        &mut attempt,
        Ok(Observation::EndpointIdentity {
            current: "/physical/a".into(),
            selected: "/physical/b".into(),
        }),
    );
    assert_eq!(stopped(&attempt).0, "endpoint_read");
    assert!(matches!(stopped(&attempt).1, EntryError::Context(_)));
}

#[test]
fn supplied_context_and_acquired_scope_follow_the_same_frozen_target_contract() {
    let input = invocation("project");
    let scope = context::Scope {
        origin: context::Origin::Ssh {
            host: input.context.host.clone(),
            setup: crate::target::TargetSetup {
                cwd: Some(input.context.cwd.clone()),
                ..Default::default()
            },
        },
        cwd: Some(input.context.cwd.clone()),
    };
    let attempt = EntryAttempt::start_at(input, scope.clone()).unwrap();
    assert_eq!(request(&attempt).scope.as_ref(), &scope);
    let mut mismatch = scope.clone();
    mismatch.cwd = Some("/other".into());
    assert!(matches!(EntryAttempt::start_at(invocation("project"), mismatch), Err(InputError::Target(_))));
    let mut input = invocation("project");
    input.context.client = ClientEntry::SwitchWithinServer;
    assert!(matches!(EntryAttempt::start_at(input, scope), Err(InputError::Target(_))));
}

/// A root inventory observation: requested spelling, observed physical root
/// and immediate entries with their canonical directories.
fn inventory(requested: &str, physical: &str, entries: &[(&str, &str)]) -> crate::ProjectInventory {
    crate::ProjectInventory {
        requested_root: requested.into(),
        root: physical.into(),
        entries: entries
            .iter()
            .map(|(name, directory)| crate::ProjectEntry {
                name: (*name).into(),
                directory: (*directory).into(),
            })
            .collect(),
    }
}

fn request(attempt: &EntryAttempt) -> ReadRequest {
    match attempt.waiting() {
        Waiting::Read(request) => request.clone(),
        _ => panic!("expected read: {:?}", attempt.snapshot()),
    }
}

fn supply_observation(attempt: &mut EntryAttempt, result: Result<Observation, ObservationFailure>) {
    attempt
        .advance(Event::Observed(ReadCompletion {
            request: request(attempt),
            result,
        }))
        .unwrap();
}

fn supply(attempt: &mut EntryAttempt, sessions: Vec<crate::Session>) {
    supply_observation(attempt, Ok(Observation::Sessions(SessionInventory::Present(sessions))));
}

fn supply_project(attempt: &mut EntryAttempt, observed: crate::ProjectInventory) {
    supply_observation(attempt, Ok(Observation::Projects(observed)));
}

fn plan(attempt: &EntryAttempt) -> &action::EntryPlan {
    match attempt.waiting() {
        Waiting::Planned(plan) => plan,
        _ => panic!("expected plan: {:?}", attempt.snapshot()),
    }
}

fn deliver(attempt: &mut EntryAttempt) {
    attempt.advance(Event::Deliver(Delivery::Export)).unwrap();
}

fn export(attempt: &mut EntryAttempt, sessions: Vec<crate::Session>) -> &action::ExportedAction {
    deliver(attempt);
    supply(attempt, sessions);
    match attempt.waiting() {
        Waiting::Finished(AttemptOutcome::Exported(exported)) => exported,
        _ => panic!("expected export: {:?}", attempt.snapshot()),
    }
}

/// Deliver a new-work plan: fresh session inventory, then the binding
/// evidence read (route identity or destination absence) it requires.
fn export_new_work(attempt: &mut EntryAttempt, sessions: Vec<crate::Session>, evidence: Observation) -> &action::ExportedAction {
    deliver(attempt);
    supply(attempt, sessions);
    // Scaffolds first answer the fresh creation-root identity read; the root
    // is verified unchanged before the destination lstat is requested.
    let pending = request(attempt);
    if let ReadKind::CreationRootIdentity { expected, .. } = &pending.kind {
        supply_observation(attempt, Ok(Observation::ProjectIdentity(expected.clone())));
    }
    supply_observation(attempt, Ok(evidence));
    match attempt.waiting() {
        Waiting::Finished(AttemptOutcome::Exported(exported)) => exported,
        _ => panic!("expected export: {:?}", attempt.snapshot()),
    }
}

fn stopped(attempt: &EntryAttempt) -> (&str, &EntryError) {
    match attempt.waiting() {
        Waiting::Finished(AttemptOutcome::Stopped { boundary, cause, .. }) => (boundary, cause),
        _ => panic!("expected stopped: {:?}", attempt.snapshot()),
    }
}

/// The root-inventory project of a StartProject decision; path-mode
/// decisions have their own journeys.
fn inventory_project(decision: &EntryDecision) -> &action::ProjectRef {
    let EntryDecision::StartProject {
        project: action::ProjectSelection::Inventory(project),
        ..
    } = decision
    else {
        panic!("inventory project decision: {decision:?}")
    };
    project
}

fn controls(attempt: &EntryAttempt) -> Vec<ControlEvent> {
    attempt
        .journal
        .iter()
        .filter_map(|record| match record {
            AttemptRecord::Control(event) => Some(*event),
            _ => None,
        })
        .collect()
}

fn reads(attempt: &EntryAttempt) -> Vec<&ReadRequest> {
    attempt
        .journal
        .iter()
        .filter_map(|record| match record {
            AttemptRecord::ReadIssued(request) => Some(request),
            _ => None,
        })
        .collect()
}

#[test]
fn orphan_only_work_reaches_one_exported_queue_with_no_filesystem_request() {
    let mut attempt = EntryAttempt::start(invocation("project")).unwrap();
    let selection_request = request(&attempt);
    assert_eq!(selection_request.sessions_purpose(), SessionReadPurpose::Selection);
    supply(&mut attempt, vec![orphan()]);
    let plan = plan(&attempt);
    assert_eq!(plan.selection_request(), &selection_request);
    let EntryDecision::OpenView { work, .. } = plan.decision() else {
        panic!("outside auto must open a view")
    };
    assert_eq!(work.key, WorkspaceKey::Group("project".into()));
    assert_eq!(work.anchor.id, orphan().id);
    assert_eq!(work.matched_by, MatchReason::Alias { name: "project".into() });
    assert_eq!(work.observation, selection_request.id);
    let selection_plan = plan.clone();
    attempt.advance(Event::Deliver(Delivery::Export)).unwrap();
    let binding_request = request(&attempt);
    assert_eq!(binding_request.sessions_purpose(), SessionReadPurpose::BindAction);
    assert_eq!(binding_request.target, selection_request.target);
    assert_eq!(binding_request.endpoint(), selection_request.endpoint());
    assert_ne!(binding_request.id, selection_request.id);
    supply(&mut attempt, vec![orphan()]);
    let Waiting::Finished(AttemptOutcome::Exported(exported)) = attempt.waiting() else {
        panic!("export")
    };
    assert_eq!(
        exported.shell,
        "'tmux' '-S' '/no/socket/read/by/core' 'new-session' '-d' '-s' 'view-project-1' '-t' '$42' ';' 'attach-session' '-t' '=view-project-1' ';' 'set-option' '-t' '=view-project-1:' 'destroy-unattached' 'keep-last'"
    );
    assert_eq!(exported.expression.steps().len(), 1);
    assert!(matches!(exported.action.operation(), BoundOperation::OpenView { name, .. } if name == "view-project-1"));
    assert_eq!(exported.action.binding_requests(), vec![&binding_request]);
    assert_eq!(attempt.snapshot().plan.as_ref(), Some(&selection_plan));
    assert_eq!(reads(&attempt), [&selection_request, &binding_request]);
    assert_eq!(
        controls(&attempt),
        [
            ControlEvent::Supplied,
            ControlEvent::Validated,
            ControlEvent::Observed,
            ControlEvent::Unique,
            ControlEvent::ViewPolicy { independent: true },
            ControlEvent::Prepared,
            ControlEvent::Export,
            ControlEvent::BindingObserved {
                evidence: machine::BindingEvidence::None
            },
            ControlEvent::Checked,
            ControlEvent::Bound { exported: true },
            ControlEvent::Exported
        ]
    );
}

fn assert_inert(attempt: &EntryAttempt) {
    let before = format!("{:?}", attempt.snapshot());
    for _ in 0..10 {
        let _ = attempt.waiting();
        assert_eq!(format!("{:?}", attempt.snapshot()), before);
    }
}

#[test]
fn every_inspection_boundary_is_inert_and_artifacts_materialize_once() {
    let mut attempt = EntryAttempt::start(invocation("project")).unwrap();
    assert_inert(&attempt);
    supply(&mut attempt, vec![orphan()]);
    assert_inert(&attempt);
    let address = plan(&attempt) as *const _;
    for _ in 0..10 {
        assert_eq!(plan(&attempt) as *const _, address);
    }
    attempt.advance(Event::Deliver(Delivery::Export)).unwrap();
    assert_inert(&attempt);
    supply(&mut attempt, vec![orphan()]);
    assert_inert(&attempt);
    for directive in [
        Directive::ValidateRegistry,
        Directive::RankCandidates,
        Directive::SettleView,
        Directive::PlanOpenView,
        Directive::CheckBinding,
        Directive::BindOperation,
        Directive::ExportAction,
    ] {
        assert_eq!(attempt.journal.iter().filter(|r| **r == AttemptRecord::Directive(directive)).count(), 1);
    }
}

#[test]
fn wrong_attempt_target_endpoint_purpose_program_or_sequence_never_advances() {
    let mut attempt = EntryAttempt::start(invocation("project")).unwrap();
    let other = EntryAttempt::start(invocation("project")).unwrap();
    let expected = request(&attempt);
    let foreign = request(&other);
    let mut variants = vec![foreign.clone()];
    let mut changed = expected.clone();
    changed.id = foreign.id;
    variants.push(changed);
    let mut changed = expected.clone();
    changed.target = foreign.target;
    variants.push(changed);
    let mut changed = expected.clone();
    changed.id.sequence += 1;
    variants.push(changed);
    let mut changed = expected.clone();
    let ReadKind::Sessions { endpoint, .. } = &mut changed.kind else {
        panic!("sessions kind")
    };
    endpoint.socket = "/other/socket".into();
    variants.push(changed);
    let mut changed = expected.clone();
    let ReadKind::Sessions { endpoint, .. } = &mut changed.kind else {
        panic!("sessions kind")
    };
    endpoint.target = foreign.target;
    variants.push(changed);
    let mut changed = expected.clone();
    let ReadKind::Sessions { purpose, .. } = &mut changed.kind else {
        panic!("sessions kind")
    };
    *purpose = SessionReadPurpose::BindAction;
    variants.push(changed);
    let mut changed = expected.clone();
    let ReadKind::Sessions { program, .. } = &mut changed.kind else {
        panic!("sessions kind")
    };
    *program = "different-tmux".into();
    variants.push(changed);
    let before = format!("{:?}", attempt.snapshot());
    for request in variants {
        let result = attempt.advance(Event::Observed(ReadCompletion {
            request,
            result: Ok(Observation::Sessions(SessionInventory::Present(vec![orphan()]))),
        }));
        assert!(matches!(result, Err(ProtocolError::ReadMismatch { .. })));
        assert_eq!(format!("{:?}", attempt.snapshot()), before);
    }
    assert!(matches!(attempt.advance(Event::Deliver(Delivery::Export)), Err(ProtocolError::NotPlanned)));
    assert_eq!(format!("{:?}", attempt.snapshot()), before);
    supply(&mut attempt, vec![orphan()]);
    assert!(matches!(attempt.waiting(), Waiting::Planned(_)));
}

#[test]
fn duplicate_and_stale_replies_are_rejected_at_plan_binding_and_finish() {
    let mut attempt = EntryAttempt::start(invocation("project")).unwrap();
    let initial = request(&attempt);
    supply(&mut attempt, vec![orphan()]);
    let reply = || {
        Event::Observed(ReadCompletion {
            request: initial.clone(),
            result: Ok(Observation::Sessions(SessionInventory::Absent)),
        })
    };
    let before = format!("{:?}", attempt.snapshot());
    assert!(matches!(attempt.advance(reply()), Err(ProtocolError::NoPendingRead)));
    assert_eq!(format!("{:?}", attempt.snapshot()), before);
    attempt.advance(Event::Deliver(Delivery::Export)).unwrap();
    let binding = request(&attempt);
    let before = format!("{:?}", attempt.snapshot());
    assert!(matches!(attempt.advance(reply()), Err(ProtocolError::ReadMismatch { .. })));
    assert!(matches!(attempt.advance(Event::Deliver(Delivery::Export)), Err(ProtocolError::NotPlanned)));
    assert_eq!(format!("{:?}", attempt.snapshot()), before);
    supply(&mut attempt, vec![orphan()]);
    let before = format!("{:?}", attempt.snapshot());
    assert!(matches!(
        attempt.advance(Event::Observed(ReadCompletion {
            request: binding,
            result: Ok(Observation::Sessions(SessionInventory::Absent))
        })),
        Err(ProtocolError::NoPendingRead)
    ));
    assert!(matches!(attempt.advance(Event::Cancel), Err(ProtocolError::Finished)));
    assert_eq!(format!("{:?}", attempt.snapshot()), before);
}

#[test]
fn ambiguity_is_a_native_guard_before_unique_or_empty_and_never_a_plan() {
    for sessions in [
        vec![orphan(), session(9, "view-project-9", Some("other"))],
        vec![session(1, "view-project-1", None), session(2, "view-project-2", None)],
    ] {
        let mut attempt = EntryAttempt::start(invocation("project")).unwrap();
        supply(&mut attempt, sessions.clone());
        let (boundary, error) = stopped(&attempt);
        assert_eq!(boundary, "candidates_rank");
        assert!(matches!(error, EntryError::Ambiguous { candidates, .. } if candidates.len() == 2));
        assert!(!controls(&attempt).contains(&ControlEvent::ProjectEmpty));
        assert!(!controls(&attempt).contains(&ControlEvent::Unique));
        assert!(attempt.snapshot().plan.is_none());
        assert!(attempt.snapshot().bound.is_none());
        assert_inert(&attempt);
    }
}

#[derive(Debug, thiserror::Error)]
#[error("incomplete observation at {path:?}")]
struct NativeReadFailure {
    path: std::path::PathBuf,
    #[source]
    source: std::io::Error,
}

#[test]
fn incomplete_reads_stop_natively_with_original_bytes_type_and_nested_source_chain() {
    for binding in [false, true] {
        let mut attempt = EntryAttempt::start(invocation("project")).unwrap();
        if binding {
            supply(&mut attempt, vec![orphan()]);
            attempt.advance(Event::Deliver(Delivery::Export)).unwrap();
        }
        let path = std::path::PathBuf::from(OsString::from_vec(b"/bad/\xff".to_vec()));
        attempt
            .advance(Event::Observed(ReadCompletion {
                request: request(&attempt),
                result: Err(ObservationFailure {
                    source: Box::new(NativeReadFailure {
                        path: path.clone(),
                        source: std::io::Error::from_raw_os_error(13),
                    }),
                }),
            }))
            .unwrap();
        let (boundary, error) = stopped(&attempt);
        assert_eq!(boundary, if binding { "binding_read" } else { "candidates_read" });
        let native = error.source().unwrap().source().unwrap().downcast_ref::<NativeReadFailure>().unwrap();
        assert_eq!(native.path, path);
        assert_eq!(native.source().unwrap().downcast_ref::<std::io::Error>().unwrap().raw_os_error(), Some(13));
        assert!(!controls(&attempt).contains(&ControlEvent::ProjectEmpty));
        assert_eq!(attempt.snapshot().plan.is_some(), binding);
        assert!(attempt.snapshot().bound.is_none());
        let AttemptOutcome::Stopped { cause: first, .. } = attempt.snapshot().outcome.unwrap() else {
            panic!()
        };
        let AttemptOutcome::Stopped { cause: second, .. } = attempt.snapshot().outcome.unwrap() else {
            panic!()
        };
        assert!(Arc::ptr_eq(&first, &second));
    }
}

#[test]
fn classified_absence_and_complete_empty_reach_project_scope_and_rootless_fallback_needs_roots() {
    for inventory in [SessionInventory::Absent, SessionInventory::Present(vec![])] {
        let mut attempt = EntryAttempt::start(invocation("project")).unwrap();
        attempt
            .advance(Event::Observed(ReadCompletion {
                request: request(&attempt),
                result: Ok(Observation::Sessions(inventory)),
            }))
            .unwrap();
        assert_eq!(stopped(&attempt).0, "candidates_rank");
        // A genuine session miss without configured roots is a typed scope
        // error, never absence or a fallback to creation.
        assert!(matches!(stopped(&attempt).1, EntryError::Discovery(source) if matches!(source, crate::ResolveError::MissingRoot)));
        assert!(!controls(&attempt).contains(&ControlEvent::ProjectEmpty));
        assert!(attempt.snapshot().plan.is_none());
    }
}

#[test]
fn malformed_inventory_is_not_ambiguity_or_absence() {
    for sessions in [
        vec![orphan(), session(42, "different", None)],
        vec![orphan(), session(9, "view-project-42", None)],
        vec![session(9, "", None)],
        vec![session(9, "project", Some(""))],
        vec![session(9, "pro\nject", Some("a\tb"))],
    ] {
        let mut attempt = EntryAttempt::start(invocation("project")).unwrap();
        supply(&mut attempt, sessions);
        assert_eq!(stopped(&attempt).0, "candidates_read");
        assert!(matches!(stopped(&attempt).1, EntryError::Inventory(_)));
        assert!(!controls(&attempt).contains(&ControlEvent::ProjectEmpty));
        assert!(!controls(&attempt).contains(&ControlEvent::Unique));
        assert!(attempt.snapshot().plan.is_none());
    }
}

/// Observed sessions with non-tmux-safe names stay matchable and enterable;
/// only genuine inventory corruption stops the read (the tolerance contract
/// for live servers holding sessions like a dotted `zerofs.md`).
#[test]
fn non_tmux_safe_observed_names_stay_matchable_and_never_stop_the_read() {
    for (selector, reason) in [("docs.md", MatchReason::Literal), ("docs", MatchReason::Prefix { name: "docs.md".into() })] {
        // Shared view enters the observed session itself: attach targets the
        // canonical ID, so the dotted name never becomes a tmux name target.
        let mut input = invocation(selector);
        input.intent.view = ViewPreference::Shared;
        let mut attempt = EntryAttempt::start(input).unwrap();
        supply(&mut attempt, vec![session(7, "docs.md", None), session(8, "other", None)]);
        let EntryDecision::EnterView { view, .. } = plan(&attempt).decision() else {
            panic!()
        };
        assert_eq!(view.fingerprint.id.to_string(), "$7");
        assert_eq!(view.fingerprint.name, "docs.md");
        assert!(matches!(
            plan(&attempt).basis(),
            action::DecisionBasis::Workspace { matched_by, .. } if *matched_by == reason
        ));
        let exported = export(&mut attempt, vec![session(7, "docs.md", None), session(8, "other", None)]);
        assert!(matches!(
            exported.action.operation(),
            BoundOperation::EnterView { view, .. } if view.id.to_string() == "$7"
        ));
    }
    // Project creation also proceeds with such a session present.
    let mut attempt = EntryAttempt::start(invocation_roots("project", vec!["/roots".into()])).unwrap();
    supply(&mut attempt, vec![session(7, "docs.md", None)]);
    supply_project(&mut attempt, inventory("/roots", "/physical/roots", &[("project", "/physical/roots/project")]));
    assert!(matches!(plan(&attempt).decision(), EntryDecision::StartProject { session, .. } if session.name == "project"));
}

/// Satellite allocation from an invalid-named anchor refuses clearly at
/// binding, before any effect; nothing is sanitized or renamed.
#[test]
fn satellite_allocation_from_an_invalid_named_anchor_refuses_at_binding() {
    let mut attempt = EntryAttempt::start(invocation("docs.md")).unwrap();
    let sessions = vec![session(7, "docs.md", None)];
    supply(&mut attempt, sessions.clone());
    assert!(matches!(plan(&attempt).decision(), EntryDecision::OpenView { .. }));
    deliver(&mut attempt);
    supply(&mut attempt, sessions);
    let (boundary, cause) = stopped(&attempt);
    assert_eq!(boundary, "binding_lower");
    let EntryError::UnsafeSatelliteName {
        name,
        anchor_id,
        anchor_name,
        source,
    } = cause
    else {
        panic!("{cause:?}")
    };
    assert_eq!(
        (name.as_str(), anchor_id.to_string().as_str(), anchor_name.as_str()),
        ("view-docs.md-1", "$7", "docs.md")
    );
    assert!(matches!(source, crate::ResolveError::InvalidName(_)));
    // A group whose non-satellite base member carries a dot refuses too.
    let mut attempt = EntryAttempt::start(invocation("view-project-42")).unwrap();
    let grouped = vec![session(42, "view-project-42", Some("project")), session(7, "project.md", Some("project"))];
    supply(&mut attempt, grouped.clone());
    assert!(matches!(plan(&attempt).decision(), EntryDecision::OpenView { .. }));
    deliver(&mut attempt);
    supply(&mut attempt, grouped);
    assert!(matches!(stopped(&attempt).1, EntryError::UnsafeSatelliteName { .. }));
}

#[test]
fn literal_alias_unicode_shortest_and_actual_group_rules_survive_semantic_selection() {
    let cases = [
        ("@2/foo", vec![session(1, "@2/foo", None)], 1, MatchReason::Literal),
        (
            "*[",
            vec![session(1, "a*[b", None), session(2, "ab", None)],
            1,
            MatchReason::Substring { name: "a*[b".into() },
        ),
        ("project", vec![orphan(), session(9, "project", None)], 9, MatchReason::Literal),
        (
            "view-project-9",
            vec![orphan(), session(9, "view-project-9", Some("project"))],
            9,
            MatchReason::Literal,
        ),
        (
            "project",
            vec![orphan(), session(7, "view-project-7", Some("project"))],
            42,
            MatchReason::Alias { name: "project".into() },
        ),
        ("pro", vec![orphan(), session(9, "proj", None)], 9, MatchReason::Prefix { name: "proj".into() }),
        (
            "a",
            vec![session(1, "aé", None), session(2, "aaa", None)],
            1,
            MatchReason::Prefix { name: "aé".into() },
        ),
        (
            "_project-1",
            vec![session(1, "__project-1-2", None)],
            1,
            MatchReason::Alias { name: "_project-1".into() },
        ),
    ];
    for (selector, sessions, winner, reason) in cases {
        let mut input = invocation(selector);
        if selector == "_project-1" {
            input.intent.satellite_prefix = "_".into();
        }
        let mut attempt = EntryAttempt::start(input).unwrap();
        supply(&mut attempt, sessions);
        let EntryDecision::OpenView { work, .. } = plan(&attempt).decision() else {
            panic!()
        };
        assert_eq!(work.anchor.id, format!("${winner}").parse().unwrap());
        assert_eq!(work.matched_by, reason);
        if work.anchor.group.is_none() {
            assert_eq!(work.key, WorkspaceKey::Singleton(work.anchor.id));
        }
    }
    // A longer member is not admitted by group collapse before global ranking.
    let mut attempt = EntryAttempt::start(invocation("foo")).unwrap();
    supply(
        &mut attempt,
        vec![session(1, "afoo", Some("a")), session(2, "zfoo", None), session(3, "longfoo", Some("a"))],
    );
    let EntryError::Ambiguous { candidates, .. } = stopped(&attempt).1 else {
        panic!()
    };
    assert_eq!(candidates.iter().map(|s| s.id.to_string()).collect::<Vec<_>>(), ["$1", "$2"]);
}

#[test]
fn allocation_uses_fresh_global_complete_names_and_nonrecursive_group_base() {
    for (fresh, expected) in [
        (
            vec![
                orphan(),
                session(1, "view-project-1", Some("unrelated")),
                session(3, "view-project-3", Some("project")),
            ],
            "view-project-2",
        ),
        (vec![orphan(), session(1, "view-project-01", None)], "view-project-1"),
        (
            vec![orphan(), session(1, "renamed", Some("project")), session(2, "p", Some("unrelated"))],
            "view-renamed-1",
        ),
    ] {
        let mut attempt = EntryAttempt::start(invocation("view-project-42")).unwrap();
        supply(&mut attempt, vec![orphan()]);
        let action = &export(&mut attempt, fresh).action;
        assert!(matches!(action.operation(), BoundOperation::OpenView { name, .. } if name == expected));
    }
}

#[test]
fn independent_entry_reuses_idle_primary_from_fresh_binding_occupancy() {
    for client in [ClientEntry::AttachTerminal, ClientEntry::SwitchWithinServer] {
        for preference in [ViewPreference::Auto, ViewPreference::Independent] {
            for (selected_attached, bound_attached) in [(0, 0), (1, 0), (0, 1), (1, 2)] {
                let mut input = invocation("project");
                input.context.client = client;
                input.intent.view = preference;
                input.intent.view_directory = Some("/not/applied/to/reused/session".into());
                let mut primary = session(7, "project", None);
                primary.attached = selected_attached;
                let mut attempt = EntryAttempt::start(input).unwrap();
                supply(&mut attempt, vec![primary.clone()]);
                // Selection fixes the workspace and independence intent. Binding
                // decides how to provide it, without freezing occupancy as identity.
                assert!(matches!(plan(&attempt).decision(), EntryDecision::OpenView { .. }));
                primary.attached = bound_attached;
                let exported = export(&mut attempt, vec![primary]);
                if bound_attached == 0 {
                    assert!(matches!(exported.action.operation(), BoundOperation::EnterView { view, .. } if view.id.to_string() == "$7"));
                    let command = if client == ClientEntry::AttachTerminal {
                        "attach-session"
                    } else {
                        "switch-client"
                    };
                    assert_eq!(exported.shell, format!("'tmux' '-S' '/no/socket/read/by/core' '{command}' '-t' '$7'"));
                } else {
                    assert!(matches!(exported.action.operation(), BoundOperation::OpenView { name, .. } if name == "view-project-1"));
                }
            }
        }
    }
}

#[test]
fn idle_primary_reuse_stays_within_the_chosen_actual_group() {
    let selected = orphan();
    let mut primary = session(7, "project", Some("project"));
    primary.attached = 0;
    // Literal satellite and alias selectors both designate the same workspace.
    for selector in ["project", "view-project-42"] {
        let mut attempt = EntryAttempt::start(invocation(selector)).unwrap();
        supply(&mut attempt, vec![selected.clone()]);
        // A primary appearing by binding time is eligible within the same
        // group, even though the selected satellite still has a client.
        let exported = export(&mut attempt, vec![selected.clone(), primary.clone()]);
        assert!(matches!(exported.action.operation(), BoundOperation::EnterView { view, .. } if view.id == primary.id));
    }
    for unrelated_group in [None, Some("unrelated")] {
        let mut attempt = EntryAttempt::start(invocation("view-project-42")).unwrap();
        supply(&mut attempt, vec![selected.clone()]);
        primary.group = unrelated_group.map(str::to_owned);
        let exported = export(&mut attempt, vec![selected.clone(), primary.clone()]);
        assert!(matches!(exported.action.operation(), BoundOperation::OpenView { anchor, .. } if anchor.id == selected.id));
    }
    // No primary: an idle orphan remains an orphan; don't rename it or reuse
    // arbitrary satellites as if they were the primary.
    let mut attempt = EntryAttempt::start(invocation("project")).unwrap();
    let mut idle_orphan = selected;
    idle_orphan.attached = 0;
    supply(&mut attempt, vec![idle_orphan.clone()]);
    assert!(matches!(
        export(&mut attempt, vec![idle_orphan]).action.operation(),
        BoundOperation::OpenView { .. }
    ));
}

#[test]
fn shared_and_independent_policy_settles_once_with_explicit_override_and_same_queue() {
    for client in [ClientEntry::AttachTerminal, ClientEntry::SwitchWithinServer] {
        for preference in [ViewPreference::Auto, ViewPreference::Shared, ViewPreference::Independent] {
            let mut input = invocation("project");
            input.context.client = client;
            input.intent.view = preference;
            let independent = preference != ViewPreference::Shared;
            let mut attempt = EntryAttempt::start(input).unwrap();
            supply(&mut attempt, vec![orphan()]);
            assert_eq!(matches!(plan(&attempt).decision(), EntryDecision::OpenView { .. }), independent);
            let action::DecisionBasis::Workspace { matched_by, workspace, .. } = plan(&attempt).basis() else {
                panic!("workspace basis")
            };
            assert_eq!(matched_by, &MatchReason::Alias { name: "project".into() });
            assert_eq!(workspace, &WorkspaceKey::Group("project".into()));
            let exported = export(&mut attempt, vec![orphan()]);
            let operation = if client == ClientEntry::AttachTerminal {
                "attach-session"
            } else {
                "switch-client"
            };
            assert!(exported.shell.contains(operation));
            assert_eq!(exported.shell.contains("new-session"), independent);
            assert_eq!(exported.shell.contains("keep-last"), independent);
            if independent && client == ClientEntry::SwitchWithinServer {
                assert!(exported.shell.contains("'new-session' '-d'"));
                assert!(exported.shell.contains("'switch-client' '-t' '=view-project-1'"));
                assert!(!exported.shell.contains("attach-session"));
                let create = exported.shell.find("new-session").unwrap();
                let switch = exported.shell.find("switch-client").unwrap();
                let lifecycle = exported.shell.find("set-option").unwrap();
                assert!(create < switch && switch < lifecycle);
                assert_eq!(exported.shell.matches("';'").count(), 2, "one tmux queue with three commands");
                assert!(!exported.shell.contains("'-c'"), "no client targeting added");
            }
            if !independent {
                assert!(exported.shell.ends_with("'-t' '$42'"));
            }
            assert_eq!(exported.expression.steps().len(), 1);
        }
    }
}

#[test]
fn both_decisions_fail_closed_on_missing_renamed_or_regrouped_anchor_without_reranking() {
    for preference in [ViewPreference::Independent, ViewPreference::Shared] {
        for fresh in [
            vec![],
            vec![session(42, "renamed", Some("project"))],
            vec![session(42, "view-project-42", Some("different"))],
            vec![session(42, "view-project-42", None)],
            vec![session(7, "view-project-7", Some("project"))],
        ] {
            let mut input = invocation("project");
            input.intent.view = preference;
            let mut attempt = EntryAttempt::start(input).unwrap();
            supply(&mut attempt, vec![orphan()]);
            let original = plan(&attempt).clone();
            attempt.advance(Event::Deliver(Delivery::Export)).unwrap();
            supply(&mut attempt, fresh);
            let (boundary, error) = stopped(&attempt);
            assert_eq!(boundary, "binding_check");
            assert!(matches!(error, EntryError::AnchorChanged { expected, .. } if expected.id == orphan().id));
            assert_eq!(attempt.snapshot().plan.as_ref(), Some(&original));
            assert!(attempt.snapshot().bound.is_none());
            assert_eq!(
                attempt
                    .journal
                    .iter()
                    .filter(|r| **r == AttemptRecord::Directive(Directive::RankCandidates))
                    .count(),
                1
            );
            assert!(!controls(&attempt).contains(&ControlEvent::ProjectEmpty));
        }
    }
}

#[test]
fn registry_choice_fails_before_first_read_without_adapter_materialization() {
    let mut input = invocation("project");
    input.generator = crate::scaffold::Choice::Named("missing".into());
    let attempt = EntryAttempt::start(input).unwrap();
    assert_eq!(stopped(&attempt).0, "bind_registry");
    assert!(matches!(stopped(&attempt).1, EntryError::Registry(_)));
    assert!(!attempt.journal.iter().any(|r| matches!(r, AttemptRecord::ReadIssued(_))));
}

#[cfg(feature = "scaffold-rekon-native")]
#[test]
fn existing_work_does_not_validate_unused_adapter_options_or_request_defaults() {
    let mut input = invocation("project");
    input.registry = crate::scaffold::Config::parse(
        None,
        Some("[scaffold.generators.bad]\nadapter='rekon-native'\n[scaffold.generators.bad.options]\nunknown=true\n"),
    )
    .unwrap();
    input.generator = crate::scaffold::Choice::Named("bad".into());
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, vec![orphan()]);
    assert!(matches!(plan(&attempt).decision(), EntryDecision::OpenView { .. }));
    assert!(export(&mut attempt, vec![orphan()]).shell.contains("keep-last"));
}

#[test]
fn native_program_socket_config_and_cwd_bytes_survive_actor_and_errors_without_lossy_serde() {
    for field in ["program", "socket", "config", "cwd"] {
        let raw = OsString::from_vec(b"/native/\xff".to_vec());
        let mut input = invocation("project");
        input.intent.view = ViewPreference::Shared;
        match field {
            "program" => input.context.program = raw.clone(),
            "socket" => input.context.socket = crate::socket::Resolved::path(raw.clone()),
            "config" => input.context.config = Some(raw.clone().into()),
            "cwd" => input.context.cwd = raw.clone().into(),
            _ => unreachable!(),
        }
        let mut attempt = EntryAttempt::start(input).unwrap();
        let request = request(&attempt);
        let ReadKind::Sessions { endpoint, program, .. } = request.kind else {
            panic!("sessions kind")
        };
        if field == "program" {
            assert_eq!(program, raw);
        }
        if field == "socket" {
            assert_eq!(endpoint.socket.as_os_str(), raw);
        }
        supply(&mut attempt, vec![orphan()]);
        let bound_target = plan(&attempt).target().clone();
        attempt.advance(Event::Deliver(Delivery::Export)).unwrap();
        supply(&mut attempt, vec![orphan()]);
        assert_eq!(attempt.snapshot().bound.as_ref().unwrap().target, bound_target);
        if field == "cwd" {
            assert_eq!(bound_target.cwd.as_os_str(), raw);
            assert!(matches!(attempt.waiting(), Waiting::Finished(AttemptOutcome::Exported(_))));
        } else {
            assert_eq!(stopped(&attempt).0, "export_action");
            let EntryError::Action(action::Error::Command(tta_command::Error::NonUtf8(value))) = stopped(&attempt).1 else {
                panic!()
            };
            assert_eq!(value.as_bytes(), raw.as_bytes());
            // The exact bound operation can still lower to native argv. It is
            // only shell rendering that failed; no data was serialized or lost.
            let expression = action::lower(attempt.snapshot().bound.as_ref().unwrap()).unwrap();
            let Expression::Command(command) = expression else { panic!() };
            if field == "program" {
                assert_eq!(command.program.as_os_str(), raw);
            }
            if field == "socket" || field == "config" {
                assert!(command.args.iter().any(|arg| arg.as_os_str() == raw));
            }
        }
    }
}

#[test]
fn format_escaping_semicolon_boundaries_and_socket_label_policy_belong_to_lowering() {
    let mut input = invocation("#[seed];");
    input.intent.satellite_prefix = "#view-".into();
    input.intent.view_directory = Some("/dir/#[x];".into());
    input.context.config = Some("/tmux config".into());
    input.context.socket = crate::socket::Resolved {
        path: "/private/tmp/tmux-1000/work".into(),
        label: Some(crate::socket::Label {
            name: "work".into(),
            directory: "/private/tmp".into(),
        }),
    };
    let selected = session(7, "#[seed];", None);
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, vec![selected.clone()]);
    let EntryDecision::OpenView { naming, .. } = plan(&attempt).decision() else {
        panic!()
    };
    assert_eq!(naming.directory.as_ref().unwrap().path(), std::path::Path::new("/dir/#[x];"));
    let exported = export(&mut attempt, vec![selected]);
    let Expression::Command(command) = &exported.expression else { panic!() };
    assert_eq!(command.environment[0].name(), "TMUX_TMPDIR");
    assert_eq!(command.environment[0].value().as_os_str(), "/private/tmp");
    let args: Vec<_> = command.args.iter().map(|arg| arg.as_os_str().to_str().unwrap()).collect();
    assert_eq!(
        args,
        [
            "-L",
            "work",
            "-f",
            "/tmux config",
            "new-session",
            "-d",
            "-s",
            "#{a:35}view-#{a:35}[seed];-1",
            "-t",
            "$7",
            "-c",
            "/dir/#{a:35}[x]\\;",
            ";",
            "attach-session",
            "-t",
            "=#view-#[seed];-1",
            ";",
            "set-option",
            "-t",
            "=#view-#[seed];-1:",
            "destroy-unattached",
            "keep-last"
        ]
    );
    assert_eq!(exported.expression.shell(Handoff::Run).unwrap(), exported.shell);
}

#[test]
fn cancellation_at_any_external_boundary_cannot_accept_a_later_read_or_deliver() {
    for boundary in ["read", "planned", "binding"] {
        let mut attempt = EntryAttempt::start(invocation("project")).unwrap();
        let stale = request(&attempt);
        if boundary != "read" {
            supply(&mut attempt, vec![orphan()]);
        }
        if boundary == "binding" {
            attempt.advance(Event::Deliver(Delivery::Export)).unwrap();
        }
        attempt.advance(Event::Cancel).unwrap();
        assert!(matches!(attempt.waiting(), Waiting::Finished(AttemptOutcome::Cancelled { .. })));
        assert!(attempt.snapshot().pending.is_empty());
        assert!(attempt.snapshot().bound.is_none());
        let before = format!("{:?}", attempt.snapshot());
        assert!(matches!(
            attempt.advance(Event::Observed(ReadCompletion {
                request: stale,
                result: Ok(Observation::Sessions(SessionInventory::Absent))
            })),
            Err(ProtocolError::NoPendingRead)
        ));
        assert!(matches!(attempt.advance(Event::Deliver(Delivery::Export)), Err(ProtocolError::NotPlanned)));
        assert_eq!(format!("{:?}", attempt.snapshot()), before);
    }
}

#[test]
fn input_validation_rejects_unfrozen_paths_and_bad_prefixes_without_host_reads() {
    for field in ["cwd", "socket", "config", "prefix", "selector", "program"] {
        let mut input = invocation("project");
        match field {
            "cwd" => input.context.cwd = "relative".into(),
            "socket" => input.context.socket = crate::socket::Resolved::path("relative"),
            "config" => input.context.config = Some("relative".into()),
            "prefix" => input.intent.satellite_prefix = "bad:".into(),
            "selector" => input.intent.selector.clear(),
            "program" => input.context.program = OsString::from_vec(b"bad\0program".to_vec()),
            _ => unreachable!(),
        }
        assert!(EntryAttempt::start(input).is_err());
    }
}

#[test]
fn view_directory_is_constructor_checked_native_data_and_unused_for_shared_entry() {
    for path in [
        std::path::PathBuf::from("relative"),
        OsString::from_vec(b"/bad/\xff".to_vec()).into(),
        OsString::from_vec(b"/bad/\0".to_vec()).into(),
    ] {
        let mut input = invocation("project");
        input.intent.view_directory = Some(path.clone());
        let mut attempt = EntryAttempt::start(input).unwrap();
        supply(&mut attempt, vec![orphan()]);
        assert_eq!(stopped(&attempt).0, "open_view");
        assert!(attempt.snapshot().plan.is_none());
        match stopped(&attempt).1 {
            EntryError::Action(action::Error::Directory(value)) => assert_eq!(value, &path),
            EntryError::Action(action::Error::Command(tta_command::Error::Nul)) => assert!(path.as_os_str().as_bytes().contains(&0)),
            error => panic!("unexpected error: {error:?}"),
        }
        let mut input = invocation("project");
        input.intent.view = ViewPreference::Shared;
        input.intent.view_directory = Some(path);
        let mut attempt = EntryAttempt::start(input).unwrap();
        supply(&mut attempt, vec![orphan()]);
        assert!(matches!(plan(&attempt).decision(), EntryDecision::EnterView { .. }));
        assert!(!export(&mut attempt, vec![orphan()]).shell.contains("'-c'"));
    }
}

// --- machine-owned discovery: scope, read batch, physical ranking ---

#[test]
fn literal_session_selector_wins_over_qualified_project() {
    let mut attempt = EntryAttempt::start(invocation_roots("@2/foo", vec!["/r1".into(), "/r2".into()])).unwrap();
    supply(&mut attempt, vec![session(7, "@2/foo", None)]);
    supply_project(&mut attempt, inventory("/r2", "/r2", &[("foo", "/r2/foo")]));
    assert!(matches!(plan(&attempt).decision(), EntryDecision::OpenView { .. }));
}

#[test]
fn session_and_root_requests_are_exposed_together_and_can_complete_in_reverse_order() {
    let mut attempt = EntryAttempt::start(invocation_roots("eed", vec!["/r1".into(), "/r2".into()])).unwrap();
    let [session_read, root1, root2] = attempt.pending_reads() else {
        panic!("selection batch")
    };
    let root2 = root2.clone();
    assert!(matches!(session_read.kind, ReadKind::Sessions { .. }));
    assert!(matches!(root1.kind, ReadKind::Projects { slot: RootSlot(1), .. }));
    let completion = || {
        Event::Observed(ReadCompletion {
            request: root2.clone(),
            result: Ok(Observation::Projects(inventory("/r2", "/r2", &[("eed", "/r2/eed")]))),
        })
    };
    attempt.advance(completion()).unwrap();
    assert!(matches!(attempt.advance(completion()), Err(ProtocolError::ReadMismatch { .. })));
    supply(&mut attempt, vec![session(7, "yeedrawn", None)]);
    assert!(attempt.snapshot().plan.is_none());
    supply_project(&mut attempt, inventory("/r1", "/r1", &[]));
    let decision = plan(&attempt).decision();
    assert!(matches!(decision, EntryDecision::StartProject { .. }));
    assert_eq!(inventory_project(decision).name, "eed");
}

#[test]
fn qualified_selector_observes_only_its_selected_root_and_starts_the_project() {
    let mut attempt = EntryAttempt::start(invocation_roots("@2/foo", vec!["/r1".into(), "/r2".into()])).unwrap();
    supply(&mut attempt, Vec::new());
    let root_request = request(&attempt);
    let ReadKind::Projects { slot, root, filter } = root_request.kind.clone() else {
        panic!("projects kind: {root_request:?}")
    };
    assert_eq!(slot, RootSlot(2));
    assert_eq!(root, PathBuf::from("/r2"));
    assert_eq!(filter, "foo");
    supply_project(&mut attempt, inventory("/r2", "/r2", &[("foo", "/r2/foo")]));
    let EntryDecision::StartProject { session, .. } = plan(&attempt).decision() else {
        panic!("project decision: {:?}", attempt.snapshot())
    };
    let project = inventory_project(plan(&attempt).decision());
    assert_eq!(project.name, "foo");
    assert_eq!(project.entry, PathBuf::from("/r2/foo"));
    assert_eq!(project.physical, PathBuf::from("/r2/foo"));
    assert_eq!(project.route.slot, 2);
    assert_eq!(session.name, "foo");
    assert_eq!(session.directory.path(), Path::new("/r2/foo"));
    let action::DecisionBasis::Project(basis) = plan(&attempt).basis() else {
        panic!("project basis")
    };
    assert_eq!(basis.roots, std::slice::from_ref(&root_request));
    assert_eq!(basis.routes.len(), 1);
    // Binding reads fresh sessions plus the chosen route's physical identity.
    deliver(&mut attempt);
    supply(&mut attempt, Vec::new());
    let identity = request(&attempt);
    assert!(matches!(identity.kind, ReadKind::ProjectIdentity { .. }));
    supply_observation(&mut attempt, Ok(Observation::ProjectIdentity("/r2/foo".into())));
    let Waiting::Finished(AttemptOutcome::Exported(exported)) = attempt.waiting() else {
        panic!("export: {:?}", attempt.snapshot())
    };
    assert_eq!(
        exported.shell,
        "cd -P '/r2/foo' && 'tmux' '-S' '/no/socket/read/by/core' 'new-session' '-s' 'foo' '-n' 'foo' '-c' '/r2/foo'"
    );
    assert_eq!(exported.action.binding_requests().len(), 2);
    assert_eq!(reads(&attempt).len(), 4);
}

#[test]
fn unqualified_miss_walks_every_required_root_in_order_before_global_ranking() {
    let mut attempt = EntryAttempt::start(invocation_roots("foo", vec!["/r1".into(), "/r2".into()])).unwrap();
    supply(&mut attempt, Vec::new());
    let first = request(&attempt);
    let ReadKind::Projects { slot, .. } = first.kind.clone() else {
        panic!("projects kind")
    };
    assert_eq!(slot, RootSlot(1));
    supply_project(&mut attempt, inventory("/r1", "/r1", &[]));
    // The remaining-root summary re-enters the read state for root two.
    let second = request(&attempt);
    let ReadKind::Projects { slot, root, .. } = second.kind.clone() else {
        panic!("projects kind")
    };
    assert_eq!((slot, root), (RootSlot(2), PathBuf::from("/r2")));
    supply_project(&mut attempt, inventory("/r2", "/r2", &[("bar-foo", "/r2/bar-foo"), ("foo", "/r2/foo")]));
    // Global ranking across ALL required roots: shortest basename wins.
    let EntryDecision::StartProject { .. } = plan(&attempt).decision() else {
        panic!("project decision")
    };
    assert_eq!(inventory_project(plan(&attempt).decision()).name, "foo");
    assert_eq!(
        attempt
            .journal
            .iter()
            .filter(|r| matches!(r, AttemptRecord::ReadIssued(request) if matches!(request.kind, ReadKind::Projects { .. })))
            .count(),
        2
    );
    let action::DecisionBasis::Project(basis) = plan(&attempt).basis() else {
        panic!("project basis")
    };
    assert_eq!(basis.roots.len(), 2);
}

#[test]
fn distinct_physical_directories_tie_ambiguously_before_unique_or_empty() {
    let mut attempt = EntryAttempt::start(invocation_roots("foo", vec!["/personal".into(), "/team".into()])).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/personal", "/personal", &[("foo", "/personal/foo")]));
    supply_project(&mut attempt, inventory("/team", "/team", &[("foo", "/team/foo")]));
    let (boundary, error) = stopped(&attempt);
    assert_eq!(boundary, "candidates_rank");
    let EntryError::Discovery(crate::ResolveError::Projects { candidates, .. }) = error else {
        panic!("ambiguity: {error:?}")
    };
    assert_eq!(candidates, &["@1/foo".to_string(), "@2/foo".to_string()]);
    assert!(!controls(&attempt).contains(&ControlEvent::ProjectUnique));
    assert!(!controls(&attempt).contains(&ControlEvent::ProjectEmpty));
    assert!(attempt.snapshot().plan.is_none());
    assert_inert(&attempt);
}

#[test]
fn equivalent_routes_share_one_physical_identity_and_retain_every_route() {
    let mut attempt = EntryAttempt::start(invocation_roots("foo", vec!["/alias".into(), "/physical".into()])).unwrap();
    supply(&mut attempt, Vec::new());
    // /alias is a symlink to /physical: both configured slots observe one
    // physical root, so both routes identify the same physical directory.
    supply_project(&mut attempt, inventory("/alias", "/physical", &[("foo", "/physical/foo")]));
    supply_project(&mut attempt, inventory("/physical", "/physical", &[("foo", "/physical/foo")]));
    let EntryDecision::StartProject { .. } = plan(&attempt).decision() else {
        panic!("unique physical winner: {:?}", attempt.snapshot())
    };
    let project = inventory_project(plan(&attempt).decision());
    assert_eq!(project.routes.len(), 2);
    // Root order picks the deterministic entry route, not work priority.
    assert_eq!(project.route.slot, 1);
    assert_eq!(project.entry, PathBuf::from("/physical/foo"));
    let exported = export_new_work(&mut attempt, Vec::new(), Observation::ProjectIdentity("/physical/foo".into()));
    assert!(matches!(exported.action.operation(), BoundOperation::StartProject { .. }));
}

#[test]
fn path_selector_starts_the_direct_project_with_its_basename() {
    let mut attempt = EntryAttempt::start(invocation_roots("/roots/work/foo", vec!["/roots".into()])).unwrap();
    supply(&mut attempt, Vec::new());
    // A path argument never reads root inventories: the selection batch is
    // the session inventory plus the path's canonical identity.
    let pending = request(&attempt);
    assert!(matches!(pending.kind, ReadKind::ProjectPath { path, purpose: PathPurpose::Selection } if path.as_path() == Path::new("/roots/work/foo")));
    supply_observation(&mut attempt, Ok(Observation::ProjectIdentity("/physical/work/foo".into())));
    let EntryDecision::StartProject { session, .. } = plan(&attempt).decision() else {
        panic!("path project: {:?}", attempt.snapshot())
    };
    let EntryDecision::StartProject {
        project: action::ProjectSelection::Path(direct),
        ..
    } = plan(&attempt).decision()
    else {
        unreachable!("checked StartProject")
    };
    assert_eq!(
        (direct.name.as_str(), direct.path.as_path(), direct.physical.as_path()),
        ("foo", Path::new("/roots/work/foo"), Path::new("/physical/work/foo"))
    );
    assert_eq!(session.name, "foo");
    assert_eq!(session.directory.path(), Path::new("/roots/work/foo"));
    let action::DecisionBasis::Path(basis) = plan(&attempt).basis() else {
        panic!("path basis: {:?}", plan(&attempt).basis())
    };
    assert_eq!(
        basis.identity.kind,
        ReadKind::ProjectPath {
            path: "/roots/work/foo".into(),
            purpose: PathPurpose::Selection
        }
    );
    assert!(!reads(&attempt).iter().any(|read| matches!(read.kind, ReadKind::Projects { .. })));
    // Binding rechecks fresh sessions plus the path's canonical identity.
    deliver(&mut attempt);
    supply(&mut attempt, Vec::new());
    let identity = request(&attempt);
    assert_eq!(
        identity.kind,
        ReadKind::ProjectPath {
            path: "/roots/work/foo".into(),
            purpose: PathPurpose::Binding
        }
    );
    supply_observation(&mut attempt, Ok(Observation::ProjectIdentity("/physical/work/foo".into())));
    let Waiting::Finished(AttemptOutcome::Exported(exported)) = attempt.waiting() else {
        panic!("export: {:?}", attempt.snapshot())
    };
    assert_eq!(
        exported.shell,
        "cd -P '/roots/work/foo' && 'tmux' '-S' '/no/socket/read/by/core' 'new-session' '-s' 'foo' '-n' 'foo' '-c' '/roots/work/foo'"
    );
    assert_eq!(exported.action.binding_requests().len(), 2);
    assert_eq!(reads(&attempt).len(), 4);
}

#[test]
fn only_an_exact_basename_session_binds_a_path_argument() {
    // An exact session name (here: the basename of the path) is the binding;
    // the path is still observed before that decision is allowed to win.
    let mut attempt = EntryAttempt::start(invocation("/any/where/foo")).unwrap();
    supply(&mut attempt, vec![session(7, "foo", None)]);
    supply_observation(&mut attempt, Ok(Observation::ProjectIdentity("/any/where/foo".into())));
    assert!(matches!(plan(&attempt).decision(), EntryDecision::OpenView { .. }));
    assert!(matches!(
        plan(&attempt).basis(),
        action::DecisionBasis::Workspace { matched_by, .. } if *matched_by == MatchReason::Literal
    ));
    // A prefix or substring match never binds a path argument: the direct
    // project starts instead, and the near-named session is left alone.
    let mut attempt = EntryAttempt::start(invocation("/any/where/foo")).unwrap();
    supply(&mut attempt, vec![session(7, "foo-tools", None), session(8, "sfood", None)]);
    supply_observation(&mut attempt, Ok(Observation::ProjectIdentity("/any/where/foo".into())));
    let EntryDecision::StartProject { session, .. } = plan(&attempt).decision() else {
        panic!("path project over prefix matches: {:?}", attempt.snapshot())
    };
    assert_eq!(session.name, "foo");
}

#[test]
fn ambiguous_exact_basename_sessions_stop_with_the_path_selector() {
    // Two orphan satellites of different groups share the logical alias: an
    // exact basename match cannot pick between workspaces.
    let mut attempt = EntryAttempt::start(invocation("/any/where/foo")).unwrap();
    supply(&mut attempt, vec![session(7, "view-foo-1", Some("one")), session(8, "view-foo-2", Some("two"))]);
    supply_observation(&mut attempt, Ok(Observation::ProjectIdentity("/any/where/foo".into())));
    let (boundary, error) = stopped(&attempt);
    assert_eq!(boundary, "candidates_rank");
    let EntryError::Ambiguous { selector, candidates } = error else {
        panic!("ambiguity: {error:?}")
    };
    assert_eq!(selector, "/any/where/foo");
    assert_eq!(candidates.len(), 2);
}

#[test]
fn missing_or_changed_path_identity_fails_closed() {
    // A missing or non-directory path stops the selection read itself, even
    // when a session could have won: the argument references the path.
    for sessions in [Vec::new(), vec![session(7, "foo", None)]] {
        let mut attempt = EntryAttempt::start(invocation("/any/where/foo")).unwrap();
        supply(&mut attempt, sessions);
        attempt
            .advance(Event::Observed(ReadCompletion {
                request: request(&attempt),
                result: Err(ObservationFailure {
                    source: Box::new(NativeReadFailure {
                        path: "/any/where/foo".into(),
                        source: std::io::Error::from_raw_os_error(2),
                    }),
                }),
            }))
            .unwrap();
        let (boundary, error) = stopped(&attempt);
        assert_eq!(boundary, "candidates_read");
        assert!(matches!(error, EntryError::Observation { .. }));
        assert!(!controls(&attempt).contains(&ControlEvent::ProjectEmpty));
        assert!(attempt.snapshot().plan.is_none());
    }
    // A path identity that changes between planning and binding stops there.
    let mut attempt = EntryAttempt::start(invocation("/any/where/foo")).unwrap();
    supply(&mut attempt, Vec::new());
    supply_observation(&mut attempt, Ok(Observation::ProjectIdentity("/physical/foo".into())));
    deliver(&mut attempt);
    supply(&mut attempt, Vec::new());
    supply_observation(&mut attempt, Ok(Observation::ProjectIdentity("/elsewhere/foo".into())));
    let (boundary, error) = stopped(&attempt);
    assert_eq!(boundary, "binding_check");
    let EntryError::PathChanged { path, expected, observed } = error else {
        panic!("path change: {error:?}")
    };
    assert_eq!(
        (path.as_path(), expected.as_path(), observed.as_path()),
        (Path::new("/any/where/foo"), Path::new("/physical/foo"), Path::new("/elsewhere/foo"))
    );
}

#[test]
fn ssh_and_degenerate_path_selectors_reject_before_any_read() {
    let ssh = EntryAttempt::acquire(context::Acquisition {
        scope: context::Scope {
            origin: context::Origin::Ssh {
                host: "remote".into(),
                setup: crate::target::TargetSetup::default(),
            },
            cwd: None,
        },
        overrides: context::Overrides::default(),
        intent: EntryIntent::selector("/any/where/foo"),
        default_scaffold: "false".into(),
    });
    assert!(matches!(ssh, Err(InputError::SshPath(path)) if path.as_path() == Path::new("/any/where/foo")));
    for selector in ["/", "/a/..", "/with\0nul"] {
        assert!(
            matches!(EntryAttempt::start(invocation(selector)), Err(InputError::PathSelector(_))),
            "degenerate selector {selector:?}"
        );
    }
    // A local acquisition with a usable path selector still starts.
    let mut attempt = EntryAttempt::start(invocation("/any/where/foo")).unwrap();
    assert!(matches!(attempt.waiting(), Waiting::Read(_)));
    // A wrong observation shape for a path read is a protocol error before
    // the pending request is consumed.
    supply(&mut attempt, Vec::new());
    assert!(matches!(
        attempt.advance(Event::Observed(ReadCompletion {
            request: request(&attempt),
            result: Ok(Observation::Destination(DestinationEvidence::Present)),
        })),
        Err(ProtocolError::ObservationShape { .. })
    ));
}

#[test]
fn missing_root_evidence_stops_and_never_supplies_absence() {
    let mut attempt = EntryAttempt::start(invocation_roots("foo", vec!["/r1".into()])).unwrap();
    supply(&mut attempt, Vec::new());
    let root_request = request(&attempt);
    supply_observation(
        &mut attempt,
        Err(ObservationFailure {
            source: Box::new(NativeReadFailure {
                path: "/r1".into(),
                source: std::io::Error::from_raw_os_error(13),
            }),
        }),
    );
    let (boundary, error) = stopped(&attempt);
    assert_eq!(boundary, "candidates_rank");
    let EntryError::Observation { request, .. } = error else {
        panic!("observation failure: {error:?}")
    };
    assert_eq!(request.as_ref(), &root_request);
    assert!(!controls(&attempt).contains(&ControlEvent::ProjectEmpty));
    assert!(attempt.snapshot().plan.is_none());
}

#[test]
fn malformed_root_inventory_is_a_native_stop_never_an_empty_root() {
    for observed in [
        inventory("/r1", "relative", &[("foo", "/r1/foo")]),
        inventory("/other", "/other", &[("foo", "/other/foo")]),
        inventory("/r1", "/r1", &[("bad/name", "/r1/bad")]),
        inventory("/r1", "/r1", &[("foo", "/r1/foo"), ("foo", "/r1/foo")]),
    ] {
        let mut attempt = EntryAttempt::start(invocation_roots("foo", vec!["/r1".into()])).unwrap();
        supply(&mut attempt, Vec::new());
        supply_project(&mut attempt, observed);
        let (boundary, error) = stopped(&attempt);
        assert_eq!(boundary, "candidates_rank");
        assert!(matches!(error, EntryError::Discovery(crate::ResolveError::InvalidInventory)), "{error:?}");
        assert!(!controls(&attempt).contains(&ControlEvent::ProjectEmpty));
    }
}

#[test]
fn wrong_observation_kind_is_rejected_before_the_pending_request_is_consumed() {
    // A sessions-shaped reply to a pending projects request is a protocol
    // error with NO actor, data or journal change; the read stays pending.
    let mut attempt = EntryAttempt::start(invocation_roots("foo", vec!["/r1".into()])).unwrap();
    supply(&mut attempt, Vec::new());
    let pending = request(&attempt);
    let before = format!("{:?}", attempt.snapshot());
    for wrong in [
        Observation::Sessions(SessionInventory::Absent),
        Observation::Destination(DestinationEvidence::Absent),
        Observation::Defaults(GeneratorDefaults::default()),
        Observation::ProjectIdentity("/somewhere".into()),
    ] {
        let result = attempt.advance(Event::Observed(ReadCompletion {
            request: pending.clone(),
            result: Ok(wrong),
        }));
        assert!(matches!(result, Err(ProtocolError::ObservationShape { .. })));
        assert_eq!(format!("{:?}", attempt.snapshot()), before);
    }
    // The correctly-shaped reply then advances normally.
    supply_project(&mut attempt, inventory("/r1", "/r1", &[("foo", "/r1/foo")]));
    assert!(matches!(plan(&attempt).decision(), EntryDecision::StartProject { .. }));
}

#[cfg(feature = "scaffold-rekon")]
#[test]
fn wrong_observation_shape_for_destination_and_defaults_reads_is_rejected_too() {
    let mut input = invocation_roots("@1/fresh", vec!["/r1".into()]);
    input.generator = crate::scaffold::Choice::Default;
    input.registry = rekon_registry();
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/r1", "/r1", &[]));
    let destination = request(&attempt);
    let before = format!("{:?}", attempt.snapshot());
    let result = attempt.advance(Event::Observed(ReadCompletion {
        request: destination,
        result: Ok(Observation::Sessions(SessionInventory::Absent)),
    }));
    assert!(matches!(result, Err(ProtocolError::ObservationShape { .. })));
    assert_eq!(format!("{:?}", attempt.snapshot()), before);
}

#[test]
fn wrong_slot_or_root_echo_is_rejected_without_advancing() {
    let mut attempt = EntryAttempt::start(invocation_roots("@2/foo", vec!["/r1".into(), "/r2".into()])).unwrap();
    supply(&mut attempt, Vec::new());
    let pending = request(&attempt);
    let before = format!("{:?}", attempt.snapshot());
    for changed in [
        ReadKind::Projects {
            slot: RootSlot(1),
            root: "/r2".into(),
            filter: "foo".into(),
        },
        ReadKind::Projects {
            slot: RootSlot(2),
            root: "/r1".into(),
            filter: "foo".into(),
        },
        ReadKind::Projects {
            slot: RootSlot(2),
            root: "/r2".into(),
            filter: "other".into(),
        },
    ] {
        let mut reply = pending.clone();
        reply.kind = changed;
        let result = attempt.advance(Event::Observed(ReadCompletion {
            request: reply,
            result: Ok(Observation::Projects(inventory("/r2", "/r2", &[("foo", "/r2/foo")]))),
        }));
        assert!(matches!(result, Err(ProtocolError::ReadMismatch { .. })));
        assert_eq!(format!("{:?}", attempt.snapshot()), before);
    }
    supply_project(&mut attempt, inventory("/r2", "/r2", &[("foo", "/r2/foo")]));
    assert!(matches!(plan(&attempt).decision(), EntryDecision::StartProject { .. }));
}

#[test]
fn duplicate_and_stale_discovery_replies_are_rejected() {
    let mut attempt = EntryAttempt::start(invocation_roots("foo", vec!["/r1".into()])).unwrap();
    supply(&mut attempt, Vec::new());
    let root_request = request(&attempt);
    supply_project(&mut attempt, inventory("/r1", "/r1", &[("foo", "/r1/foo")]));
    let before = format!("{:?}", attempt.snapshot());
    let stale = Event::Observed(ReadCompletion {
        request: root_request,
        result: Ok(Observation::Projects(inventory("/r1", "/r1", &[]))),
    });
    assert!(matches!(attempt.advance(stale), Err(ProtocolError::NoPendingRead)));
    assert_eq!(format!("{:?}", attempt.snapshot()), before);
}

// --- creation policy ---

#[test]
fn clean_miss_without_a_generator_is_a_typed_missing_stop() {
    let mut attempt = EntryAttempt::start(invocation_roots("foo", vec!["/r1".into()])).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/r1", "/r1", &[]));
    let (boundary, error) = stopped(&attempt);
    assert_eq!(boundary, "create_policy");
    let EntryError::Discovery(crate::ResolveError::Missing { roots, .. }) = error else {
        panic!("missing: {error:?}")
    };
    assert_eq!(roots, &vec![PathBuf::from("/r1")]);
}

#[test]
fn bare_scaffold_mode_with_an_empty_registry_keeps_its_guidance() {
    let mut input = invocation_roots("fresh", vec!["/r1".into()]);
    input.generator = crate::scaffold::Choice::Default;
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/r1", "/r1", &[]));
    let (boundary, error) = stopped(&attempt);
    assert_eq!(boundary, "create_policy");
    let EntryError::ScaffoldUnavailable { registry, .. } = error else {
        panic!("scaffold guidance: {error:?}")
    };
    assert!(registry.contains("default location"), "{registry}");
    assert!(error.to_string().contains("[scaffold.generators]"), "{error}");
    assert!(
        !attempt
            .journal
            .iter()
            .any(|r| matches!(r, AttemptRecord::ReadIssued(r) if matches!(r.kind, ReadKind::Destination { .. })))
    );
}

#[cfg(feature = "scaffold-rekon")]
#[test]
fn unsafe_unqualified_creation_name_stops_at_policy() {
    let mut input = invocation_roots("a/b", vec!["/r1".into()]);
    input.generator = crate::scaffold::Choice::Default;
    input.registry = rekon_registry();
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/r1", "/r1", &[]));
    assert_eq!(stopped(&attempt).0, "create_policy");
    assert!(matches!(stopped(&attempt).1, EntryError::Discovery(crate::ResolveError::UnsafeName { .. })));
    // A qualified selector with a slashed fragment is already a selector error.
    let mut input = invocation_roots("@2/a/b", vec!["/r1".into(), "/r2".into()]);
    input.generator = crate::scaffold::Choice::Default;
    input.registry = rekon_registry();
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, Vec::new());
    assert_eq!(stopped(&attempt).0, "candidates_rank");
    assert!(matches!(stopped(&attempt).1, EntryError::Discovery(crate::ResolveError::Selector { .. })));
}

#[cfg(feature = "scaffold-rekon")]
#[test]
fn session_name_collision_at_planning_uses_the_selection_inventory() {
    let mut input = invocation_roots("fresh", vec!["/r1".into()]);
    input.generator = crate::scaffold::Choice::Default;
    input.registry = rekon_registry();
    input.intent.session_name = Some("taken".into());
    let mut attempt = EntryAttempt::start(input).unwrap();
    // "fresh" misses sessions; the explicit session name collides with live work.
    supply(&mut attempt, vec![session(9, "taken", None)]);
    supply_project(&mut attempt, inventory("/r1", "/r1", &[]));
    let (boundary, error) = stopped(&attempt);
    assert_eq!(boundary, "create_policy");
    let EntryError::NameCollision { name, id } = error else {
        panic!("collision: {error:?}")
    };
    assert_eq!((name.as_str(), *id), ("taken", session(9, "taken", None).id));
}

#[cfg(feature = "scaffold-rekon")]
fn rekon_registry() -> crate::scaffold::Config {
    crate::scaffold::Config::parse(None, Some("[scaffold]\ndefault = \"rk\"\n\n[scaffold.generators.rk]\nadapter = \"rekon\"\n")).unwrap()
}

#[cfg(feature = "scaffold-rekon")]
#[test]
fn unqualified_creation_with_multiple_physical_roots_offers_qualified_selectors() {
    let mut input = invocation_roots("fresh", vec!["/one".into(), "/two".into()]);
    input.generator = crate::scaffold::Choice::Default;
    input.registry = rekon_registry();
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/one", "/one", &[]));
    supply_project(&mut attempt, inventory("/two", "/two", &[]));
    let (boundary, error) = stopped(&attempt);
    assert_eq!(boundary, "create_policy");
    let EntryError::Discovery(crate::ResolveError::Destinations { candidates, .. }) = error else {
        panic!("destinations: {error:?}")
    };
    assert_eq!(candidates, &["@1/fresh".to_string(), "@2/fresh".to_string()]);
    assert!(
        !attempt
            .journal
            .iter()
            .any(|r| matches!(r, AttemptRecord::ReadIssued(r) if matches!(r.kind, ReadKind::Destination { .. })))
    );
}

#[cfg(feature = "scaffold-rekon")]
#[test]
fn destination_absence_precedes_adapter_work_and_present_stops_creation() {
    for (evidence, reached_adapter) in [(DestinationEvidence::Absent, true), (DestinationEvidence::Present, false)] {
        let mut input = invocation_roots("@2/fresh", vec!["/one".into(), "/two".into()]);
        input.generator = crate::scaffold::Choice::Default;
        input.registry = rekon_registry();
        let mut attempt = EntryAttempt::start(input).unwrap();
        supply(&mut attempt, Vec::new());
        supply_project(&mut attempt, inventory("/two", "/two", &[]));
        let destination = request(&attempt);
        let ReadKind::Destination { path, purpose } = destination.kind.clone() else {
            panic!("destination kind")
        };
        assert_eq!(path, PathBuf::from("/two/fresh"));
        assert_eq!(purpose, DestinationPurpose::Preparation);
        supply_observation(&mut attempt, Ok(Observation::Destination(evidence)));
        let (boundary, error) = stopped(&attempt);
        let validated = attempt
            .journal
            .iter()
            .any(|r| matches!(r, AttemptRecord::Directive(Directive::ValidateGenerator)));
        if reached_adapter {
            // With two configured roots the external adapter's declared
            // contract refuses right at adapter validation — after absence.
            assert_eq!(boundary, "generator_spec");
            assert!(validated);
            assert!(matches!(error, EntryError::Generator(_)));
        } else {
            assert_eq!(boundary, "destination_read");
            assert!(!validated);
            assert!(matches!(error, EntryError::DestinationExists { path } if path.as_path() == Path::new("/two/fresh")));
        }
    }
}

#[cfg(feature = "scaffold-rekon")]
#[test]
fn external_rekon_keeps_its_documented_single_root_divergence() {
    let mut input = invocation_roots("fresh", vec!["/only".into()]);
    input.generator = crate::scaffold::Choice::Default;
    input.registry = rekon_registry();
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/only", "/only", &[]));
    supply_observation(&mut attempt, Ok(Observation::Destination(DestinationEvidence::Absent)));
    let EntryDecision::ScaffoldAndStart {
        destination,
        generator,
        session,
        ..
    } = plan(&attempt).decision()
    else {
        panic!("scaffold decision: {:?}", attempt.snapshot())
    };
    assert_eq!(destination.path, PathBuf::from("/only/fresh"));
    assert_eq!(destination.slot, 1);
    assert_eq!(generator.generator, "rk");
    assert_eq!(session.name, "fresh");
    // External rekon needs no observed defaults; no defaults read was issued.
    assert!(!reads(&attempt).iter().any(|request| matches!(request.kind, ReadKind::GeneratorDefaults { .. })));
    let action::DecisionBasis::Creation(basis) = plan(&attempt).basis() else {
        panic!("creation basis")
    };
    assert!(basis.defaults.is_none());
    // Binding rechecks fresh name availability and destination absence.
    let exported = export_new_work(&mut attempt, Vec::new(), Observation::Destination(DestinationEvidence::Absent));
    assert_eq!(
        exported.shell,
        "'rekon' 'fresh' && cd -P '/only/fresh' && 'tmux' '-S' '/no/socket/read/by/core' 'new-session' '-s' 'fresh' '-n' 'fresh' '-c' '/only/fresh'"
    );
}

#[cfg(feature = "scaffold-rekon-native")]
#[test]
fn required_defaults_are_observed_once_and_the_generator_materializes_once() {
    let mut input = invocation_roots("fresh", vec!["/only".into()]);
    input.generator = crate::scaffold::Choice::Default;
    input.registry = crate::scaffold::Config::parse(None, Some("[scaffold.generators.rn]\nadapter = \"rekon-native\"\n")).unwrap();
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/only", "/only", &[]));
    supply_observation(&mut attempt, Ok(Observation::Destination(DestinationEvidence::Absent)));
    let defaults_request = request(&attempt);
    let ReadKind::GeneratorDefaults { cwd, needs } = defaults_request.kind.clone() else {
        panic!("defaults kind")
    };
    assert_eq!(cwd, PathBuf::from("/does/not/need/to/exist"));
    assert_eq!(needs, DefaultNeeds { author: true, license: true });
    // Explicitly absent license is a completed fact; author is observed.
    supply_observation(
        &mut attempt,
        Ok(Observation::Defaults(GeneratorDefaults {
            author: Some("Observed Author".into()),
            license: None,
        })),
    );
    let EntryDecision::ScaffoldAndStart { generator, .. } = plan(&attempt).decision() else {
        panic!("scaffold decision: {:?}", attempt.snapshot())
    };
    let action::DecisionBasis::Creation(basis) = plan(&attempt).basis() else {
        panic!("creation basis")
    };
    assert_eq!(basis.defaults.as_ref(), Some(&defaults_request));
    assert_eq!(basis.generator, "rn");
    // Exactly one materialization with the ACTUAL facts: the observed author
    // is baked into the program; no fake-empty re-resolution happened.
    let program = generator.program.shell(tta_command::Handoff::Run).unwrap();
    assert!(program.contains("Observed Author"), "{program}");
    for directive in [
        Directive::RankCandidates,
        Directive::CreatePolicy,
        Directive::ValidateGenerator,
        Directive::PrepareCreation,
    ] {
        assert_eq!(
            attempt.journal.iter().filter(|r| **r == AttemptRecord::Directive(directive)).count(),
            1,
            "one {directive:?}"
        );
    }
    let exported = export_new_work(&mut attempt, Vec::new(), Observation::Destination(DestinationEvidence::Absent));
    assert!(
        exported.shell.starts_with("'mkdir' '-p' '/only/fresh' && cd -P '/only/fresh'"),
        "{}",
        exported.shell
    );
}

#[cfg(feature = "scaffold-rekon-native")]
#[test]
fn adapter_option_mistakes_stop_at_generator_validation_before_defaults_or_creation() {
    let mut input = invocation_roots("fresh", vec!["/only".into()]);
    input.generator = crate::scaffold::Choice::Named("rn".into());
    input.registry = crate::scaffold::Config::parse(
        None,
        Some("[scaffold.generators.rn]\nadapter = \"rekon-native\"\n\n[scaffold.generators.rn.options]\nbrunch = \"main\"\n"),
    )
    .unwrap();
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/only", "/only", &[]));
    supply_observation(&mut attempt, Ok(Observation::Destination(DestinationEvidence::Absent)));
    let (boundary, error) = stopped(&attempt);
    assert_eq!(boundary, "generator_spec");
    assert!(matches!(error, EntryError::Generator(_)));
    assert!(!reads(&attempt).iter().any(|request| matches!(request.kind, ReadKind::GeneratorDefaults { .. })));
}

// --- new-work binding and lowering ---

#[test]
fn fresh_session_name_collision_at_binding_fails_closed_without_reranking() {
    let mut attempt = EntryAttempt::start(invocation_roots("@2/foo", vec!["/r1".into(), "/r2".into()])).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/r2", "/r2", &[("foo", "/r2/foo")]));
    let original = plan(&attempt).clone();
    deliver(&mut attempt);
    // Someone created a session named foo between planning and delivery.
    supply(&mut attempt, vec![session(9, "foo", None)]);
    supply_observation(&mut attempt, Ok(Observation::ProjectIdentity("/r2/foo".into())));
    let (boundary, error) = stopped(&attempt);
    assert_eq!(boundary, "binding_check");
    assert!(matches!(error, EntryError::NameCollision { name, .. } if name == "foo"));
    assert_eq!(attempt.snapshot().plan.as_ref(), Some(&original));
    assert!(attempt.snapshot().bound.is_none());
    assert_eq!(
        attempt
            .journal
            .iter()
            .filter(|r| **r == AttemptRecord::Directive(Directive::RankCandidates))
            .count(),
        1
    );
}

#[test]
fn changed_route_and_changed_destination_fail_closed_at_binding() {
    // A symlink retarget between planning and binding changes the physical
    // directory the chosen route resolves to.
    let mut attempt = EntryAttempt::start(invocation_roots("@2/foo", vec!["/r1".into(), "/r2".into()])).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/r2", "/r2", &[("foo", "/r2/foo")]));
    deliver(&mut attempt);
    supply(&mut attempt, Vec::new());
    supply_observation(&mut attempt, Ok(Observation::ProjectIdentity("/elsewhere/foo".into())));
    let (boundary, error) = stopped(&attempt);
    assert_eq!(boundary, "binding_check");
    let EntryError::RouteChanged { expected, observed, .. } = error else {
        panic!("route change: {error:?}")
    };
    assert_eq!((expected.as_path(), observed.as_path()), (Path::new("/r2/foo"), Path::new("/elsewhere/foo")));
}

#[cfg(feature = "scaffold-rekon")]
#[test]
fn occupied_creation_destination_at_binding_requires_a_new_attempt() {
    let mut input = invocation_roots("fresh", vec!["/only".into()]);
    input.generator = crate::scaffold::Choice::Default;
    input.registry = rekon_registry();
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/only", "/only", &[]));
    supply_observation(&mut attempt, Ok(Observation::Destination(DestinationEvidence::Absent)));
    deliver(&mut attempt);
    supply(&mut attempt, Vec::new());
    // The creation root is verified unchanged first; only then does the
    // binding destination lstat report the new occupant.
    let pending = request(&attempt);
    assert!(matches!(pending.kind, ReadKind::CreationRootIdentity { .. }));
    supply_observation(&mut attempt, Ok(Observation::ProjectIdentity("/only".into())));
    supply_observation(&mut attempt, Ok(Observation::Destination(DestinationEvidence::Present)));
    let (boundary, error) = stopped(&attempt);
    assert_eq!(boundary, "binding_check");
    assert!(matches!(error, EntryError::DestinationChanged { path } if path.as_path() == Path::new("/only/fresh")));
}

#[test]
fn switch_client_creation_detaches_then_switches_with_literal_startup_argv() {
    let mut input = invocation_roots("@1/foo", vec!["/r1".into()]);
    input.context.client = ClientEntry::SwitchWithinServer;
    input.intent.startup = vec!["editor".into(), "file name;".into()];
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/r1", "/r1", &[("foo", "/r1/foo")]));
    let exported = export_new_work(&mut attempt, Vec::new(), Observation::ProjectIdentity("/r1/foo".into()));
    let Expression::And(and) = &exported.expression else {
        panic!("short-circuit sequence")
    };
    assert_eq!(and.steps.len(), 3);
    let Expression::Command(create) = &and.steps[1] else { panic!("create step") };
    let args: Vec<_> = create.args.iter().map(|word| word.as_os_str().to_str().unwrap()).collect();
    assert_eq!(
        args,
        [
            "-S",
            "/no/socket/read/by/core",
            "new-session",
            "-d",
            "-s",
            "foo",
            "-n",
            "foo",
            "-c",
            "/r1/foo",
            "--",
            "editor",
            // The trailing semicolon is argv-escaped, never shell source.
            "file name\\;"
        ]
    );
    let Expression::Command(switch) = &and.steps[2] else { panic!("switch step") };
    assert_eq!(switch.args.last().unwrap().as_os_str(), "=foo");
    // A lone executable stays one argv value through the sh wrapper.
    let mut input = invocation_roots("@1/foo", vec!["/r1".into()]);
    input.context.client = ClientEntry::SwitchWithinServer;
    input.intent.startup = vec!["solo prog".into()];
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/r1", "/r1", &[("foo", "/r1/foo")]));
    let exported = export_new_work(&mut attempt, Vec::new(), Observation::ProjectIdentity("/r1/foo".into()));
    let Expression::And(and) = &exported.expression else { panic!("sequence") };
    let Expression::Command(create) = &and.steps[1] else { panic!("create") };
    assert_eq!(
        create.args.iter().map(|word| word.as_os_str().to_str().unwrap()).collect::<Vec<_>>()[..],
        [
            "-S",
            "/no/socket/read/by/core",
            "new-session",
            "-d",
            "-s",
            "foo",
            "-n",
            "foo",
            "-c",
            "/r1/foo",
            "--",
            "/bin/sh",
            "-c",
            "exec \"$0\"",
            "solo prog"
        ]
    );
}

#[test]
fn window_policy_and_directory_override_belong_to_new_work_only() {
    for (window, directory, expect_n) in [
        (InitialWindow::Named("edit: main".into()), Some("/other/dir"), Some("edit: main")),
        (InitialWindow::Unnamed, None, None),
        (InitialWindow::AfterSession, None, Some("foo")),
    ] {
        let mut input = invocation_roots("@1/foo", vec!["/r1".into()]);
        input.intent.window = window.clone();
        input.intent.directory = directory.map(PathBuf::from);
        let mut attempt = EntryAttempt::start(input).unwrap();
        supply(&mut attempt, Vec::new());
        supply_project(&mut attempt, inventory("/r1", "/r1", &[("foo", "/r1/foo")]));
        let exported = export_new_work(&mut attempt, Vec::new(), Observation::ProjectIdentity("/r1/foo".into()));
        let expected_dir = directory.unwrap_or("/r1/foo");
        assert!(exported.shell.contains(&format!("'-c' '{expected_dir}'")), "{}", exported.shell);
        assert!(exported.shell.contains(&format!("cd -P '{expected_dir}'")), "{}", exported.shell);
        match expect_n {
            Some(window) => assert!(exported.shell.contains(&format!("'-n' '{window}'")), "{}", exported.shell),
            None => assert!(!exported.shell.contains("'-n'"), "{}", exported.shell),
        }
    }
    // Startup/window/directory fields never leak into existing-work types.
    let mut input = invocation("project");
    input.intent.startup = vec!["editor".into()];
    input.intent.window = InitialWindow::Named("editor".into());
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, vec![orphan()]);
    let exported = export(&mut attempt, vec![orphan()]);
    assert!(!exported.shell.contains("--"));
    assert!(!exported.shell.contains("'-n'"));
}

#[test]
fn explicit_session_name_and_input_validation_for_new_work() {
    let mut input = invocation_roots("@2/foo", vec!["/r1".into(), "/r2".into()]);
    input.intent.session_name = Some("team-foo".into());
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/r2", "/r2", &[("foo", "/r2/foo")]));
    let EntryDecision::StartProject { session, .. } = plan(&attempt).decision() else {
        panic!("start decision")
    };
    assert_eq!(session.name, "team-foo");
    let exported = export_new_work(&mut attempt, Vec::new(), Observation::ProjectIdentity("/r2/foo".into()));
    assert!(exported.shell.contains("'-s' 'team-foo'"), "{}", exported.shell);
    // Invalid new-work inputs are rejected before any host read.
    let relative_root = || {
        let mut input = invocation_roots("foo", vec!["/r1".into()]);
        input.intent.roots = vec![PathBuf::from("relative")];
        input
    };
    let bad_session_name = || {
        let mut input = invocation_roots("foo", vec!["/r1".into()]);
        input.intent.session_name = Some("bad:name".into());
        input
    };
    let bad_window = || {
        let mut input = invocation_roots("foo", vec!["/r1".into()]);
        input.intent.window = InitialWindow::Named("\u{7}".into());
        input
    };
    let bad_startup = || {
        let mut input = invocation_roots("foo", vec!["/r1".into()]);
        input.intent.startup = vec![OsString::from_vec(b"bad\0argv".to_vec())];
        input
    };
    for input in [relative_root(), bad_session_name(), bad_window(), bad_startup()] {
        assert!(EntryAttempt::start(input).is_err());
    }
}

// --- Execute delivery, effect lifecycle and terminal delegation ---

/// A local inside start with a live nonempty server and UTF-8 startup argv:
/// execute with native capability chooses the native shape BEFORE any
/// mutation, walking directory → native create → terminal tail. Delivery
/// itself happens once the plan exists.
fn executed_start(input: Invocation) -> EntryAttempt {
    EntryAttempt::start(input).unwrap()
}

fn effect(attempt: &mut EntryAttempt) -> EffectRequest {
    match attempt.waiting() {
        Waiting::Effect(effect) => effect.clone(),
        _ => panic!("expected a pending effect"),
    }
}

fn start_effect(attempt: &mut EntryAttempt) -> EffectRequest {
    let effect = effect(attempt);
    attempt.advance(Event::EffectStarted(effect.id)).unwrap();
    effect
}

fn finish_effect(attempt: &mut EntryAttempt, receipt: EffectReceipt) {
    let Waiting::InFlight(id) = attempt.waiting() else {
        panic!("expected an in-flight effect: {:?}", attempt.snapshot())
    };
    attempt.advance(Event::EffectFinished(EffectCompletion { id, result: Ok(receipt) })).unwrap();
}

fn native_start_input(startup: Vec<OsString>) -> Invocation {
    let mut input = invocation_roots("@1/foo", vec!["/r1".into()]);
    input.context.client = ClientEntry::SwitchWithinServer;
    input.intent.startup = startup;
    input
}

fn drive_native_start_to_bound(attempt: &mut EntryAttempt) {
    supply(attempt, Vec::new());
    supply_project(attempt, inventory("/r1", "/r1", &[("foo", "/r1/foo")]));
    attempt.advance(Event::Deliver(Delivery::Execute { native: true })).unwrap();
    supply(attempt, vec![session(7, "other", None)]);
    supply_observation(attempt, Ok(Observation::ProjectIdentity("/r1/foo".into())));
}

#[test]
fn execute_of_existing_work_dispatches_one_terminal_block_and_completes() {
    let mut attempt = invocation("project").into_attempt();
    supply(&mut attempt, vec![orphan()]);
    attempt.advance(Event::Deliver(Delivery::Execute { native: true })).unwrap();
    supply(&mut attempt, vec![orphan()]);
    let effect = effect(&mut attempt);
    assert!(effect.is_terminal());
    let EffectKind::Terminal { expression } = &effect.kind else {
        panic!("terminal effect: {:?}", effect.kind)
    };
    assert_eq!(expression.steps().len(), 1);
    let Expression::Command(command) = &expression.steps()[0] else {
        panic!("queue command")
    };
    assert_eq!(command.program.as_os_str(), "tmux");
    start_effect(&mut attempt);
    finish_effect(&mut attempt, EffectReceipt::Terminal { code: Some(0) });
    match attempt.waiting() {
        Waiting::Finished(AttemptOutcome::Completed { effects }) => {
            assert_eq!(effects.finished.len(), 1);
            assert!(matches!(effects.finished[0].1, EffectReceipt::Terminal { code: Some(0) }));
            assert!(effects.in_flight.is_empty());
        }
        _ => panic!("completed outcome expected"),
    }
}

trait IntoAttempt {
    fn into_attempt(self) -> EntryAttempt;
}
impl IntoAttempt for Invocation {
    fn into_attempt(self) -> EntryAttempt {
        EntryAttempt::start(self).unwrap()
    }
}

#[test]
fn native_shape_requires_local_live_inside_representable_and_capable() {
    // Eligible: native shape, and export still lowers the COMPLETE block.
    let mut attempt = executed_start(native_start_input(vec!["editor".into()]));
    drive_native_start_to_bound(&mut attempt);
    let directory = effect(&mut attempt);
    assert!(matches!(directory.kind, EffectKind::CheckCreatedDirectory { ref path } if path == Path::new("/r1/foo")));
    assert_eq!(
        attempt.snapshot().bound.as_ref().unwrap().shape(),
        action::ExecutionShape::NativeCreateThenEnter
    );
    // Cold (absent) server, empty live server, outside client, raw argv and
    // an explicit CLI-only host each keep the complete terminal block.
    for (client, startup, sessions, native) in [
        (ClientEntry::SwitchWithinServer, vec!["editor".into()], SessionInventory::Absent, true),
        (
            ClientEntry::SwitchWithinServer,
            vec!["editor".into()],
            SessionInventory::Present(Vec::new()),
            true,
        ),
        (
            ClientEntry::AttachTerminal,
            vec!["editor".into()],
            SessionInventory::Present(vec![session(7, "other", None)]),
            true,
        ),
        (
            ClientEntry::SwitchWithinServer,
            vec![OsString::from_vec(b"raw-\xff".to_vec())],
            SessionInventory::Present(vec![session(7, "other", None)]),
            true,
        ),
        (
            ClientEntry::SwitchWithinServer,
            vec!["editor".into()],
            SessionInventory::Present(vec![session(7, "other", None)]),
            false,
        ),
    ] {
        let mut input = native_start_input(startup);
        input.context.client = client;
        let mut attempt = EntryAttempt::start(input).unwrap();
        supply(&mut attempt, Vec::new());
        supply_project(&mut attempt, inventory("/r1", "/r1", &[("foo", "/r1/foo")]));
        attempt.advance(Event::Deliver(Delivery::Execute { native })).unwrap();
        supply(
            &mut attempt,
            match &sessions {
                SessionInventory::Absent => Vec::new(),
                SessionInventory::Present(list) => list.clone(),
            },
        );
        supply_observation(&mut attempt, Ok(Observation::ProjectIdentity("/r1/foo".into())));
        let effect = effect(&mut attempt);
        assert!(
            matches!(effect.kind, EffectKind::Terminal { .. }),
            "terminal block by chosen policy: {:?}",
            effect.kind
        );
        assert_eq!(attempt.snapshot().bound.as_ref().unwrap().shape(), action::ExecutionShape::TerminalBlock);
    }
}

#[test]
fn native_start_walks_directory_create_and_terminal_tail() {
    let mut attempt = executed_start(native_start_input(vec!["editor".into(), "file;".into()]));
    drive_native_start_to_bound(&mut attempt);
    start_effect(&mut attempt);
    finish_effect(&mut attempt, EffectReceipt::Directory);
    let create = effect(&mut attempt);
    let EffectKind::CreateNative { invocation, directory } = create.kind else {
        panic!("native create: {:?}", create.kind)
    };
    assert_eq!(directory, PathBuf::from("/r1/foo"));
    let argv = invocation.argv().unwrap();
    assert!(argv.contains(&"-d".to_owned()));
    assert!(argv.windows(2).any(|w| w[0] == "--" && w[1] == "/bin/sh") || argv.contains(&"--".to_owned()));
    start_effect(&mut attempt);
    finish_effect(&mut attempt, EffectReceipt::Created);
    let tail = effect(&mut attempt);
    assert!(tail.is_terminal());
    let EffectKind::Terminal { expression } = tail.kind else {
        panic!("tail: {:?}", tail.kind)
    };
    // The tail is cd + exact switch-client, never a second creation.
    let Expression::And(and) = expression else {
        panic!("tail sequence: {expression:?}")
    };
    assert_eq!(and.steps.len(), 2);
    assert!(matches!(and.steps.first(), Some(Expression::ChangeDir(_))));
    let Expression::Command(switch) = &and.steps[1] else { panic!("switch queue") };
    let args: Vec<_> = switch.args.iter().map(|word| word.as_os_str().to_str().unwrap()).collect();
    assert_eq!(&args[args.len() - 3..], &["switch-client", "-t", "=foo"]);
    start_effect(&mut attempt);
    finish_effect(&mut attempt, EffectReceipt::Terminal { code: Some(0) });
    assert!(matches!(attempt.waiting(), Waiting::Finished(AttemptOutcome::Completed { .. })));
    // The export of the same eligible binding is the COMPLETE CLI snapshot.
    let mut attempt = EntryAttempt::start(native_start_input(vec!["editor".into()])).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/r1", "/r1", &[("foo", "/r1/foo")]));
    deliver(&mut attempt);
    supply(&mut attempt, vec![session(7, "other", None)]);
    supply_observation(&mut attempt, Ok(Observation::ProjectIdentity("/r1/foo".into())));
    match attempt.waiting() {
        Waiting::Finished(AttemptOutcome::Exported(exported)) => {
            assert!(matches!(exported.expression, Expression::And(_)), "complete short-circuit block");
        }
        _ => panic!("exported outcome expected"),
    }
}

#[cfg(feature = "scaffold-rekon")]
fn scaffold_execute_input() -> Invocation {
    let mut input = invocation_roots("fresh", vec!["/only".into()]);
    input.generator = crate::scaffold::Choice::Default;
    input.registry = rekon_registry();
    input.context.client = ClientEntry::SwitchWithinServer;
    input
}

#[cfg(feature = "scaffold-rekon")]
fn drive_scaffold_to_generate(attempt: &mut EntryAttempt) {
    supply(attempt, Vec::new());
    supply_project(attempt, inventory("/only", "/only", &[]));
    supply_observation(attempt, Ok(Observation::Destination(DestinationEvidence::Absent)));
    attempt.advance(Event::Deliver(Delivery::Execute { native: true })).unwrap();
    supply(attempt, vec![session(7, "other", None)]);
    supply_observation(attempt, Ok(Observation::ProjectIdentity("/only".into())));
    supply_observation(attempt, Ok(Observation::Destination(DestinationEvidence::Absent)));
}

#[cfg(feature = "scaffold-rekon")]
#[test]
fn native_scaffold_generates_before_directory_creation_and_terminal() {
    let mut attempt = executed_start(scaffold_execute_input());
    drive_scaffold_to_generate(&mut attempt);
    let generate = effect(&mut attempt);
    assert!(matches!(generate.kind, EffectKind::Generate { .. }));
    start_effect(&mut attempt);
    finish_effect(&mut attempt, EffectReceipt::Generated);
    let check = effect(&mut attempt);
    assert!(matches!(check.kind, EffectKind::CheckCreatedDirectory { ref path } if path == Path::new("/only/fresh")));
    start_effect(&mut attempt);
    finish_effect(&mut attempt, EffectReceipt::Directory);
    start_effect(&mut attempt);
    finish_effect(&mut attempt, EffectReceipt::Created);
    assert!(effect(&mut attempt).is_terminal());
}

#[cfg(feature = "scaffold-rekon")]
#[test]
fn generation_failure_prevents_every_later_effect_with_no_cli_fallback() {
    let mut attempt = executed_start(scaffold_execute_input());
    drive_scaffold_to_generate(&mut attempt);
    start_effect(&mut attempt);
    let Waiting::InFlight(id) = attempt.waiting() else { panic!("in flight") };
    attempt
        .advance(Event::EffectFinished(EffectCompletion {
            id,
            result: Err(EffectFailure {
                source: "generator exited 1".into(),
                mutation: MutationKnowledge::MayHaveOccurred,
            }),
        }))
        .unwrap();
    let (boundary, cause) = stopped(&attempt);
    assert_eq!(boundary, "run_generate_in_flight");
    let EntryError::Effect { effect, failure } = cause else {
        panic!("effect cause: {cause:?}")
    };
    assert!(matches!(effect.kind, EffectKind::Generate { .. }));
    assert_eq!(failure.mutation, MutationKnowledge::MayHaveOccurred);
    assert!(!attempt.journal.iter().any(|r| matches!(r, AttemptRecord::EffectIssued(e) if e.is_terminal())));
}

#[test]
fn native_create_failure_keeps_earlier_receipts_and_never_falls_back() {
    let mut attempt = executed_start(native_start_input(Vec::new()));
    drive_native_start_to_bound(&mut attempt);
    start_effect(&mut attempt);
    finish_effect(&mut attempt, EffectReceipt::Directory);
    start_effect(&mut attempt);
    let Waiting::InFlight(id) = attempt.waiting() else { panic!("in flight") };
    attempt
        .advance(Event::EffectFinished(EffectCompletion {
            id,
            result: Err(EffectFailure {
                source: "server rejected new-session".into(),
                mutation: MutationKnowledge::MayHaveOccurred,
            }),
        }))
        .unwrap();
    let Waiting::Finished(AttemptOutcome::Stopped { effects, cause, .. }) = attempt.waiting() else {
        panic!("stopped: {:?}", attempt.snapshot())
    };
    assert_eq!(effects.finished, vec![(id_predecessor(&attempt), EffectReceipt::Directory)]);
    let EntryError::Effect { effect, failure } = &**cause else {
        panic!("effect cause: {cause:?}")
    };
    assert!(matches!(effect.kind, EffectKind::CreateNative { .. }));
    assert_eq!(failure.mutation, MutationKnowledge::MayHaveOccurred);
    // No CLI terminal block is ever dispatched after the failed mutation.
    assert!(!attempt.journal.iter().any(|r| matches!(r, AttemptRecord::EffectIssued(e) if e.is_terminal())));
}

fn id_predecessor(attempt: &EntryAttempt) -> EffectId {
    attempt
        .journal
        .iter()
        .find_map(|record| match record {
            AttemptRecord::EffectFinished(id) => Some(*id),
            _ => None,
        })
        .expect("one finished effect")
}

#[test]
fn terminal_failure_status_is_an_honest_possible_mutation_stop() {
    let mut attempt = invocation("project").into_attempt();
    supply(&mut attempt, vec![orphan()]);
    attempt.advance(Event::Deliver(Delivery::Execute { native: false })).unwrap();
    supply(&mut attempt, vec![orphan()]);
    start_effect(&mut attempt);
    let Waiting::InFlight(id) = attempt.waiting() else { panic!("in flight") };
    attempt
        .advance(Event::EffectFinished(EffectCompletion {
            id,
            result: Err(EffectFailure {
                source: "aggregate block exited 1".into(),
                mutation: MutationKnowledge::MayHaveOccurred,
            }),
        }))
        .unwrap();
    let (_, cause) = stopped(&attempt);
    assert!(matches!(cause, EntryError::Effect { .. }));
}

#[test]
fn delegation_transfers_only_an_undispatched_terminal_request() {
    let mut attempt = invocation("project").into_attempt();
    supply(&mut attempt, vec![orphan()]);
    attempt.advance(Event::Deliver(Delivery::Execute { native: false })).unwrap();
    supply(&mut attempt, vec![orphan()]);
    let effect = effect(&mut attempt);
    // Wrong ID is rejected without state change.
    let wrong = EffectId {
        attempt: effect.id.attempt,
        sequence: effect.id.sequence + 100,
    };
    assert!(matches!(
        attempt.advance(Event::DelegateTerminal(wrong)),
        Err(ProtocolError::EffectMismatch { .. })
    ));
    assert!(matches!(attempt.waiting(), Waiting::Effect(_)));
    attempt.advance(Event::DelegateTerminal(effect.id)).unwrap();
    match attempt.waiting() {
        Waiting::Finished(AttemptOutcome::Delegated { terminal, effects }) => {
            assert_eq!(*terminal, effect.id);
            assert!(effects.finished.is_empty());
        }
        _ => panic!("delegated outcome expected"),
    }
    // After delegation the attempt is finished.
    assert!(matches!(attempt.advance(Event::Cancel), Err(ProtocolError::Finished)));
    // A started terminal cannot be delegated by the next attempt owner.
    let mut attempt = invocation("project").into_attempt();
    supply(&mut attempt, vec![orphan()]);
    attempt.advance(Event::Deliver(Delivery::Execute { native: false })).unwrap();
    supply(&mut attempt, vec![orphan()]);
    let effect = start_effect(&mut attempt);
    assert!(matches!(
        attempt.advance(Event::DelegateTerminal(effect.id)),
        Err(ProtocolError::NotDelegatable)
    ));
    assert!(matches!(attempt.waiting(), Waiting::InFlight(_)));
}

#[test]
fn effect_correlation_rejects_duplicates_and_wrong_receipts_without_state_change() {
    let mut attempt = executed_start(native_start_input(Vec::new()));
    drive_native_start_to_bound(&mut attempt);
    let effect = effect(&mut attempt);
    // Finishing before starting, wrong ID, and duplicate start are rejected.
    assert!(matches!(
        attempt.advance(Event::EffectFinished(EffectCompletion {
            id: effect.id,
            result: Ok(EffectReceipt::Directory)
        })),
        Err(ProtocolError::NoPendingEffect)
    ));
    let wrong = EffectId {
        attempt: effect.id.attempt,
        sequence: effect.id.sequence + 1,
    };
    assert!(matches!(
        attempt.advance(Event::EffectStarted(wrong)),
        Err(ProtocolError::EffectMismatch { .. })
    ));
    attempt.advance(Event::EffectStarted(effect.id)).unwrap();
    assert!(matches!(
        attempt.advance(Event::EffectStarted(effect.id)),
        Err(ProtocolError::AlreadyStarted(_))
    ));
    assert!(matches!(attempt.waiting(), Waiting::InFlight(_)));
    // A receipt of the wrong shape is rejected before the effect is consumed.
    assert!(matches!(
        attempt.advance(Event::EffectFinished(EffectCompletion {
            id: effect.id,
            result: Ok(EffectReceipt::Created)
        })),
        Err(ProtocolError::ReceiptShape { .. })
    ));
    finish_effect(&mut attempt, EffectReceipt::Directory);
    // And an unexpected finish after the transition is stale.
    assert!(matches!(
        attempt.advance(Event::EffectFinished(EffectCompletion {
            id: effect.id,
            result: Ok(EffectReceipt::Directory)
        })),
        Err(ProtocolError::NoPendingEffect)
    ));
}

#[test]
fn cancellation_preserves_prior_receipts_and_inflight_uncertainty() {
    // Cancel before dispatch prevents it; no terminal effect is ever issued.
    let mut attempt = executed_start(native_start_input(Vec::new()));
    drive_native_start_to_bound(&mut attempt);
    assert!(matches!(attempt.waiting(), Waiting::Effect(_)));
    attempt.advance(Event::Cancel).unwrap();
    match attempt.waiting() {
        Waiting::Finished(AttemptOutcome::Cancelled { effects, .. }) => {
            assert!(effects.in_flight.is_empty());
            assert!(effects.finished.is_empty());
        }
        _ => panic!("cancelled outcome expected"),
    }
    // Cancel after dispatch keeps uncertainty and earlier receipts.
    let mut attempt = executed_start(native_start_input(Vec::new()));
    drive_native_start_to_bound(&mut attempt);
    start_effect(&mut attempt);
    let Waiting::InFlight(id) = attempt.waiting() else { panic!("in flight") };
    attempt.advance(Event::Cancel).unwrap();
    match attempt.waiting() {
        Waiting::Finished(AttemptOutcome::Cancelled { effects, .. }) => {
            assert_eq!(effects.in_flight, vec![id]);
        }
        _ => panic!("cancelled outcome expected"),
    }
}

#[cfg(feature = "scaffold-rekon")]
#[test]
fn changed_creation_root_stops_before_the_destination_lstat_is_requested() {
    let mut input = scaffold_execute_input();
    input.generator = crate::scaffold::Choice::Default;
    let mut attempt = EntryAttempt::start(input).unwrap();
    supply(&mut attempt, Vec::new());
    supply_project(&mut attempt, inventory("/only", "/only", &[]));
    supply_observation(&mut attempt, Ok(Observation::Destination(DestinationEvidence::Absent)));
    deliver(&mut attempt);
    supply(&mut attempt, Vec::new());
    let pending = request(&attempt);
    let ReadKind::CreationRootIdentity { root, expected } = &pending.kind else {
        panic!("root identity first: {pending:?}")
    };
    assert_eq!((root.as_path(), expected.as_path()), (Path::new("/only"), Path::new("/only")));
    supply_observation(&mut attempt, Ok(Observation::ProjectIdentity("/moved".into())));
    let (boundary, cause) = stopped(&attempt);
    assert_eq!(boundary, "binding_evidence");
    assert!(matches!(cause, EntryError::CreationRootChanged { expected, observed, .. } if expected == Path::new("/only") && observed == Path::new("/moved")));
    // The destination lstat was never requested after the changed root.
    assert!(
        !attempt
            .journal
            .iter()
            .any(|r| matches!(r, AttemptRecord::ReadIssued(r) if matches!(r.kind, ReadKind::Destination { purpose: DestinationPurpose::Binding, .. })))
    );
}
