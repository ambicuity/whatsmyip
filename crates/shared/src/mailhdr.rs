// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Email Header Analyzer: a pasted header block read into hops (oldest first), the
//! originating address and the SPF, DKIM and DMARC results. Runs in the browser only; the
//! pasted text is never sent anywhere. Never panics, whatever it is given.

mod date;

pub use date::{format_utc, parse_date};

use std::fmt;
use std::net::IpAddr;

/// Largest input read, in bytes.
pub const MAX_INPUT: usize = 256 * 1024;
/// Most hops kept: the newest ones, which the receiving side added.
pub const MAX_HOPS: usize = 100;
/// Longest value kept, in characters.
pub const MAX_VALUE: usize = 255;

/// Why a paste could not be read. `Display` is the sentence shown to the visitor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailError {
    TooLong,
    NoReceived,
}

impl fmt::Display for MailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLong => "That is too long to be an email header.",
            Self::NoReceived => "No Received lines were found.",
        })
    }
}

impl std::error::Error for MailError {}

/// SPF, DKIM and DMARC as the topmost `Authentication-Results` header recorded them;
/// `mixed` when that header gives one mechanism results that disagree (RFC 8601 B.6).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailAuth {
    pub spf: Option<String>,
    pub dkim: Option<String>,
    pub dmarc: Option<String>,
}

/// One `Received` line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailHop {
    pub from: Option<String>,
    pub by: Option<String>,
    pub with: Option<String>,
    pub ip: Option<IpAddr>,
    /// Unix seconds.
    pub time: Option<i64>,
    /// Seconds since the previous hop; negative when this hop's clock runs behind (skew).
    /// `None` for the first hop, or when either time is missing.
    pub delay_s: Option<i64>,
}

/// What a header block says about a message's path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailTrace {
    pub hops: Vec<MailHop>,
    pub origin_ip: Option<IpAddr>,
    pub auth: MailAuth,
    pub from: Option<String>,
    pub to: Option<String>,
    pub subject: Option<String>,
    pub date: Option<String>,
    pub message_id: Option<String>,
}

/// A value cut to [`MAX_VALUE`] characters; `None` when empty.
fn cap(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.chars().take(MAX_VALUE).collect())
}

/// A field name: printable ASCII without spaces (RFC 5322 2.2).
fn is_name(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| (33..=126).contains(&b))
}

/// Header fields before the first blank line, unfolded: `(lower-case name, value)`. Leading
/// blank lines are skipped; lines that are not fields are ignored.
fn fields(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let (mut started, mut in_field) = (false, false);
    for line in text.lines() {
        if line.trim().is_empty() {
            if started {
                break;
            }
            continue;
        }
        started = true;
        if line.starts_with([' ', '\t']) {
            if let (true, Some((_, value))) = (in_field, out.last_mut()) {
                value.push(' ');
                value.push_str(line.trim());
            }
            continue;
        }
        in_field = match line.split_once(':') {
            Some((name, value)) if is_name(name) => {
                out.push((name.to_ascii_lowercase(), value.trim().to_string()));
                true
            }
            _ => false,
        };
    }
    out
}

/// Words outside comments and the text of top-level comments, in order.
enum Item {
    Word(String),
    Comment(String),
}

fn flush(current: &mut String, comment: bool, out: &mut Vec<Item>) {
    if !current.is_empty() {
        let text = std::mem::take(current);
        out.push(if comment {
            Item::Comment(text)
        } else {
            Item::Word(text)
        });
    }
}

fn items(s: &str) -> Vec<Item> {
    let mut out = Vec::new();
    let (mut depth, mut current) = (0usize, String::new());
    for c in s.chars() {
        match c {
            '(' if depth == 0 => {
                flush(&mut current, false, &mut out);
                depth = 1;
            }
            '(' => {
                depth += 1;
                current.push(c);
            }
            ')' if depth == 1 => {
                flush(&mut current, true, &mut out);
                depth = 0;
            }
            ')' if depth > 1 => {
                depth -= 1;
                current.push(c);
            }
            c if depth == 0 && c.is_whitespace() => flush(&mut current, false, &mut out),
            c => current.push(c),
        }
    }
    flush(&mut current, depth > 0, &mut out);
    out
}

const KEYWORDS: [&str; 6] = ["from", "by", "via", "with", "id", "for"];

/// One clause of a `Received` line: its words and the text of its comments.
#[derive(Default)]
struct Clause {
    words: Vec<String>,
    comments: Vec<String>,
}

