//! Read-only structured inventory (`--inventory=json`) and `tmuxLsd`-style
//! workspace table (`--inventory` / `--inventory=table`).
use std::collections::BTreeSet;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use clap::ValueEnum;
use serde::Serialize;
use tta_launcher::entry::{
    catalog::{self, Candidate, CatalogQuery, Input as CatalogInput, ProjectSelector},
    context,
    protocol::ReadKind,
    select::WorkspaceKey,
};
use tta_runner::observe::{self, local as read_local};

use crate::{Args, desktop, overrides, session_backend};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub(crate) enum Format {
    #[default]
    Table,
    Json,
}

#[derive(Debug, Serialize)]
struct InventoryPayload {
    schema_version: u32,
    now: i64,
    windows: Vec<desktop::ListedWindow>,
    workspaces: Vec<WorkspaceItem>,
    projects: Vec<ProjectItem>,
    health: InventoryHealth,
}

#[derive(Debug, Serialize)]
struct WorkspaceViewItem {
    id: String,
    name: String,
    attached: u32,
    windows: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    created: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    activity: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_attached: Option<i64>,
}

#[derive(Debug, Serialize)]
struct WorkspaceItem {
    selector: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    group: Option<String>,
    attached: u32,
    is_attached: bool,
    windows: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    created: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    activity: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_attached: Option<i64>,
    views: Vec<WorkspaceViewItem>,
}

#[derive(Debug, Serialize)]
struct ProjectItem {
    selector: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    root_slot: Option<usize>,
    path: String,
}

#[derive(Debug, Serialize)]
struct SourceStatus {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    backend: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Debug, Serialize)]
struct ProjectSourceStatus {
    ok: bool,
    complete: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Debug, Serialize)]
struct InventoryHealth {
    windows: SourceStatus,
    sessions: SourceStatus,
    projects: ProjectSourceStatus,
    warnings: Vec<String>,
}

