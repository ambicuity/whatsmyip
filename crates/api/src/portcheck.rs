// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-10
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
    /// No answer in time, or unreachable.
    Filtered,
}

impl PortOutcome {
    pub fn word(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
            Self::Filtered => "filtered",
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
        Box::pin(async move {
            match tokio::time::timeout(wait, tokio::net::TcpStream::connect(addr)).await {
                Ok(Ok(_stream)) => PortOutcome::Open,
                Ok(Err(e)) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
                    PortOutcome::Closed
                }
                Ok(Err(_)) | Err(_) => PortOutcome::Filtered,
            }
        })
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
    async fn no_answer_in_time_is_filtered() {
        // TEST-NET-1 is not routed: either unreachable at once or silent until the wait ends.
        let addr: SocketAddr = "192.0.2.1:81".parse().unwrap();
        let start = std::time::Instant::now();
        let got = TcpConnector.connect(addr, Duration::from_millis(300)).await;
        assert_eq!(got, PortOutcome::Filtered);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn outcomes_have_the_api_words() {
        let words = [
            PortOutcome::Open,
            PortOutcome::Closed,
            PortOutcome::Filtered,
        ]
        .map(PortOutcome::word);
        assert_eq!(words, ["open", "closed", "filtered"]);
    }
}