fn clauses(s: &str) -> Vec<(&'static str, Clause)> {
    let mut out: Vec<(&'static str, Clause)> = Vec::new();
    for item in items(s) {
        match item {
            Item::Word(w) => match KEYWORDS.iter().find(|k| k.eq_ignore_ascii_case(&w)) {
                Some(k) => out.push((k, Clause::default())),
                None => {
                    if let Some((_, c)) = out.last_mut() {
                        c.words.push(w);
                    }
                }
            },
            Item::Comment(t) => {
                if let Some((_, c)) = out.last_mut() {
                    c.comments.push(t);
                }
            }
        }
    }
    out
}

/// An address written as `1.2.3.4`, `[1.2.3.4]`, `[IPv6:…]` or a bare IPv6 address.
fn address(token: &str) -> Option<IpAddr> {
    let t = token.trim_end_matches(['.', ':']);
    let t = match t.get(..5) {
        Some(p) if p.eq_ignore_ascii_case("ipv6:") => t.get(5..)?,
        _ => t,
    };
    t.parse::<IpAddr>().ok().filter(|ip| !ip.is_unspecified())
}

fn addresses(text: &str) -> impl Iterator<Item = IpAddr> + '_ {
    text.split(|c: char| c.is_whitespace() || "()[]<>,;=\"'".contains(c))
        .filter_map(address)
}

/// The sending side's address: the one the receiver recorded in a comment first, a public
/// one before a private one.
fn sender_ip(c: &Clause) -> Option<IpAddr> {
    let found: Vec<IpAddr> = c
        .comments
        .iter()
        .chain(c.words.iter())
        .flat_map(|t| addresses(t))
        .take(16)
        .collect();
    found
        .iter()
        .find(|ip| crate::validate::is_public(**ip))
        .or_else(|| found.first())
        .copied()
}

fn hop(value: &str) -> MailHop {
    let (route, date) = match value.rsplit_once(';') {
        Some((r, d)) => (r, Some(d)),
        None => (value, None),
    };
    let parts = clauses(route);
    let get = |k: &str| parts.iter().find(|(n, _)| *n == k).map(|(_, c)| c);
    let words = |k: &str| get(k).and_then(|c| cap(&c.words.join(" ")));
    MailHop {
        from: words("from"),
        by: words("by"),
        with: words("with"),
        ip: get("from").and_then(sender_ip),
        time: date.and_then(parse_date),
        delay_s: None,
    }
}

/// Oldest first, with the delay since the previous hop (negative: that hop's clock runs behind).
fn hops(received: Vec<&str>) -> Vec<MailHop> {
    let mut out: Vec<MailHop> = received.into_iter().take(MAX_HOPS).map(hop).collect();
    out.reverse();
    let times: Vec<Option<i64>> = out.iter().map(|h| h.time).collect();
    for (i, h) in out.iter_mut().enumerate().skip(1) {
        h.delay_s = match (times.get(i - 1).copied().flatten(), h.time) {
            (Some(a), Some(b)) => Some(b.saturating_sub(a)),
            _ => None,
        };
    }
    out
}

/// Every `name=result` in an `Authentication-Results` value, each at the start of a part.
fn results_of(value: &str, name: &str) -> Vec<String> {
    let lower = value.to_ascii_lowercase();
    let pattern = format!("{name}=");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = lower.get(from..).and_then(|rest| rest.find(&pattern)) {
        let at = from + i;
        let starts_part = at == 0
            || lower
                .get(..at)
                .and_then(|b| b.chars().next_back())
                .is_some_and(|c| c.is_whitespace() || c == ';');
        if starts_part {
            let word: String = lower
                .get(at + pattern.len()..)
                .unwrap_or_default()
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .take(20)
                .collect();
            if !word.is_empty() {
                out.push(word);
            }
        }
        from = at + pattern.len();
    }
    out
}

/// The one result for `name`; `mixed` when the header gives several that disagree.
fn mechanism(value: &str, name: &str) -> Option<String> {
    let found = results_of(value, name);
    let first = found.first()?;
    Some(if found.iter().all(|r| r == first) {
        first.clone()
    } else {
        "mixed".to_string()
    })
}

/// SPF, DKIM and DMARC from the topmost `Authentication-Results` only: the receiving
/// server adds it last, above any the sender may have written.
fn auth(fields: &[(String, String)]) -> MailAuth {
    let top = fields
        .iter()
        .find(|(n, _)| n == "authentication-results")
        .map(|(_, v)| v.as_str());
    let find = |m: &str| top.and_then(|v| mechanism(v, m));
    MailAuth {
        spf: find("spf"),
        dkim: find("dkim"),
        dmarc: find("dmarc"),
    }
}

/// Reads a header block.
pub fn parse(text: &str) -> Result<MailTrace, MailError> {
    if text.len() > MAX_INPUT {
        return Err(MailError::TooLong);
    }
    let fields = fields(text);
    let received: Vec<&str> = fields
        .iter()
        .filter(|(n, _)| n == "received")
        .map(|(_, v)| v.as_str())
        .collect();
    if received.is_empty() {
        return Err(MailError::NoReceived);
    }
    let hops = hops(received);
    // Only the oldest hop says where the message entered; a newer hop's address is a relay.
    let origin_ip = hops
        .first()
        .and_then(|h| h.ip)
        .filter(|ip| crate::validate::is_public(*ip));
    let first = |name: &str| {
        fields
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, v)| cap(v))
    };
    Ok(MailTrace {
        origin_ip,
        auth: auth(&fields),
        from: first("from"),
        to: first("to"),
        subject: first("subject"),
        date: first("date"),
        message_id: first("message-id"),
        hops,
    })
}

#[cfg(test)]
mod tests;
