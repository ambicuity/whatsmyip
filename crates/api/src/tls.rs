// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! SSL / TLS Checker: one handshake from the server to a public address the route already
//! checked, whose verifier records the chain and checks that same chain against the system's
//! trusted roots, then a description of what was seen. Certificate text is the server's, untrusted:
//! it is returned as plain, length-capped strings.

mod describe;
mod probe;

pub use describe::describe;
pub use probe::{CA_BUNDLES, RustlsProbe};

use crate::dns::BoxFut;
use std::net::IpAddr;
use std::time::Duration;

/// The whole check, DNS included (spec D3).
pub const TLS_TIMEOUT: Duration = Duration::from_secs(8);
/// Most certificates described from one chain.
pub const MAX_CHAIN: usize = 10;
/// Most subject alternative names listed for the leaf.
pub const MAX_SANS: usize = 100;

/// What the handshakes saw, before it is described.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TlsRaw {
    pub protocol: String,
    pub cipher: String,
    pub alpn: Option<String>,
    /// Why the recorded chain is not trusted; `None` only when it was verified.
    pub trust_error: Option<String>,
    /// DER certificates as the server sent them, leaf first, at most [`MAX_CHAIN`].
    pub chain_der: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TlsError {
    #[error("could not connect")]
    Connect,
    /// The handshake failed for a reason other than the certificate; the text is ours.
    #[error("{0}")]
    Handshake(String),
    #[error("timed out")]
    Timeout,
    /// The address is not public; never connected.
    #[error("refused")]
    Refused,
    /// No checker on this server (tests, or no trusted roots found).
    #[error("not available")]
    Unavailable,
}

pub trait TlsProbe: Send + Sync {
    /// Handshakes with `ip:port`, sending `host` as the server name.
    fn check<'a>(
        &'a self,
        host: &'a str,
        ip: IpAddr,
        port: u16,
    ) -> BoxFut<'a, Result<TlsRaw, TlsError>>;
}

/// Used when no checker is configured.
pub struct NoTls;

impl TlsProbe for NoTls {
    fn check<'a>(&'a self, _: &'a str, _: IpAddr, _: u16) -> BoxFut<'a, Result<TlsRaw, TlsError>> {
        Box::pin(async { Err(TlsError::Unavailable) })
    }
}
