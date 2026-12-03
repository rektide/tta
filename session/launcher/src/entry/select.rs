//! Guarded session selection. Small mechanics are reused, never the old resolver
//! or its scheduler. This candidate model is usable by the later read-only catalog.
use super::protocol::{EndpointKey, EntryError, ReadRequest, RequestId, SessionInventory};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ViewFingerprint {
    pub id: crate::SessionId,
    pub name: String,
    pub group: Option<String>,
}

impl From<&crate::Session> for ViewFingerprint {
    fn from(session: &crate::Session) -> Self {
        Self {
            id: session.id,
            name: session.name.clone(),
            group: session.group.clone(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorkspaceKey {
    Group(String),
    Singleton(crate::SessionId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MatchReason {
    Literal,
    Alias { name: String },
    Prefix { name: String },
    Substring { name: String },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ViewRef {
    pub endpoint: EndpointKey,
    pub observation: RequestId,
    pub fingerprint: ViewFingerprint,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceRef {
    pub endpoint: EndpointKey,
    pub observation: RequestId,
    pub key: WorkspaceKey,
    pub anchor: ViewFingerprint,
    pub matched_by: MatchReason,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceMatch {
    pub work: WorkspaceRef,
    pub view: ViewRef,
    pub request: ReadRequest,
}

pub(super) struct WorkspaceCatalog {
    pub request: ReadRequest,
    pub inventory: SessionInventory,
}

impl WorkspaceCatalog {
    /// Observed inventories tolerate sessions whose existing names are not
    /// tmux-safe (`.`, `:`, control characters): live servers can hold them,
    /// and tta targets existing sessions by canonical ID, never by name.
    /// Genuine corruption still refuses the inventory: empty names, duplicate
    /// IDs or literal names, and empty/unprintable actual groups.
    pub(super) fn from_read(request: ReadRequest, inventory: SessionInventory) -> Result<Self, EntryError> {
        let mut ids = std::collections::BTreeSet::new();
        let mut names = std::collections::BTreeSet::new();
        for session in inventory.sessions() {
            if session.name.is_empty() {
                return Err(EntryError::Inventory("empty session name".into()));
            }
            if !ids.insert(session.id) || !names.insert(&session.name) {
                return Err(EntryError::Inventory("duplicate session ID or literal name".into()));
            }
            if session.group.as_ref().is_some_and(|g| g.is_empty() || g.chars().any(char::is_control)) {
                return Err(EntryError::Inventory("empty or unprintable actual group".into()));
            }
        }
        Ok(Self { request, inventory })
    }
}

/// Resolve the best session match for one needle. `selector` is the reported
/// input spelling (an error text), which for path arguments is the full path
/// while the needle is its basename.
pub(super) fn resolve_session(
    catalog: &WorkspaceCatalog,
    needle: &str,
    selector: &str,
    prefix: &str,
) -> (Option<crate::matching::Rank>, Result<Option<WorkspaceMatch>, EntryError>) {
    use crate::matching::Rank;
    let selected = crate::workspace::select(catalog.inventory.sessions(), needle, prefix);
    let session = match selected {
        Ok(Some(session)) => session,
        Ok(None) => return (None, Ok(None)),
        Err(candidates) => {
            let (rank, _) = crate::workspace::matched_name(&candidates[0].name, needle, prefix).expect("ranked match");
            return (
                Some(rank),
                Err(EntryError::Ambiguous {
                    selector: selector.to_owned(),
                    candidates,
                }),
            );
        }
    };
    let (rank, name) = crate::workspace::matched_name(&session.name, needle, prefix).expect("ranked match");
    let matched_by = match rank {
        Rank::Exact if session.name == needle => MatchReason::Literal,
        Rank::Exact => MatchReason::Alias { name: name.into() },
        Rank::Prefix(_) => MatchReason::Prefix { name: name.into() },
        Rank::Substring(_) => MatchReason::Substring { name: name.into() },
    };
    let fingerprint = ViewFingerprint::from(&session);
    let endpoint = catalog.request.endpoint().clone();
    (
        Some(rank),
        Ok(Some(WorkspaceMatch {
            work: WorkspaceRef {
                endpoint: endpoint.clone(),
                observation: catalog.request.id,
                key: session.group.clone().map_or(WorkspaceKey::Singleton(session.id), WorkspaceKey::Group),
                anchor: fingerprint.clone(),
                matched_by,
            },
            view: ViewRef {
                endpoint,
                observation: catalog.request.id,
                fingerprint,
            },
            request: catalog.request.clone(),
        })),
    )
}
