// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Port 53 for the leak zone, over UDP and TCP (RFC 7766 framing). Bounded: one reply per
//! packet, at most `TCP_CONNECTIONS` TCP clients, each idle for `TCP_IDLE` at most and
//! served `TCP_QUERIES` queries at most.

use super::LeakZone;
use super::wire::answer;
use std::net::SocketAddr;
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

/// Serves the zone until the process ends.
pub async fn serve(udp: UdpSocket, tcp: TcpListener, zone: Arc<LeakZone>) {
    tokio::join!(serve_udp(udp, zone.clone()), serve_tcp(tcp, zone));
}

async fn serve_udp(socket: UdpSocket, zone: Arc<LeakZone>) {
    let mut buf = vec![0u8; UDP_MAX];
    loop {
        let Ok((n, from)) = socket.recv_from(&mut buf).await else {
            continue;
        };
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
        if stream.read_exact(&mut packet).await.is_err() {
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
