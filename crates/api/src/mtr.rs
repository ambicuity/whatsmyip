// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-10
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
/// Most of `mtr`'s stderr read, to tell a permission problem from other failures.
const MAX_STDERR: u64 = 4 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TraceError {
    /// The `mtr` binary is missing.
    Unavailable,
    /// `mtr` failed (no permission for raw sockets, bad exit) or its output was unusable.
    /// For the server log only, never for the visitor.
    Failed(Failure),
}

/// Why a trace failed, as a fixed category. `mtr`'s own messages can name the target or
/// a reverse-DNS name, and a visitor may trace their own address, so no text from them
/// is kept: only the exit code and one of the constant reasons below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// `mtr` exited unsuccessfully; `code` is `None` when a signal ended it.
    Exit {
        code: Option<i32>,
        reason: &'static str,
    },
    /// The output passed [`MAX_OUTPUT`].
    TooMuchOutput,
    /// Starting, reading from or waiting for `mtr` failed.
    Io {
        step: &'static str,
        kind: std::io::ErrorKind,
    },
}

impl Failure {
    /// An exit with `stderr` reduced to a constant reason.
    pub fn exit(code: Option<i32>, stderr: &str) -> Failure {
        let denied = ["Operation not permitted", "Permission denied", "raw socket"]
            .iter()
            .any(|m| stderr.contains(m));
        let reason = if denied {
            "no permission to open raw sockets"
        } else {
            "mtr reported an error"
        };
        Failure::Exit { code, reason }
    }

    /// The one line written to the server log.
    pub fn log_line(&self) -> String {
        match self {
            Failure::Exit {
                code: Some(c),
                reason,
            } => format!("mtr: exit status {c}: {reason}"),
            Failure::Exit { code: None, reason } => format!("mtr: ended by a signal: {reason}"),
            Failure::TooMuchOutput => "mtr: output passed 1 MiB".into(),
            Failure::Io { step, kind } => format!("mtr: {step}: {kind:?}"),
        }
    }
}

fn io_failure(step: &'static str) -> impl Fn(std::io::Error) -> TraceError {
    move |e| {
        TraceError::Failed(Failure::Io {
            step,
            kind: e.kind(),
        })
    }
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
        // Only PATH (to find `mtr`): the child never sees ORIGIN_SECRET or other settings.
        let mut cmd = Command::new(&self.bin);
        cmd.env_clear();
        if let Some(path) = std::env::var_os("PATH") {
            cmd.env("PATH", path);
        }
        let mut child = cmd
            .args(Self::args(ip, cycles))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => TraceError::Unavailable,
                _ => io_failure("cannot start mtr")(e),
            })?;
        let (out, err) = tokio::join!(
            read_capped(child.stdout.take(), MAX_OUTPUT),
            read_capped(child.stderr.take(), MAX_STDERR)
        );
        let out = out.map_err(io_failure("reading the output"))?;
        if out.len() as u64 > MAX_OUTPUT {
            let _ = child.start_kill();
            return Err(TraceError::Failed(Failure::TooMuchOutput));
        }
        let status = child.wait().await.map_err(io_failure("waiting for mtr"))?;
        if status.success() {
            return Ok(out);
        }
        let stderr = err.unwrap_or_default();
        Err(TraceError::Failed(Failure::exit(status.code(), &stderr)))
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
