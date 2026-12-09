// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! One DNS packet in, one answer out. Authoritative only: names outside the zone are
//! REFUSED, never looked up; malformed packets and responses get no reply. Answers are
//! never larger than the question plus one SOA record.

use super::LeakZone;
use hickory_resolver::proto::op::{Edns, Message, MessageType, OpCode, Query, ResponseCode};
use hickory_resolver::proto::rr::rdata::{NS, SOA};
use hickory_resolver::proto::rr::{RData, Record, RecordType};
use hickory_resolver::proto::serialize::binary::BinDecodable;
use std::net::IpAddr;
use std::time::Instant;

/// EDNS payload we offer: fits any path MTU (DNS flag day 2020).
const EDNS_PAYLOAD: u16 = 1232;
/// TTL of our SOA/NS records, and the negative-caching time of NXDOMAIN answers.
const TTL: u32 = 60;

/// The answer to `packet` from `src`, recording run lookups; `None`: send nothing.
pub fn answer(packet: &[u8], src: IpAddr, zone: &LeakZone, now: Instant) -> Option<Vec<u8>> {
    let request = Message::from_bytes(packet).ok()?;
    let head = request.metadata;
    let is_query = head.message_type == MessageType::Query && head.op_code == OpCode::Query;
    let [question] = request.queries.as_slice() else {
        return None;
    };
    if !is_query {
        return None;
    }
    let mut reply = Message::response(head.id, OpCode::Query);
    reply.metadata.recursion_desired = head.recursion_desired;
    reply.add_query(question.clone());
    if request.edns.is_some() {
        let mut edns = Edns::new();
        edns.set_max_payload(EDNS_PAYLOAD);
        reply.set_edns(edns);
    }
    fill(&mut reply, question, src, zone, now);
    reply.to_vec().ok()
}

fn fill(reply: &mut Message, question: &Query, src: IpAddr, zone: &LeakZone, now: Instant) {
    let name = question.name().to_lowercase();
    if !zone.zone.zone_of(&name) {
        reply.metadata.response_code = ResponseCode::Refused;
        return;
    }
    reply.metadata.authoritative = true;
    if name == zone.zone {
        match question.query_type() {
            RecordType::SOA => reply.add_answer(soa(zone)),
            RecordType::NS => reply.add_answer(Record::from_rdata(
                zone.zone.clone(),
                TTL,
                RData::NS(NS(zone.ns.clone())),
            )),
            _ => reply.add_authority(soa(zone)),
        };
        return;
    }
    if let Some(token) = shared::leak::token_of(&name.to_string(), &zone.zone_text) {
        zone.store.record(&token, src, now);
    }
    reply.metadata.response_code = ResponseCode::NXDomain;
    reply.add_authority(soa(zone));
}

