// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraceError {
    /// The `mtr` binary is missing.
    Unavailable,
    /// `mtr` failed (no permission for raw sockets, bad exit) or its output was unusable.
    Failed,
}

pub trait Tracer: Send + Sync {
    /// `mtr --raw` output for `cycles` rounds of probes to `ip`.
    fn trace<'a>(&'a self, ip: IpAddr, cycles: u16) -> BoxFut<'a, Result<String, TraceError>>;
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
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => TraceError::Unavailable,
                _ => TraceError::Failed,
            })?;
        let mut out = String::new();
        if let Some(stdout) = child.stdout.take() {
            stdout
                .take(MAX_OUTPUT)
                .read_to_string(&mut out)
                .await
                .map_err(|_| TraceError::Failed)?;
        }
        let status = child.wait().await.map_err(|_| TraceError::Failed)?;
        if status.success() {
            Ok(out)
        } else {
            Err(TraceError::Failed)
        }
    }
}

impl Tracer for MtrCommand {
    fn trace<'a>(&'a self, ip: IpAddr, cycles: u16) -> BoxFut<'a, Result<String, TraceError>> {
        Box::pin(self.run(ip, cycles))
    }
}
