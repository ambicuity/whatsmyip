// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Runs `mtr` with a fixed argument list. The target is always an IP the API resolved and
//! checked itself; nothing a visitor typed reaches the command line.

use crate::dns::BoxFut;
use std::net::IpAddr;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

/// Most traces at once, server-wide (ARCHITECTURE.md).
pub const MTR_SLOTS: usize = 2;
/// Longest a trace may run before it is killed.
pub const MTR_TIMEOUT: Duration = Duration::from_secs(60);
/// Most output read from `mtr`; a real trace is a few KiB.
const MAX_OUTPUT: u64 = 1024 * 1024;
/// Most of `mtr`'s stderr kept for the operator's log.
const MAX_STDERR: u64 = 4 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TraceError {
    /// The `mtr` binary is missing.
    Unavailable,
    /// `mtr` failed (no permission for raw sockets, bad exit) or its output was unusable.
    /// The reason is for the server log, never for the visitor.
    Failed(String),
}

pub trait Tracer: Send + Sync {
    /// `mtr --raw` output for `cycles` rounds of probes to `ip`.
    fn trace<'a>(&'a self, ip: IpAddr, cycles: u16) -> BoxFut<'a, Result<String, TraceError>>;
}

/// Visitors (IPv6 by /64) with a trace running: one each, so nobody holds both slots.
#[derive(Default)]
pub struct Visitors(std::sync::Mutex<std::collections::HashSet<IpAddr>>);

/// A visitor's running trace; dropping it (finish, error, timeout, disconnect) frees it.
pub struct VisitorTrace {
    set: std::sync::Arc<Visitors>,
    key: IpAddr,
}

impl Visitors {
    /// Claims `key` for one trace; `None` when that visitor already has one running.
    pub fn claim(self: &std::sync::Arc<Self>, key: IpAddr) -> Option<VisitorTrace> {
        let mut set = self.0.lock().ok()?;
        set.insert(key).then(|| VisitorTrace {
            set: self.clone(),
            key,
        })
    }
}

impl Drop for VisitorTrace {
    fn drop(&mut self) {
        if let Ok(mut set) = self.set.0.lock() {
            set.remove(&self.key);
        }
    }
}

/// Used when no tracer is configured: every trace fails as unavailable.
pub struct NoTracer;

impl Tracer for NoTracer {
    fn trace<'a>(&'a self, _: IpAddr, _: u16) -> BoxFut<'a, Result<String, TraceError>> {
        Box::pin(async { Err(TraceError::Unavailable) })
    }
}

/// The real `mtr`. The child is killed when the future is dropped (timeout or disconnect).
pub struct MtrCommand {
    bin: PathBuf,
}

impl MtrCommand {
    pub fn new(bin: impl Into<PathBuf>) -> Self {
        Self { bin: bin.into() }
    }

    fn args(ip: IpAddr, cycles: u16) -> [String; 8] {
        [
            "--raw".into(),
            "--report-cycles".into(),
            cycles.to_string(),
            "--interval".into(),
            "1".into(),
            "--max-ttl".into(),
            "30".into(),
            ip.to_string(),
        ]
    }

    async fn run(&self, ip: IpAddr, cycles: u16) -> Result<String, TraceError> {
        let mut child = Command::new(&self.bin)
            .args(Self::args(ip, cycles))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => TraceError::Unavailable,
                _ => TraceError::Failed(format!("cannot start mtr: {e}")),
            })?;
        let (out, err) = tokio::join!(
            read_capped(child.stdout.take(), MAX_OUTPUT),
            read_capped(child.stderr.take(), MAX_STDERR)
        );
        let out = out.map_err(|e| TraceError::Failed(format!("reading mtr output: {e}")))?;
        if out.len() as u64 > MAX_OUTPUT {
            let _ = child.start_kill();
            return Err(TraceError::Failed("mtr output passed 1 MiB".into()));
        }
        let status = child
            .wait()
            .await
            .map_err(|e| TraceError::Failed(format!("waiting for mtr: {e}")))?;
        if status.success() {
            return Ok(out);
        }
        let why = err.unwrap_or_default();
        let first = why.lines().next().unwrap_or("no message").trim();
        Err(TraceError::Failed(format!("mtr {status}: {first}")))
    }
}

/// Reads up to `cap` + 1 bytes of a child's pipe as text (one byte over says the cap was
/// passed). Bytes that are not UTF-8, e.g. a Latin-1 reverse-DNS name, become U+FFFD.
async fn read_capped(
    pipe: Option<impl tokio::io::AsyncRead + Unpin>,
    cap: u64,
) -> std::io::Result<String> {
    let mut bytes = Vec::new();
    if let Some(pipe) = pipe {
        pipe.take(cap + 1).read_to_end(&mut bytes).await?;
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

impl Tracer for MtrCommand {
    fn trace<'a>(&'a self, ip: IpAddr, cycles: u16) -> BoxFut<'a, Result<String, TraceError>> {
        Box::pin(self.run(ip, cycles))
    }
}