fn soa(zone: &LeakZone) -> Record {
    let rname = zone
        .ns
        .prepend_label("hostmaster")
        .unwrap_or_else(|_| zone.ns.clone());
    let data = SOA::new(zone.ns.clone(), rname, 1, 3600, 600, 86_400, TTL);
    Record::from_rdata(zone.zone.clone(), TTL, RData::SOA(data))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PEER_IP: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(198, 51, 100, 7));
    use hickory_resolver::proto::op::{Edns, Message, MessageType, OpCode, Query, ResponseCode};
    use hickory_resolver::proto::rr::{Name, RData, RecordType};
    use hickory_resolver::proto::serialize::binary::BinDecodable;

    const SRC: &str = "198.51.100.53";

    fn zone() -> LeakZone {
        LeakZone::new("leak.example.net", "ns.example.net").unwrap()
    }

    fn query(name: &str, rt: RecordType) -> Vec<u8> {
        let mut m = Message::new(4242, MessageType::Query, OpCode::Query);
        m.metadata.recursion_desired = true;
        m.add_query(Query::query(Name::from_ascii(name).unwrap(), rt));
        m.to_vec().unwrap()
    }

    fn ask(z: &LeakZone, packet: &[u8]) -> Message {
        let out = answer(packet, SRC.parse().unwrap(), z, Instant::now()).expect("an answer");
        assert!(out.len() <= packet.len() + 120, "{} bytes", out.len());
        Message::from_bytes(&out).unwrap()
    }

    #[test]
    fn outside_the_zone_is_refused_and_not_resolved() {
        let z = zone();
        let m = ask(&z, &query("example.com.", RecordType::A));
        assert_eq!(m.metadata.response_code, ResponseCode::Refused);
        assert_eq!(m.metadata.id, 4242);
        assert!(m.answers.is_empty() && !m.metadata.recursion_available);
        let m = ask(&z, &query("evilleak.example.net.", RecordType::A));
        assert_eq!(m.metadata.response_code, ResponseCode::Refused);
    }

    #[test]
    fn apex_answers_soa_and_ns() {
        let z = zone();
        let m = ask(&z, &query("leak.example.net.", RecordType::SOA));
        assert_eq!(m.metadata.response_code, ResponseCode::NoError);
        assert!(m.metadata.authoritative);
        assert!(matches!(m.answers[0].data, RData::SOA(_)));
        let m = ask(&z, &query("LEAK.example.net.", RecordType::NS));
        match &m.answers[0].data {
            RData::NS(ns) => assert_eq!(ns.0.to_string(), "ns.example.net."),
            other => panic!("{other:?}"),
        }
        let m = ask(&z, &query("leak.example.net.", RecordType::A));
        assert!(m.answers.is_empty(), "no data");
        assert!(matches!(m.authorities[0].data, RData::SOA(_)));
    }

    #[test]
    fn run_names_are_recorded_and_answer_nxdomain() {
        let z = zone();
        let t = z.store.register(PEER_IP, Instant::now()).unwrap();
        let name = format!("3-{}.LeAk.example.NET.", t.to_ascii_uppercase());
        let m = ask(&z, &query(&name, RecordType::A));
        assert_eq!(m.metadata.response_code, ResponseCode::NXDomain);
        assert!(m.metadata.authoritative && m.metadata.recursion_desired);
        assert!(matches!(m.authorities[0].data, RData::SOA(_)));
        let (queries, resolvers) = z.store.read(&t, Instant::now()).unwrap();
        assert_eq!(queries, 1);
        assert_eq!(resolvers[0].0, SRC.parse::<IpAddr>().unwrap());
    }

    #[test]
    fn unknown_tokens_and_other_names_record_nothing() {
        let z = zone();
        let t = z.store.register(PEER_IP, Instant::now()).unwrap();
        for name in [
            "3-0000000000000000.leak.example.net.",
            "www.leak.example.net.",
        ] {
            let m = ask(&z, &query(name, RecordType::A));
            assert_eq!(m.metadata.response_code, ResponseCode::NXDomain);
        }
        assert_eq!(z.store.read(&t, Instant::now()).unwrap().0, 0);
    }

    #[test]
    fn edns_is_echoed_with_a_safe_payload() {
        let z = zone();
        let mut m = Message::new(7, MessageType::Query, OpCode::Query);
        m.add_query(Query::query(
            Name::from_ascii("leak.example.net.").unwrap(),
            RecordType::SOA,
        ));
        let mut e = Edns::new();
        e.set_max_payload(4096);
        m.set_edns(e);
        let out = ask(&z, &m.to_vec().unwrap());
        assert_eq!(out.edns.unwrap().max_payload(), 1232);
    }

    #[test]
    fn junk_and_responses_get_no_reply() {
        let z = zone();
        let now = Instant::now();
        let src: IpAddr = SRC.parse().unwrap();
        for junk in [&b""[..], &b"\x12"[..], &[0u8; 11][..], &[0xff; 600][..]] {
            assert!(answer(junk, src, &z, now).is_none());
        }
        // A compression pointer to itself must not loop.
        let mut lp = query("leak.example.net.", RecordType::A);
        lp.truncate(12);
        lp.extend_from_slice(&[0xc0, 0x0c, 0, 1, 0, 1]);
        assert!(answer(&lp, src, &z, now).is_none());
        let mut resp = Message::new(1, MessageType::Response, OpCode::Query);
        resp.add_query(Query::query(
            Name::from_ascii("leak.example.net.").unwrap(),
            RecordType::A,
        ));
        assert!(answer(&resp.to_vec().unwrap(), src, &z, now).is_none());
        let none = Message::new(1, MessageType::Query, OpCode::Query);
        assert!(answer(&none.to_vec().unwrap(), src, &z, now).is_none());
        let mut update = Message::new(1, MessageType::Query, OpCode::Update);
        update.add_query(Query::query(
            Name::from_ascii("leak.example.net.").unwrap(),
            RecordType::A,
        ));
        assert!(answer(&update.to_vec().unwrap(), src, &z, now).is_none());
    }
}
