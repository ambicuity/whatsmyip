// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Port 53 for the leak zone, over UDP and TCP (RFC 7766 framing). Bounded: one reply per
//! packet and at most `UDP_REPLIES_PER_SECOND` replies a second to one address (so spoofed
//! queries cannot aim a flood of replies at someone), at most `TCP_CONNECTIONS` TCP
//! clients, each idle for `TCP_IDLE` at most per read and served `TCP_QUERIES` queries.

use super::LeakZone;
use super::wire::answer;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::Semaphore;

pub const TCP_CONNECTIONS: usize = 64;
pub const TCP_IDLE: Duration = Duration::from_secs(5);
pub const TCP_QUERIES: usize = 8;
/// Largest UDP datagram read; bigger ones are cut and fail to parse.
const UDP_MAX: usize = 1500;
/// UDP replies one source address gets per second; more queries are dropped. A busy
/// public resolver spreads its queries over many addresses, so this never slows a run.
pub const UDP_REPLIES_PER_SECOND: u32 = 200;
/// Source addresses counted per second; past this the table starts over.
const SOURCES_TRACKED: usize = 65_536;
const WINDOW: Duration = Duration::from_secs(1);

/// Per-second reply count by source address (in memory, one second at most).
#[derive(Debug, Default)]
struct ReplyLimit {
    window: Option<Instant>,
    seen: HashMap<IpAddr, u32>,
}

impl ReplyLimit {
    fn allow(&mut self, ip: IpAddr, now: Instant) -> bool {
        let fresh = self
            .window
            .is_none_or(|w| now.saturating_duration_since(w) >= WINDOW);
        if fresh || self.seen.len() >= SOURCES_TRACKED {
            self.seen.clear();
            self.window = Some(now);
        }
        let n = self.seen.entry(ip).or_insert(0);
        *n = n.saturating_add(1);
        *n <= UDP_REPLIES_PER_SECOND
    }
}

/// Serves the zone until the process ends.
pub async fn serve(udp: UdpSocket, tcp: TcpListener, zone: Arc<LeakZone>) {
    tokio::join!(serve_udp(udp, zone.clone()), serve_tcp(tcp, zone));
}

async fn serve_udp(socket: UdpSocket, zone: Arc<LeakZone>) {
    let mut buf = vec![0u8; UDP_MAX];
    let mut limit = ReplyLimit::default();
    loop {
        let Ok((n, from)) = socket.recv_from(&mut buf).await else {
            continue;
        };
        if !limit.allow(from.ip(), Instant::now()) {
            continue;
        }
        let Some(packet) = buf.get(..n) else {
            continue;
        };
        if let Some(reply) = answer(packet, from.ip(), &zone, Instant::now()) {
            let _ = socket.send_to(&reply, from).await;
        }
    }
}

async fn serve_tcp(listener: TcpListener, zone: Arc<LeakZone>) {
    let slots = Arc::new(Semaphore::new(TCP_CONNECTIONS));
    loop {
        let Ok((stream, from)) = listener.accept().await else {
            continue;
        };
        // Over the limit: the connection is dropped at once.
        let Ok(slot) = slots.clone().try_acquire_owned() else {
            continue;
        };
        let zone = zone.clone();
        tokio::spawn(async move {
            let _slot = slot;
            let _ = tokio::time::timeout(TCP_IDLE * 2, tcp_client(stream, from, &zone)).await;
        });
    }
}

async fn tcp_client(mut stream: TcpStream, from: SocketAddr, zone: &LeakZone) {
    for _ in 0..TCP_QUERIES {
        let Ok(Ok(len)) = tokio::time::timeout(TCP_IDLE, stream.read_u16()).await else {
            return;
        };
        let mut packet = vec![0u8; usize::from(len)];
        let read = tokio::time::timeout(TCP_IDLE, stream.read_exact(&mut packet)).await;
        if !matches!(read, Ok(Ok(_))) {
            return;
        }
        let Some(reply) = answer(&packet, from.ip(), zone, Instant::now()) else {
            return;
        };
        let Ok(size) = u16::try_from(reply.len()) else {
            return;
        };
        if stream.write_all(&size.to_be_bytes()).await.is_err()
            || stream.write_all(&reply).await.is_err()
        {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    #[test]
    fn replies_per_source_are_capped_each_second() {
        let mut l = ReplyLimit::default();
        let now = Instant::now();
        let a: IpAddr = "192.0.2.1".parse().unwrap();
        let b: IpAddr = "192.0.2.2".parse().unwrap();
        for _ in 0..UDP_REPLIES_PER_SECOND {
            assert!(l.allow(a, now));
        }
        assert!(!l.allow(a, now), "a spoofed flood at one victim is cut off");
        assert!(l.allow(b, now), "other sources are not affected");
        assert!(
            l.allow(a, now + Duration::from_millis(1001)),
            "next second resets"
        );
    }

    #[test]
    fn the_source_table_stays_bounded() {
        let mut l = ReplyLimit::default();
        let now = Instant::now();
        for i in 0..(SOURCES_TRACKED as u32 + 10) {
            l.allow(IpAddr::from(i.to_be_bytes()), now);
        }
        assert!(l.seen.len() <= SOURCES_TRACKED);
    }
}
