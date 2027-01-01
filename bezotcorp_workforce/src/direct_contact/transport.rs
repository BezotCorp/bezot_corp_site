use std::{
    io::{self, Read, Write},
    net::Shutdown,
    os::unix::{
        fs::{FileTypeExt, MetadataExt},
        net::UnixStream,
    },
    path::Path,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::direct_contact::{request::Request, socket_guard::SocketGuard, storage::Storage};

const MAXIMUM_FRAME_BYTES: usize = 128 * 1024;
const TIMEOUT: Duration = Duration::from_secs(5);

/// A bounded local request/response transport. Each connection carries one
/// authenticated request; no credentials or message bodies are logged.
pub(crate) struct Transport;

impl Transport {
    pub(crate) fn serve(
        path: &Path,
        mut execute: impl FnMut(Request) -> io::Result<Value>,
    ) -> io::Result<()> {
        let (listener, _socket) = SocketGuard::bind(path)?;

        for incoming in listener.incoming() {
            let mut stream = match incoming {
                Ok(stream) => stream,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
            let response = match Self::receive(&mut stream)
                .and_then(|bytes| {
                    serde_json::from_slice::<Request>(&bytes)
                        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Invalid request"))
                })
                .and_then(&mut execute)
            {
                Ok(result) => json!({ "success": true, "result": result }),
                Err(error) => {
                    let code = match error.kind() {
                        io::ErrorKind::PermissionDenied => "not_authorized",
                        io::ErrorKind::InvalidInput | io::ErrorKind::InvalidData => {
                            "invalid_request"
                        }
                        _ => "request_unavailable",
                    };
                    json!({ "success": false, "error": code })
                }
            };
            match serde_json::to_vec(&response) {
                Ok(bytes) if bytes.len() <= MAXIMUM_FRAME_BYTES => {
                    let _ = Self::send(&mut stream, &bytes);
                }
                _ => {
                    let _ = Self::send(
                        &mut stream,
                        br#"{"success":false,"error":"request_unavailable"}"#,
                    );
                }
            }
        }
        Ok(())
    }

    /// A client receives its credential and operation from stdin, never
    /// command-line arguments. Half-close signals the end of one frame.
    pub(crate) fn request(path: &Path, owner: u32) -> io::Result<()> {
        Self::require_socket(path, owner)?;

        let mut request = Vec::new();
        io::stdin()
            .lock()
            .take((MAXIMUM_FRAME_BYTES + 1) as u64)
            .read_to_end(&mut request)?;
        if request.is_empty() || request.len() > MAXIMUM_FRAME_BYTES {
            return Err(io::Error::other("Invalid direct contact request size"));
        }

        let mut stream = UnixStream::connect(path)?;
        Self::send(&mut stream, &request)?;
        stream.shutdown(Shutdown::Write)?;
        let response = Self::receive(&mut stream)?;
        let result: Value = serde_json::from_slice(&response).map_err(io::Error::other)?;
        io::stdout().lock().write_all(&response)?;
        io::stdout().lock().write_all(b"\n")?;
        if result["success"] != true {
            return Err(io::Error::other("Direct contact request unsuccessful"));
        }
        Ok(())
    }

    pub(crate) fn require_socket(path: &Path, owner: u32) -> io::Result<()> {
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("Missing socket directory"))?;
        Storage::require_directory(parent, owner)?;
        let metadata = path.symlink_metadata()?;
        if parent.symlink_metadata()?.uid() != owner
            || metadata.uid() != owner
            || !metadata.file_type().is_socket()
            || metadata.mode() & 0o007 != 0
        {
            return Err(io::Error::other("Untrusted direct contact socket"));
        }
        Ok(())
    }

    pub(crate) fn exchange(path: &Path, owner: u32, request: &[u8]) -> io::Result<Value> {
        Self::require_socket(path, owner)?;
        let mut stream = UnixStream::connect(path)?;
        Self::send(&mut stream, request)?;
        stream.shutdown(Shutdown::Write)?;
        let response = Self::receive(&mut stream)?;
        serde_json::from_slice(&response).map_err(io::Error::other)
    }

    fn receive(stream: &mut UnixStream) -> io::Result<Vec<u8>> {
        let deadline = Instant::now() + TIMEOUT;
        let mut bytes = Vec::new();
        let mut buffer = [0; 4096];
        loop {
            stream.set_read_timeout(Some(Self::remaining(deadline)?))?;
            let count = stream.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            if bytes.len() + count > MAXIMUM_FRAME_BYTES {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Direct contact frame too large",
                ));
            }
            bytes.extend_from_slice(&buffer[..count]);
        }
        Ok(bytes)
    }

    fn send(stream: &mut UnixStream, bytes: &[u8]) -> io::Result<()> {
        if bytes.len() > MAXIMUM_FRAME_BYTES {
            return Err(io::Error::other("Direct contact frame too large"));
        }
        let deadline = Instant::now() + TIMEOUT;
        let mut sent = 0;
        while sent < bytes.len() {
            stream.set_write_timeout(Some(Self::remaining(deadline)?))?;
            let count = stream.write(&bytes[sent..])?;
            if count == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "Direct contact connection closed",
                ));
            }
            sent += count;
        }
        Ok(())
    }

    fn remaining(deadline: Instant) -> io::Result<Duration> {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Direct contact transport timed out",
            ));
        }
        Ok(remaining)
    }
}
