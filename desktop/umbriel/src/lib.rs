//! Native local Umbriel IPC, using `umbriel-rs` for endpoint discovery,
//! one-shot inventory, and the action codec.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};
use tokio::runtime::Runtime;
use tta_window::{Window, WindowBackend};
use tta_window_ipc::{DEADLINE, FRAME_LIMIT};
use umbriel_client::{Discovery, Endpoint, Options, endpoint::MissingConfiguration};
use umbriel_protocol::{
    codec,
    envelope::Message,
    request::{Query, Request},
};

pub struct Umbriel {
    endpoint: Endpoint,
    runtime: Runtime,
}

impl Umbriel {
    pub fn from_env() -> Result<Self, Error> {
        Self::at(Discovery::from_env().resolve()?)
    }

    /// Store the endpoint without connecting. Like the trait methods, this is
    /// for synchronous use outside an existing async runtime.
    pub fn new(socket: impl Into<PathBuf>) -> Result<Self, Error> {
        Self::at(Endpoint::new(socket))
    }

    fn at(endpoint: Endpoint) -> Result<Self, Error> {
        Ok(Self {
            endpoint,
            runtime: tta_window_ipc::runtime()?,
        })
    }

    pub fn socket_path(&self) -> &Path {
        self.endpoint.path()
    }
}

#[derive(Debug)]
pub struct WindowId(String);

impl WindowId {
    pub fn new(id: String) -> Result<Self, Error> {
        if id.is_empty() || id.contains('\0') {
            return Err(Error::InvalidId);
        }
        Ok(Self(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

// Projection of the stock `windows` response. `focused` is not `active`:
// an inactive workspace can remember a locally focused window.
#[derive(Deserialize)]
struct Record {
    id: String,
    title: String,
    app_id: String,
    active: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    MissingSocket(#[from] MissingConfiguration),
    #[error("Umbriel IPC: {0}")]
    Io(#[from] io::Error),
    #[error("Umbriel inventory: {0}")]
    Inventory(#[from] umbriel_client::Error),
    #[error("invalid Umbriel window ID")]
    InvalidId,
    #[error("cannot encode Umbriel window-focus: {0}")]
    Encode(#[from] codec::EncodeError),
    #[error("unexpected Umbriel window-focus reply (expected a null acknowledgment): {0}")]
    Ack(String),
    #[error("Umbriel rejected window-focus: {0}")]
    Rejected(String),
}

impl WindowBackend for Umbriel {
    type Handle = WindowId;
    type Error = Error;

    fn windows(&mut self) -> Result<Vec<Window<WindowId>>, Error> {
        let options = Options {
            connect_timeout: DEADLINE,
            request_timeout: DEADLINE,
            frame_limit: FRAME_LIMIT,
        };
        let rows: Vec<Record> = self.runtime.block_on(self.endpoint.query(Request::Query(Query::Windows), &options))?;
        rows.into_iter()
            .map(|row| {
                Ok(Window {
                    handle: WindowId::new(row.id)?,
                    title: row.title,
                    app_id: row.app_id,
                    active: row.active,
                })
            })
            .collect()
    }

    fn activate(&mut self, id: &WindowId) -> Result<(), Error> {
        // The sibling client's typed action request currently covers sizing,
        // not focus. Use its codec with the stock structured action instead of
        // the old text `msg` protocol. Do not retry in either format.
        #[derive(Serialize)]
        struct Focus<'a> {
            cmd: &'static str,
            action: &'static str,
            window: &'a str,
        }
        let mut request = Vec::new();
        codec::encode(
            &Focus {
                cmd: "action",
                action: "window-focus",
                window: id.as_str(),
            },
            &mut request,
        )?;
        let reply = tta_window_ipc::exchange(&self.runtime, self.socket_path(), &request)?;
        match Message::decode(&reply) {
            Ok(Message::Ok(payload)) if payload.as_raw_str() == "null" => Ok(()),
            Ok(Message::Err(error)) => Err(Error::Rejected(error.into_owned())),
            Ok(_) => Err(Error::Ack("unexpected envelope or payload".into())),
            Err(error) => Err(Error::Ack(error.to_string())),
        }
    }
}
