// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Port Check: one TCP connect per port from the server, all at once, each bounded. The only
//! address ever given to a [`Connector`] is the visitor's own (see `routes/port.rs`); nothing
//! is sent on a connection that opens, and it is closed at once.

use crate::dns::BoxFut;
use shared::api::PortState;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

/// Longest wait for one port (spec D4).
pub const PORT_WAIT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortOutcome {
    /// The connection was made.
    Open,
    /// The address refused it.
    Closed,
    /// No answer in time, or the host was unreachable.
    Filtered,
    /// The connect failed on our side (no route out, too many open files, ...): this says
    /// nothing about the visitor's port.
    Unknown,
}

impl PortOutcome {
    pub fn word(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
            Self::Filtered => "filtered",
            Self::Unknown => "unknown",
        }
    }
}

pub trait Connector: Send + Sync {
    /// One TCP connect to `addr`, given up after `wait`.
    fn connect<'a>(&'a self, addr: SocketAddr, wait: Duration) -> BoxFut<'a, PortOutcome>;
}

/// For tests only; the server always uses [`TcpConnector`]. Connects nowhere.
pub struct NoConnector;

impl Connector for NoConnector {
    fn connect<'a>(&'a self, _: SocketAddr, _: Duration) -> BoxFut<'a, PortOutcome> {
        Box::pin(async { PortOutcome::Filtered })
    }
}

pub struct TcpConnector;

impl Connector for TcpConnector {
    fn connect<'a>(&'a self, addr: SocketAddr, wait: Duration) -> BoxFut<'a, PortOutcome> {
        // The stream is dropped at once: nothing is sent on a connection that opens.
        Box::pin(bounded(
            async move { tokio::net::TcpStream::connect(addr).await.map(drop) },
            wait,
        ))
    }
}

/// Runs one connect attempt for at most `wait`.
async fn bounded<F>(attempt: F, wait: Duration) -> PortOutcome
where
    F: std::future::Future<Output = std::io::Result<()>>,
{
    outcome(tokio::time::timeout(wait, attempt).await.ok())
}

/// What a connect attempt says about the port. `None`: the wait ran out.
fn outcome(got: Option<std::io::Result<()>>) -> PortOutcome {
    use std::io::ErrorKind;
    match got {
        None => PortOutcome::Filtered,
        Some(Ok(())) => PortOutcome::Open,
        Some(Err(e)) => match e.kind() {
            ErrorKind::ConnectionRefused => PortOutcome::Closed,
            ErrorKind::HostUnreachable | ErrorKind::TimedOut => PortOutcome::Filtered,
            _ => PortOutcome::Unknown,
        },
    }
}

/// Every port of `ip` at once; the states come back in the order of `ports`.
pub async fn check(
    conn: Arc<dyn Connector>,
    ip: IpAddr,
    ports: &[u16],
    wait: Duration,
) -> Vec<PortState> {
    let mut set = tokio::task::JoinSet::new();
    for (i, port) in ports.iter().copied().enumerate() {
        let conn = conn.clone();
        set.spawn(async move {
            let outcome = conn.connect(SocketAddr::new(ip, port), wait).await;
            (i, port, outcome)
        });
    }
    let mut done: Vec<(usize, u16, PortOutcome)> = set.join_all().await;
    done.sort_by_key(|(i, _, _)| *i);
    done.into_iter()
        .map(|(_, port, outcome)| PortState {
            port,
            state: outcome.word().into(),
            service: shared::ports::service(port).map(str::to_string),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn a_listening_port_is_open_and_a_refused_one_closed() {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let open = l.local_addr().unwrap();
        let wait = Duration::from_secs(2);
        assert_eq!(TcpConnector.connect(open, wait).await, PortOutcome::Open);
        drop(l);
        assert_eq!(TcpConnector.connect(open, wait).await, PortOutcome::Closed);
    }

    #[tokio::test]
    async fn an_unrouted_address_is_filtered_or_unknown_never_open_or_closed() {
        // TEST-NET-1: depending on the machine, silent until the wait ends (filtered),
        // host unreachable (filtered) or no route from here (unknown).
        let addr: SocketAddr = "192.0.2.1:81".parse().unwrap();
        let start = std::time::Instant::now();
        let got = TcpConnector.connect(addr, Duration::from_millis(300)).await;
        assert!(
            matches!(got, PortOutcome::Filtered | PortOutcome::Unknown),
            "{got:?}"
        );
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn only_a_timeout_or_an_unreachable_host_is_filtered() {
        use std::io::{Error, ErrorKind};
        assert_eq!(outcome(None), PortOutcome::Filtered, "the wait ran out");
        assert_eq!(outcome(Some(Ok(()))), PortOutcome::Open);
        let err = |k: ErrorKind| outcome(Some(Err(Error::from(k))));
        assert_eq!(err(ErrorKind::ConnectionRefused), PortOutcome::Closed);
        assert_eq!(err(ErrorKind::HostUnreachable), PortOutcome::Filtered);
        assert_eq!(err(ErrorKind::TimedOut), PortOutcome::Filtered);
        for ours in [
            ErrorKind::NetworkUnreachable,
            ErrorKind::OutOfMemory,
            ErrorKind::AddrNotAvailable,
            ErrorKind::PermissionDenied,
            ErrorKind::Other,
        ] {
            assert_eq!(err(ours), PortOutcome::Unknown, "{ours:?}");
        }
        // Too many open files (EMFILE) comes as a raw OS error.
        let emfile = Error::from_raw_os_error(24);
        assert_eq!(outcome(Some(Err(emfile))), PortOutcome::Unknown);
    }

    #[tokio::test]
    async fn a_connect_that_never_finishes_is_filtered_after_the_wait() {
        let start = std::time::Instant::now();
        let got = bounded(std::future::pending(), Duration::from_millis(200)).await;
        assert_eq!(got, PortOutcome::Filtered);
        assert!(start.elapsed() >= Duration::from_millis(200));
    }

    #[test]
    fn outcomes_have_the_api_words() {
        let words = [
            PortOutcome::Open,
            PortOutcome::Closed,
            PortOutcome::Filtered,
            PortOutcome::Unknown,
        ]
        .map(PortOutcome::word);
        assert_eq!(words, ["open", "closed", "filtered", "unknown"]);
    }
}
