// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Whether a validating resolver vouches for a name: one UDP query with the AD bit set
//! (RFC 6840 §5.7), read back from the reply. Cloudflare, Google and Quad9 validate, so
//! `AD = 1` means the answer was DNSSEC-validated and `AD = 0` means it was not signed.

use crate::dns::{BoxFut, Resolver};
use hickory_resolver::proto::op::{Message, MessageType, OpCode, Query, ResponseCode};
use hickory_resolver::proto::rr::{Name, RecordType};
use std::hash::{BuildHasher, Hasher};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::UdpSocket;

/// How long to wait for the reply.
const WAIT: Duration = Duration::from_secs(3);
/// Largest reply read (EDNS is not used, so replies stay within 512 bytes; this has room).
const MAX_REPLY: usize = 4096;

pub trait Dnssec: Send + Sync {
    /// `Some(true)` validated, `Some(false)` not signed, `None` unknown (no reply, SERVFAIL).
    fn signed<'a>(&'a self, name: &'a str, via: Resolver) -> BoxFut<'a, Option<bool>>;
}

/// Used when no network is configured: the status is unknown.
pub struct NoDnssec;

impl Dnssec for NoDnssec {
    fn signed<'a>(&'a self, _: &'a str, _: Resolver) -> BoxFut<'a, Option<bool>> {
        Box::pin(async { None })
    }
}

/// The real check: an `A` query with RD and AD set, sent to the resolver over UDP.
pub struct AdQuery;

impl Dnssec for AdQuery {
    fn signed<'a>(&'a self, name: &'a str, via: Resolver) -> BoxFut<'a, Option<bool>> {
        Box::pin(async move {
            let server = SocketAddr::from((via.ip(), 53));
            tokio::time::timeout(WAIT, ask(name, server))
                .await
                .ok()
                .flatten()
        })
    }
}

/// A query ID from the standard library's randomly seeded hasher (no extra crate).
fn random_id() -> u16 {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(0);
    (h.finish() & 0xffff) as u16
}

async fn ask(name: &str, server: SocketAddr) -> Option<bool> {
    let id = random_id();
    let bytes = query_bytes(name, id)?;
    let socket = UdpSocket::bind(("0.0.0.0", 0)).await.ok()?;
    socket.connect(server).await.ok()?;
    socket.send(&bytes).await.ok()?;
    let mut buf = vec![0u8; MAX_REPLY];
    loop {
        let n = socket.recv(&mut buf).await.ok()?;
        if let Some(answer) = read_ad(&buf[..n], id) {
            return answer;
        }
    }
}

/// The query: `name A`, recursion desired, authentic data requested.
pub fn query_bytes(name: &str, id: u16) -> Option<Vec<u8>> {
    let name = Name::from_ascii(format!("{name}.")).ok()?;
    let mut msg = Message::new(id, MessageType::Query, OpCode::Query);
    msg.metadata.recursion_desired = true;
    msg.metadata.authentic_data = true;
    msg.add_query(Query::query(name, RecordType::A));
    msg.to_vec().ok()
}

/// `None` when `bytes` is not the reply to `id` (keep waiting); `Some(None)` when it is but
/// says nothing (SERVFAIL, refused); `Some(Some(ad))` otherwise.
pub fn read_ad(bytes: &[u8], id: u16) -> Option<Option<bool>> {
    let msg = Message::from_vec(bytes).ok()?;
    let m = &msg.metadata;
    if m.id != id || m.message_type != MessageType::Response {
        return None;
    }
    Some(match m.response_code {
        ResponseCode::NoError | ResponseCode::NXDomain => Some(m.authentic_data),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ad_query_encodes_rd_and_ad_bits() {
        let bytes = query_bytes("example.com", 0x1234).unwrap();
        let msg = Message::from_vec(&bytes).unwrap();
        assert_eq!(msg.metadata.id, 0x1234);
        assert!(msg.metadata.recursion_desired && msg.metadata.authentic_data);
        assert_eq!(msg.queries[0].query_type(), RecordType::A);
        assert_eq!(msg.queries[0].name().to_ascii(), "example.com.");
    }

    fn reply(id: u16, ad: bool, rcode: ResponseCode) -> Vec<u8> {
        let mut msg = Message::new(id, MessageType::Response, OpCode::Query);
        msg.metadata.authentic_data = ad;
        msg.metadata.response_code = rcode;
        msg.to_vec().unwrap()
    }

    #[test]
    fn ad_flag_read_from_reply() {
        assert_eq!(
            read_ad(&reply(7, true, ResponseCode::NoError), 7),
            Some(Some(true))
        );
        assert_eq!(
            read_ad(&reply(7, false, ResponseCode::NoError), 7),
            Some(Some(false))
        );
        assert_eq!(
            read_ad(&reply(7, true, ResponseCode::ServFail), 7),
            Some(None)
        );
        assert_eq!(
            read_ad(&reply(8, true, ResponseCode::NoError), 7),
            None,
            "other id"
        );
        assert_eq!(read_ad(b"junk", 7), None);
    }

    #[test]
    fn names_that_do_not_parse_send_nothing() {
        assert!(query_bytes(&"a".repeat(300), 1).is_none());
    }

    /// Real network: `cargo test -p api dnssec -- --ignored`.
    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn real_signed_and_unsigned_names() {
        assert_eq!(
            AdQuery.signed("cloudflare.com", Resolver::Cloudflare).await,
            Some(true)
        );
        assert_eq!(
            AdQuery.signed("example.org", Resolver::Google).await,
            Some(true)
        );
        assert_eq!(
            AdQuery.signed("github.com", Resolver::Quad9).await,
            Some(false)
        );
    }
}
