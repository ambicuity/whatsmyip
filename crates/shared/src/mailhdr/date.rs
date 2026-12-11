// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! RFC 5322 dates, read by hand: optional weekday, comments, numeric and named zones.

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];
const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
/// Named zones from RFC 5322 and their offsets in minutes.
const ZONES: [(&str, i64); 10] = [
    ("ut", 0),
    ("gmt", 0),
    ("est", -300),
    ("edt", -240),
    ("cst", -360),
    ("cdt", -300),
    ("mst", -420),
    ("mdt", -360),
    ("pst", -480),
    ("pdt", -420),
];

/// The text with comments (nested parentheses) replaced by spaces; `None` when one is left
/// open.
fn without_comments(s: &str) -> Option<String> {
    let mut out = String::with_capacity(s.len());
    let mut depth = 0usize;
    for c in s.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
        if depth > 0 && c == '(' {
            out.push(' ');
        }
    }
    (depth == 0).then_some(out)
}

fn number(s: &str, max_digits: usize) -> Option<i64> {
    if s.is_empty() || s.len() > max_digits || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn month(s: &str) -> Option<i64> {
    let lower = s.to_ascii_lowercase();
    let i = MONTHS.iter().position(|m| lower.starts_with(m))?;
    i64::try_from(i + 1).ok()
}

fn year(s: &str) -> Option<i64> {
    let y = number(s, 4)?;
    Some(match s.len() {
        2 if y < 50 => y + 2000,
        2 | 3 => y + 1900,
        _ => y,
    })
}

/// `hh:mm[:ss[.fraction]]` as seconds of the day.
fn time_of_day(s: &str) -> Option<i64> {
    let mut parts = s.split(':');
    let h = number(parts.next()?, 2)?;
    let m = number(parts.next()?, 2)?;
    let sec = match parts.next() {
        Some(p) => number(p.split('.').next().unwrap_or(p), 2)?,
        None => 0,
    };
    if parts.next().is_some() || h > 23 || m > 59 || sec > 60 {
        return None;
    }
    Some(h * 3600 + m * 60 + sec)
}

/// The zone's offset from UTC in seconds.
fn zone(s: &str) -> Option<i64> {
    let signed = match s.as_bytes().first() {
        Some(b'+') => Some((1, s.get(1..)?)),
        Some(b'-') => Some((-1, s.get(1..)?)),
        _ => None,
    };
    if let Some((sign, digits)) = signed {
        if digits.len() != 4 {
            return None;
        }
        let hh = number(digits.get(..2)?, 2)?;
        let mm = number(digits.get(2..)?, 2)?;
        if hh > 23 || mm > 59 {
            return None;
        }
        return Some(sign * (hh * 3600 + mm * 60));
    }
    let lower = s.to_ascii_lowercase();
    if let Some((_, minutes)) = ZONES.iter().find(|(n, _)| *n == lower) {
        return Some(minutes * 60);
    }
    // Military zones carry no reliable meaning (RFC 5322 4.3): read as UTC.
    (lower.len() == 1 && lower.bytes().all(|b| b.is_ascii_alphabetic() && b != b'j')).then_some(0)
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if is_leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days from 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of a day count from 1970-01-01.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Unix seconds of an RFC 5322 date; `None` when any part is missing or out of range.
pub fn parse_date(s: &str) -> Option<i64> {
    let clean = without_comments(s)?.replace(',', " ");
    let mut words: Vec<&str> = clean.split_whitespace().collect();
    if let Some(first) = words.first() {
        let lower = first.to_ascii_lowercase();
        if DAYS.iter().any(|d| lower.starts_with(d)) {
            words.remove(0);
        }
    }
    // A zone name after the offset ("-0800 PST", "+0100 CET"), outside parentheses, is a
    // comment: 2 to 5 capital letters, nothing else.
    let zone_name =
        |w: &str| (2..=5).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_uppercase());
    if words.len() == 6 && zone_name(words[5]) {
        words.pop();
    }
    let [d, m, y, t, z] = words.as_slice() else {
        return None;
    };
    let (d, m, y) = (number(d, 2)?, month(m)?, year(y)?);
    if !(1900..=9999).contains(&y) || d < 1 || d > days_in_month(y, m) {
        return None;
    }
    let secs = time_of_day(t)?;
    Some(days_from_civil(y, m, d) * 86_400 + secs - zone(z)?)
}

/// `YYYY-MM-DD HH:MM:SS` in UTC.
pub fn format_utc(t: i64) -> String {
    let (days, secs) = (t.div_euclid(86_400), t.rem_euclid(86_400));
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_date_reads_the_forms_mail_servers_write() {
        const DEC_10_0900: i64 = 1_796_893_200;
        let table: [(&str, Option<i64>); 12] = [
            ("Tue, 08 Dec 2026 10:00:04 -0800 (PST)", Some(1_796_752_804)),
            ("8 Dec 2026 17:59:57 +0000", Some(1_796_752_797)),
            ("Wed,  9 Dec 2026 15:20:09 +0100 (CET)", Some(1_796_826_009)),
            ("Thu, 10 Dec 2026 09:00:00 GMT", Some(DEC_10_0900)),
            ("thu, 10 dec 2026 09:00:00 UT", Some(DEC_10_0900)),
            ("Thu, 10 Dec 2026 04:00:00 EST", Some(DEC_10_0900)),
            ("Thu, 10 Dec 2026 02:00:00 PDT", Some(DEC_10_0900)),
            ("Thu, 10 Dec 2026 14:30:00 +0530", Some(DEC_10_0900)),
            ("Thu, 10 Dec 2026 09:00 -0000", Some(DEC_10_0900)),
            (
                "Thu (day) ,10 (x(y)) December 2026 09:00:00.250 +0000 (UTC)",
                Some(DEC_10_0900),
            ),
            ("Thu, 10 Dec 26 09:00:00 +0000", Some(DEC_10_0900)),
            ("Tue, 29 Feb 2000 12:00:00 +0000", Some(951_825_600)),
        ];
        for (s, want) in table {
            assert_eq!(parse_date(s), want, "{s}");
        }
        assert_eq!(parse_date("Thu, 01 Jan 1970 00:00:00 +0000"), Some(0));
        // A zone name written after the offset, without parentheses.
        let named = parse_date("Tue, 8 Dec 2026 10:00:05 -0800 PST");
        assert!(named.is_some());
        assert_eq!(named, parse_date("Tue, 8 Dec 2026 10:00:05 -0800 (PST)"));
        assert_eq!(parse_date("Tue, 8 Dec 2026 10:00:05 -0800 PST extra"), None);
        assert_eq!(parse_date("Tue, 8 Dec 2026 10:00:05 -0800 P5T"), None);
        assert_eq!(
            parse_date("Thu, 10 Dec 2026 09:00:00 Z"),
            Some(DEC_10_0900),
            "military zones read as UTC"
        );
    }

    #[test]
    fn parse_date_refuses_what_it_cannot_place() {
        for s in [
            "",
            "garbage",
            "Thu, 10 Dec 2026 09:00:00",
            "Thu, 10 Dec 2026 09:00:00 +2400",
            "Thu, 10 Dec 2026 09:00:00 +0960",
            "Thu, 10 Dec 2026 09:00:00 +05",
            "Thu, 10 Dec 2026 09:00:00 XYZ",
            "Thu, 10 Foo 2026 09:00:00 +0000",
            "Thu, 32 Dec 2026 09:00:00 +0000",
            "Sat, 29 Feb 2025 09:00:00 +0000",
            "Thu, 10 Dec 2026 24:00:00 +0000",
            "Thu, 10 Dec 2026 09:60:00 +0000",
            "Thu, 10 Dec 2026 09:00:61 +0000",
            "Thu, 10 Dec 99999 09:00:00 +0000",
            "Thu, 10 Dec 2026 9 +0000",
            "Thu, 10 Dec 2026 09:00:00 +0000 extra",
            "((((((((",
            "Thu, 10 Dec 2026 09:00:00 (unclosed +0000",
            "Thu, 99999999999999999999 Dec 2026 09:00:00 +0000",
        ] {
            assert_eq!(parse_date(s), None, "{s}");
        }
    }

    #[test]
    fn format_utc_writes_date_and_time() {
        assert_eq!(format_utc(0), "1970-01-01 00:00:00");
        assert_eq!(format_utc(1_796_752_804), "2026-12-08 18:00:04");
        assert_eq!(format_utc(951_825_600), "2000-02-29 12:00:00");
        assert_eq!(format_utc(-1), "1969-12-31 23:59:59");
    }
}