pub(crate) fn run(args: &Args, format: Format) -> Result<ExitCode> {
    let backend = args.backend.unwrap_or_default();
    let mut sessions = session_backend(backend);
    let mut query = CatalogQuery::acquire(CatalogInput {
        scope: context::Scope {
            origin: context::Origin::Local { host: "local".into() },
            cwd: None,
        },
        overrides: overrides(args),
    });
    {
        let scope = match query.waiting() {
            catalog::Waiting::Read(request) => (*request.scope).clone(),
            _ => anyhow::bail!("catalog must start with a context read"),
        };
        let mut observer = read_local::Local::acquire(scope, &mut sessions).expect("local acquisition for an inventory query");
        observe::drive_reads(&mut query, &mut observer).context("inventory read driver")?;
    }
    let report = match query.waiting() {
        catalog::Waiting::Finished(catalog::Outcome::Report(report)) => report,
        catalog::Waiting::Finished(catalog::Outcome::Cancelled { boundary }) => anyhow::bail!("catalog cancelled at {boundary}"),
        _ => anyhow::bail!("catalog ended without a report"),
    };

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let mut warnings = Vec::new();
    for error in &report.errors {
        warnings.push(format!("{error:#}"));
    }

    let mut session_error: Option<String> = None;
    let mut project_errors: Vec<String> = Vec::new();
    let mut saw_projects_source = false;
    for source in &report.sources {
        match (&source.request.kind, &source.result) {
            (ReadKind::Sessions { .. }, Err(error)) => {
                let msg = format!("{error:#}");
                warnings.push(format!("sessions: {msg}"));
                session_error = Some(msg);
            }
            (ReadKind::Projects { .. }, Ok(_)) => {
                saw_projects_source = true;
            }
            (ReadKind::Projects { root, .. }, Err(error)) => {
                let msg = format!("{}: {error:#}", root.display());
                warnings.push(format!("project root {msg}"));
                project_errors.push(msg);
            }
            (_, Err(error)) => {
                warnings.push(format!("{error:#}"));
            }
            _ => {}
        }
    }

    let mut workspaces: Vec<WorkspaceItem> = report
        .workspaces
        .iter()
        .map(|ws| {
            let selector = ws.display_selector(&report.satellite_prefix);
            let group = match &ws.key {
                WorkspaceKey::Group(name) => Some(name.clone()),
                WorkspaceKey::Singleton(_) => None,
            };
            let views = ws
                .views
                .iter()
                .zip(&ws.view_stats)
                .map(|(view, stats)| WorkspaceViewItem {
                    id: view.fingerprint.id.to_string(),
                    name: view.fingerprint.name.clone(),
                    attached: stats.attached,
                    windows: stats.windows,
                    created: stats.created,
                    activity: stats.activity,
                    last_attached: stats.last_attached,
                })
                .collect();
            WorkspaceItem {
                selector,
                group,
                attached: ws.summary.attached,
                is_attached: ws.summary.attached > 0,
                windows: ws.summary.windows,
                created: ws.summary.created,
                activity: ws.summary.activity,
                last_attached: ws.summary.last_attached,
                views,
            }
        })
        .collect();
    // Most recently active workspaces first, breaking ties by selector name.
    workspaces.sort_by(|a, b| {
        b.activity
            .unwrap_or(i64::MIN)
            .cmp(&a.activity.unwrap_or(i64::MIN))
            .then_with(|| a.selector.cmp(&b.selector))
    });

    let bare_projects: BTreeSet<String> = report
        .candidates
        .iter()
        .filter_map(|candidate| match candidate {
            Candidate::Project {
                selector: ProjectSelector::Bare(name),
                ..
            } => Some(name.clone()),
            _ => None,
        })
        .collect();

    let mut projects: Vec<ProjectItem> = Vec::new();
    let mut seen_project_selectors = BTreeSet::new();
    for candidate in &report.candidates {
        let Candidate::Project { selector, project } = candidate else {
            continue;
        };
        let (raw, name, root_slot) = match selector {
            ProjectSelector::Bare(name) => (name.clone(), name.clone(), None),
            ProjectSelector::Qualified { slot, name } => {
                if bare_projects.contains(name) {
                    continue;
                }
                (selector.text(), name.clone(), Some(slot.0))
            }
        };
        if !seen_project_selectors.insert(raw.clone()) {
            continue;
        }
        projects.push(ProjectItem {
            selector: raw,
            name,
            root_slot,
            path: project.physical.display().to_string(),
        });
    }

    let window_listing = if args.focus_window == Some(false) {
        desktop::WindowListing {
            ok: true,
            backend: None,
            error: None,
            windows: Vec::new(),
        }
    } else {
        desktop::list_windows(args)
    };

    let payload = InventoryPayload {
        schema_version: 1,
        now,
        windows: window_listing.windows,
        workspaces,
        projects,
        health: InventoryHealth {
            windows: SourceStatus {
                ok: window_listing.ok,
                backend: window_listing.backend,
                error: window_listing.error,
            },
            sessions: SourceStatus {
                ok: session_error.is_none() && report.errors.is_empty(),
                backend: None,
                error: session_error,
            },
            projects: ProjectSourceStatus {
                ok: (saw_projects_source || project_errors.is_empty()) && report.errors.is_empty(),
                complete: report.roots_complete,
                error: (!project_errors.is_empty()).then(|| project_errors.join("; ")),
            },
            warnings,
        },
    };

    match format {
        Format::Json => {
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
        Format::Table => {
            print!("{}", format_workspace_table(&payload.workspaces, now));
        }
    }

    Ok(ExitCode::SUCCESS)
}

/// Relative-time bucketing matching `tmuxLsd`'s `_tmuxLsd_reltime`.
pub(crate) fn relative_time(then: Option<i64>, now: i64) -> String {
    let Some(then) = then else {
        return "-".into();
    };
    let delta = now.saturating_sub(then).max(0);
    if delta < 60 {
        "just now".into()
    } else if delta < 3600 {
        format!("{}m ago", delta / 60)
    } else if delta < 86400 {
        format!("{}h ago", delta / 3600)
    } else {
        format!("{}d ago", delta / 86400)
    }
}

/// Elapsed duration (`activity - created`) matching `tmuxLsd`'s `_tmuxLsd_duration`.
pub(crate) fn duration_span(created: Option<i64>, activity: Option<i64>) -> String {
    let (Some(created), Some(activity)) = (created, activity) else {
        return "-".into();
    };
    let delta = activity.saturating_sub(created).max(0);
    if delta < 60 {
        "<1m".into()
    } else if delta < 3600 {
        format!("{}m", delta / 60)
    } else if delta < 86400 {
        format!("{}h", delta / 3600)
    } else {
        format!("{}d", delta / 86400)
    }
}

fn format_workspace_table(workspaces: &[WorkspaceItem], now: i64) -> String {
    let mut rows: Vec<[String; 6]> = Vec::with_capacity(workspaces.len() + 1);
    rows.push([
        "name".into(),
        "wins".into(),
        "created_rel".into(),
        "activity_rel".into(),
        "duration".into(),
        "det".into(),
    ]);
    for ws in workspaces {
        rows.push([
            ws.selector.clone(),
            ws.windows.to_string(),
            relative_time(ws.created, now),
            relative_time(ws.activity, now),
            duration_span(ws.created, ws.activity),
            if ws.is_attached { String::new() } else { "^".into() },
        ]);
    }
    let mut widths = [0usize; 6];
    for row in &rows {
        for (i, cell) in row.iter().enumerate() {
            widths[i] = widths[i].max(cell.chars().count());
        }
    }
    let mut out = String::new();
    for row in &rows {
        for (i, cell) in row.iter().enumerate() {
            if i > 0 {
                out.push_str("  ");
            }
            if i + 1 == row.len() {
                out.push_str(cell);
            } else {
                out.push_str(&format!("{cell:<width$}", width = widths[i]));
            }
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_time_and_duration_match_tmuxlsd_buckets() {
        let now = 1_700_000_000;
        assert_eq!(relative_time(Some(now - 30), now), "just now");
        assert_eq!(relative_time(Some(now - 180), now), "3m ago");
        assert_eq!(relative_time(Some(now - 7200), now), "2h ago");
        assert_eq!(relative_time(Some(now - 172_800), now), "2d ago");
        assert_eq!(relative_time(None, now), "-");

        assert_eq!(duration_span(Some(100), Some(130)), "<1m");
        assert_eq!(duration_span(Some(100), Some(700)), "10m");
        assert_eq!(duration_span(Some(100), Some(7300)), "2h");
        assert_eq!(duration_span(Some(100), Some(200_000)), "2d");
        assert_eq!(duration_span(None, Some(200)), "-");
    }

    #[test]
    fn table_format_marks_detached_rows_with_caret() {
        let now = 1_700_000_000;
        let table = format_workspace_table(
            &[
                WorkspaceItem {
                    selector: "tta".into(),
                    group: Some("tta".into()),
                    attached: 1,
                    is_attached: true,
                    windows: 3,
                    created: Some(now - 7200),
                    activity: Some(now - 30),
                    last_attached: Some(now - 60),
                    views: vec![],
                },
                WorkspaceItem {
                    selector: "dl".into(),
                    group: None,
                    attached: 0,
                    is_attached: false,
                    windows: 2,
                    created: Some(now - 86400),
                    activity: Some(now - 3600),
                    last_attached: None,
                    views: vec![],
                },
            ],
            now,
        );
        let lines: Vec<&str> = table.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("name"));
        assert!(lines[1].contains("tta") && !lines[1].ends_with('^'));
        assert!(lines[2].contains("dl") && lines[2].ends_with('^'));
    }
}
