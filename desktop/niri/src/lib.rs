//! Niri's typed IPC protocol over a bounded local socket exchange.
#![forbid(unsafe_code)]

use niri_ipc::{Action, Reply, Request, Response};
use std::{
    env, io,
    path::{Path, PathBuf},
};
use tokio::runtime::Runtime;
use tta_window::{Window, WindowBackend};

pub use niri_ipc::socket::SOCKET_PATH_ENV;

pub struct Niri {
    socket: PathBuf,
    runtime: Runtime,
}

impl Niri {
    pub fn from_env() -> Result<Self, Error> {
        let socket = env::var_os(SOCKET_PATH_ENV).filter(|value| !value.is_empty()).ok_or(Error::MissingSocket)?;
        Self::new(socket)
    }

    /// Store the endpoint without connecting. Like the trait methods, this is
    /// for synchronous use outside an existing async runtime.
    pub fn new(socket: impl Into<PathBuf>) -> Result<Self, Error> {
        Ok(Self {
            socket: socket.into(),
            runtime: tta_window_ipc::runtime()?,
        })
    }

    pub fn socket_path(&self) -> &Path {
        &self.socket
    }

    fn request(&self, request: Request) -> Result<Response, Error> {
        let mut bytes = serde_json::to_vec(&request)?;
        bytes.push(b'\n');
        let reply = tta_window_ipc::exchange(&self.runtime, &self.socket, &bytes)?;
        serde_json::from_slice::<Reply>(&reply)?.map_err(Error::Rejected)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("NIRI_SOCKET is not set")]
    MissingSocket,
    #[error("Niri IPC: {0}")]
    Io(#[from] io::Error),
    #[error("Niri IPC JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Niri rejected the request: {0}")]
    Rejected(String),
    #[error("unexpected Niri response (expected {0})")]
    Unexpected(&'static str),
}

impl WindowBackend for Niri {
    type Handle = u64;
    type Error = Error;

    fn windows(&mut self) -> Result<Vec<Window<u64>>, Error> {
        let Response::Windows(windows) = self.request(Request::Windows)? else {
            return Err(Error::Unexpected("Windows"));
        };
        Ok(windows
            .into_iter()
            .map(|window| Window {
                handle: window.id,
                title: window.title.unwrap_or_default(),
                app_id: window.app_id.unwrap_or_default(),
                active: window.is_focused,
            })
            .collect())
    }

    fn activate(&mut self, id: &u64) -> Result<(), Error> {
        match self.request(Request::Action(Action::FocusWindow { id: *id }))? {
            Response::Handled => Ok(()),
            _ => Err(Error::Unexpected("Handled")),
        }
    }
}
