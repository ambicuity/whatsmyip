// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/dns/{domain}?type=A,MX&resolver=google`.

use crate::dns::{DEFAULT_TYPES, DnsError, RecordType, Resolver};
use crate::format::Out;
use crate::{ApiError, State};
use axum::extract::{Path, Query, State as S};
use axum::response::Response;
use serde_json::{Map, Value};
use shared::validate::parse_domain;
use std::collections::HashMap;

fn types(q: &HashMap<String, String>) -> Result<Vec<RecordType>, ApiError> {
    let Some(list) = q.get("type") else {
        return Ok(DEFAULT_TYPES.to_vec());
    };
    let bad = || {
        ApiError::InvalidInput(
            "type must be a list of A, AAAA, MX, TXT, NS, CNAME, SOA, CAA".into(),
        )
    };
    let mut out = Vec::new();
    for t in list.split(',') {
        let rt = RecordType::parse(t).ok_or_else(bad)?;
        if !out.contains(&rt) {
            out.push(rt);
        }
    }
    if out.is_empty() { Err(bad()) } else { Ok(out) }
}

fn resolver(q: &HashMap<String, String>) -> Result<Resolver, ApiError> {
    match q.get("resolver") {
        None => Ok(Resolver::default()),
        Some(r) => Resolver::parse(r).ok_or_else(|| {
            ApiError::InvalidInput("resolver must be cloudflare, google or quad9".into())
        }),
    }
}

type Answer = Result<(Vec<String>, Option<u32>), DnsError>;

/// Every asked type, in order; any upstream failure fails the whole answer.
async fn ask(
    st: &State,
    name: &str,
    wanted: &[RecordType],
    via: Resolver,
) -> Result<Vec<(RecordType, Answer)>, ApiError> {
    let mut set = tokio::task::JoinSet::new();
    for (i, rt) in wanted.iter().copied().enumerate() {
        let (dns, name) = (st.dns.clone(), name.to_string());
        set.spawn(async move { (i, rt, dns.lookup_ttl(&name, rt, via).await) });
    }
    let upstream =
        || ApiError::Upstream("The DNS resolver did not answer in time. Retry shortly.".into());
    let all = tokio::time::timeout(st.upstream_timeout, set.join_all())
        .await
        .map_err(|_| upstream())?;
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by_key(|(i, _, _)| *i);
    if all
        .iter()
        .any(|(_, _, r)| matches!(r, Err(DnsError::Upstream)))
    {
        return Err(upstream());
    }
    Ok(all.into_iter().map(|(_, rt, r)| (rt, r)).collect())
}

pub async fn records(
    S(st): S<State>,
    Path(raw): Path<String>,
    Query(q): Query<HashMap<String, String>>,
    out: Out,
) -> Result<Response, ApiError> {
    let name = parse_domain(&raw).map_err(|e| ApiError::InvalidInput(e.to_string()))?;
    let (wanted, via) = (types(&q)?, resolver(&q)?);
    let wait = st.upstream_timeout;
    let (answers, signed) = tokio::join!(
        ask(&st, &name, &wanted, via),
        tokio::time::timeout(wait, st.dnssec.signed(&name, via))
    );
    let answers = answers?;
    if answers
        .iter()
        .all(|(_, r)| matches!(r, Err(DnsError::NxDomain)))
    {
        return Err(ApiError::NotFound(format!(
            "{name} does not exist (NXDOMAIN)"
        )));
    }
    let mut body = Map::new();
    body.insert("domain".into(), Value::String(name));
    body.insert("resolver".into(), Value::String(via.name().into()));
    let mut ttl = Map::new();
    for (rt, r) in answers {
        let (list, secs) = r.unwrap_or_default();
        let list = list.into_iter().map(Value::String).collect();
        body.insert(rt.name().into(), Value::Array(list));
        ttl.insert(rt.name().into(), secs.map_or(Value::Null, Value::from));
    }
    body.insert("ttl".into(), Value::Object(ttl));
    let signed = signed.ok().flatten();
    body.insert("dnssec".into(), signed.map_or(Value::Null, Value::Bool));
    Ok(out.send(Value::Object(body)))
}
