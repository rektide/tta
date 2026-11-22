//! One bounded line exchange. Compositor-specific encoding and reply validation
//! belong to the adapters. This transport never reconnects or resends.
#![forbid(unsafe_code)]

use std::{io, path::Path, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::UnixStream,
    runtime::{Builder, Runtime},
    time::timeout,
};

pub const DEADLINE: Duration = Duration::from_millis(750);
pub const FRAME_LIMIT: usize = 1024 * 1024;

pub fn runtime() -> io::Result<Runtime> {
    Builder::new_current_thread().enable_io().enable_time().build()
}

/// Sends one already framed request; returns the reply without its final LF.
/// Use this from a synchronous caller outside an async runtime.
pub fn exchange(runtime: &Runtime, socket: &Path, request: &[u8]) -> io::Result<Vec<u8>> {
    runtime.block_on(async {
        timeout(DEADLINE, async {
            let mut stream = UnixStream::connect(socket).await?;
            stream.write_all(request).await?;
            let mut reply = Vec::new();
            BufReader::new(stream.take((FRAME_LIMIT + 1) as u64)).read_until(b'\n', &mut reply).await?;
            if reply.pop() != Some(b'\n') {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "incomplete or oversized IPC reply"));
            }
            Ok(reply)
        })
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "IPC deadline elapsed"))?
    })
}
