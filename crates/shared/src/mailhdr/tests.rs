// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Header fixtures written by hand in the shape Gmail, Outlook and a forwarding server write
//! them, and input that is not a header at all.

use super::*;

/// Gmail-style: newest first, an internal hop with no `from`, `-0800` and `+0000` zones.
pub const GMAIL: &str = "Delivered-To: alice@example.com
Received: by 2002:a05:6a10:1234:b0:5c1:aaaa:bbbb with SMTP id x12csp123456pxb;
        Tue, 8 Dec 2026 10:00:05 -0800 (PST)
X-Received: by 2002:a17:90a:abcd:: with SMTP id q13mr1234567pjm.12;
        Tue, 08 Dec 2026 10:00:05 -0800 (PST)
ARC-Seal: i=1; a=rsa-sha256; t=1765216805; cv=none;
Return-Path: <bob@sender.example>
Received: from mail-sor-f41.google.com (mail-sor-f41.google.com. [209.85.220.41])
        by mx.google.com with SMTPS id a1sor123456pfb.12.2026.12.08.10.00.04
        for <alice@example.com>
        (Google Transport Security);
        Tue, 08 Dec 2026 10:00:04 -0800 (PST)
Received-SPF: pass (google.com: domain of bob@sender.example designates 209.85.220.41 as permitted sender) client-ip=209.85.220.41;
Authentication-Results: mx.google.com;
       dkim=pass header.i=@sender.example header.s=20230601 header.b=AbCdEf12;
       spf=pass (google.com: domain of bob@sender.example designates 209.85.220.41 as permitted sender) smtp.mailfrom=bob@sender.example;
       dmarc=pass (p=NONE sp=NONE dis=NONE) header.from=sender.example
Received: from [192.168.1.20] (host-81-2-69-142.example.net. [81.2.69.142])
        by smtp.sender.example with ESMTPSA id abc123
        for <alice@example.com>;
        Tue, 08 Dec 2026 17:59:58 +0000
From: Bob <bob@sender.example>
To: Alice <alice@example.com>
Subject: Lunch on Friday?
Date: Tue, 8 Dec 2026 17:59:57 +0000
Message-ID: <CAF123abc@mail.gmail.com>

Hi Alice,
Received: from evil.example ([6.6.6.6]) by x; Tue, 8 Dec 2026 10:00:05 +0000
";

/// Outlook-style: IPv6 in parentheses and in `[IPv6:…]`, a clock that runs 2 s behind.
pub const OUTLOOK: &str =
    "Received: from DM6PR11MB1234.namprd11.prod.outlook.com (2603:10b6:5:1c0::20)
 by DM6PR11MB5678.namprd11.prod.outlook.com with HTTPS; Wed, 9 Dec 2026
 14:20:11 +0000
Received: from BN9PR03CA0001.namprd03.prod.outlook.com (2603:10b6:408:13d::6)
 by DM6PR11MB1234.namprd11.prod.outlook.com (2603:10b6:5:1c0::20) with
 Microsoft SMTP Server (version=TLS1_2,
 cipher=TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384) id 15.20.7000.1; Wed, 9 Dec 2026
 14:20:10 +0000
Received: from mail.partner.example (2a01:4f8:c17:1234::1) by
 BN9PR03CA0001.mail.protection.outlook.com (10.167.243.89) with Microsoft SMTP
 Server (version=TLS1_3, cipher=TLS_AES_256_GCM_SHA384) id 15.20.7000.1 via
 Frontend Transport; Wed, 9 Dec 2026 14:20:12 +0000
Received: from relay.partner.example ([IPv6:2a01:4f8:c17:1234::2])
\tby mail.partner.example (Postfix) with ESMTP id 4ABC123
\tfor <carol@contoso.example>; Wed,  9 Dec 2026 15:20:09 +0100 (CET)
Authentication-Results: spf=pass (sender IP is 2a01:4f8:c17:1234::1)
 smtp.mailfrom=partner.example; dkim=none (message not signed)
 header.d=none;dmarc=fail action=none header.from=partner.example;compauth=fail reason=001
From: Dave <dave@partner.example>
To: carol@contoso.example
Subject: =?utf-8?B?UmU6IFF1b3Rl?=
Date: Wed, 9 Dec 2026 15:20:08 +0100
Message-ID: <20261209142008.ABC@partner.example>
";

/// A forwarded message: CRLF, header names in odd case, leading blank lines, and a
/// forwarded header block in the body that must be ignored.
pub const FORWARDED: &str = "\r\n\r\nRECEIVED: from smtp.forwarder.example (smtp.forwarder.example [81.2.69.160])\r\n\tby mx.dest.example with ESMTPS id 1;\r\n\tThu, 10 Dec 2026 09:00:02 +0000\r\nreceived: from laptop.local ([10.0.0.5]) by smtp.forwarder.example with ESMTP id 2; Thu, 10 Dec 2026 09:00:00 +0000\r\nsUbJeCt: Fwd: report\r\n\r\n---------- Forwarded message ---------\r\nReceived: from evil.example ([6.6.6.6]) by x with SMTP; Thu, 10 Dec 2026 08:00:00 +0000\r\nAuthentication-Results: x; spf=fail\r\n";

fn ip(s: &str) -> Option<IpAddr> {
    Some(s.parse().unwrap())
}

#[test]
fn gmail_hops_are_oldest_first_with_delays() {
    let t = parse(GMAIL).unwrap();
    assert_eq!(t.hops.len(), 3, "{:?}", t.hops);
    let first = &t.hops[0];
    assert_eq!(first.from.as_deref(), Some("[192.168.1.20]"));
    assert_eq!(first.by.as_deref(), Some("smtp.sender.example"));
    assert_eq!(first.with.as_deref(), Some("ESMTPSA"));
    assert_eq!(
        first.ip,
        ip("81.2.69.142"),
        "the peer address, not the HELO"
    );
    assert_eq!(first.time, Some(1_796_752_798));
    assert_eq!(first.delay_s, None, "nothing before the first hop");
    let second = &t.hops[1];
    assert_eq!(second.from.as_deref(), Some("mail-sor-f41.google.com"));
    assert_eq!(second.by.as_deref(), Some("mx.google.com"));
    assert_eq!(second.with.as_deref(), Some("SMTPS"));
    assert_eq!(second.ip, ip("209.85.220.41"));
    assert_eq!(second.delay_s, Some(6));
    let third = &t.hops[2];
    assert_eq!(third.from, None);
    assert_eq!(third.ip, None);
    assert_eq!(
        third.by.as_deref(),
        Some("2002:a05:6a10:1234:b0:5c1:aaaa:bbbb")
    );
    assert_eq!(third.delay_s, Some(1));
    assert_eq!(t.origin_ip, ip("81.2.69.142"));
}

#[test]
fn gmail_auth_and_summary_fields() {
    let t = parse(GMAIL).unwrap();
    assert_eq!(
        t.auth,
        MailAuth {
            spf: Some("pass".into()),
            dkim: Some("pass".into()),
            dmarc: Some("pass".into()),
        }
    );
    assert_eq!(t.from.as_deref(), Some("Bob <bob@sender.example>"));
    assert_eq!(t.to.as_deref(), Some("Alice <alice@example.com>"));
    assert_eq!(t.subject.as_deref(), Some("Lunch on Friday?"));
    assert_eq!(t.date.as_deref(), Some("Tue, 8 Dec 2026 17:59:57 +0000"));
    assert_eq!(t.message_id.as_deref(), Some("<CAF123abc@mail.gmail.com>"));
}

#[test]
fn outlook_ipv6_folding_and_clock_skew() {
    let t = parse(OUTLOOK).unwrap();
    assert_eq!(t.hops.len(), 4, "{:?}", t.hops);
    assert_eq!(t.hops[0].from.as_deref(), Some("relay.partner.example"));
    assert_eq!(t.hops[0].ip, ip("2a01:4f8:c17:1234::2"), "[IPv6:…]");
    assert_eq!(t.hops[0].by.as_deref(), Some("mail.partner.example"));
    assert_eq!(t.hops[0].with.as_deref(), Some("ESMTP"));
    assert_eq!(t.hops[0].time, Some(1_796_826_009));
    assert_eq!(t.hops[1].ip, ip("2a01:4f8:c17:1234::1"), "bare in parens");
    assert_eq!(
        t.hops[1].by.as_deref(),
        Some("BN9PR03CA0001.mail.protection.outlook.com")
    );
    assert_eq!(t.hops[1].with.as_deref(), Some("Microsoft SMTP Server"));
    assert_eq!(t.hops[1].delay_s, Some(3));
    assert_eq!(
        t.hops[2].delay_s,
        Some(-2),
        "a clock 2 s behind is kept, not hidden as 0"
    );
    assert_eq!(t.hops[3].delay_s, Some(1));
    assert_eq!(t.hops[3].time, Some(1_796_826_011), "date folded mid-way");
    assert_eq!(t.origin_ip, ip("2a01:4f8:c17:1234::2"));
    assert_eq!(t.auth.spf.as_deref(), Some("pass"));
    assert_eq!(t.auth.dkim.as_deref(), Some("none"));
    assert_eq!(t.auth.dmarc.as_deref(), Some("fail"));
    assert_eq!(t.subject.as_deref(), Some("=?utf-8?B?UmU6IFF1b3Rl?="));
}

#[test]
fn forwarded_body_is_ignored_and_names_are_case_insensitive() {
    let t = parse(FORWARDED).unwrap();
    assert_eq!(t.hops.len(), 2, "{:?}", t.hops);
    assert_eq!(t.hops[0].ip, ip("10.0.0.5"));
    assert_eq!(t.hops[1].ip, ip("81.2.69.160"));
    assert_eq!(t.hops[1].delay_s, Some(2));
    // The oldest hop has only a private address: no public origin is known.
    assert_eq!(t.origin_ip, None, "never taken from a newer hop");
    assert_eq!(t.auth, MailAuth::default(), "body's results not read");
    assert_eq!(t.subject.as_deref(), Some("Fwd: report"));
    assert_eq!(t.from, None);
}

#[test]
fn authentication_results_with_and_without_each_mechanism() {
    let base = "Received: from a ([81.2.69.142]) by b; Thu, 10 Dec 2026 09:00:00 +0000\n";
    let cases = [
        (
            "x; spf=softfail smtp.mailfrom=a",
            (Some("softfail"), None, None),
        ),
        (
            "x; dkim=fail (bad sig) header.d=a",
            (None, Some("fail"), None),
        ),
        ("x;dmarc=PASS header.from=a", (None, None, Some("pass"))),
        ("x; none", (None, None, None)),
        (
            "x; compauth=pass; header.spf=fail; arc=pass",
            (None, None, None),
        ),
        ("x; spf=", (None, None, None)),
    ];
    for (value, (spf, dkim, dmarc)) in cases {
        let t = parse(&format!("{base}Authentication-Results: {value}\n")).unwrap();
        assert_eq!(t.auth.spf.as_deref(), spf, "{value}");
        assert_eq!(t.auth.dkim.as_deref(), dkim, "{value}");
        assert_eq!(t.auth.dmarc.as_deref(), dmarc, "{value}");
    }
    let t = parse(base).unwrap();
    assert_eq!(t.auth, MailAuth::default(), "no header at all");
}

#[test]
fn only_the_topmost_authentication_results_is_read() {
    // The lower one could have been written by the sender; it is never read.
    let text = "Authentication-Results: mine; spf=pass\nAuthentication-Results: theirs; spf=fail; dkim=pass; dmarc=pass\nReceived: from a by b; x\n";
    let t = parse(text).unwrap();
    assert_eq!(t.auth.spf.as_deref(), Some("pass"));
    assert_eq!(t.auth.dkim, None, "not in the topmost header");
    assert_eq!(t.auth.dmarc, None, "not in the topmost header");
    assert_eq!(t.hops[0].time, None, "an unreadable date is not guessed");
}

#[test]
fn disagreeing_results_for_one_mechanism_read_mixed() {
    // RFC 8601 B.6: two signatures, one good and one bad.
    let text = "Authentication-Results: mx.example; dkim=pass header.d=a.example; dkim=fail (bad) header.d=b.example; spf=pass; spf=pass\nReceived: from a by b; x\n";
    let t = parse(text).unwrap();
    assert_eq!(t.auth.dkim.as_deref(), Some("mixed"));
    assert_eq!(t.auth.spf.as_deref(), Some("pass"), "agreeing results stay");
}

#[test]
fn origin_comes_only_from_the_oldest_hop() {
    let text = "Received: from relay ([81.2.69.160]) by mx; Thu, 10 Dec 2026 09:00:02 +0000\nReceived: from laptop ([10.0.0.5]) by relay; Thu, 10 Dec 2026 09:00:00 +0000\n";
    assert_eq!(parse(text).unwrap().origin_ip, None);
    let text = "Received: from relay ([81.2.69.160]) by mx; Thu, 10 Dec 2026 09:00:02 +0000\nReceived: from laptop ([81.2.69.142]) by relay; Thu, 10 Dec 2026 09:00:00 +0000\n";
    assert_eq!(parse(text).unwrap().origin_ip, ip("81.2.69.142"));
}

#[test]
fn errors_read_as_the_spec_says() {
    assert_eq!(
        MailError::TooLong.to_string(),
        "That is too long to be an email header."
    );
    assert_eq!(
        MailError::NoReceived.to_string(),
        "No Received lines were found."
    );
    assert_eq!(parse(""), Err(MailError::NoReceived));
    assert_eq!(
        parse("From: a@b.example\nSubject: hi\n"),
        Err(MailError::NoReceived)
    );
    assert_eq!(
        parse("\nReceived: from a by b; Thu, 10 Dec 2026 09:00:00 +0000"),
        parse("Received: from a by b; Thu, 10 Dec 2026 09:00:00 +0000"),
        "leading blank lines are skipped"
    );
}

#[test]
fn long_values_are_cut_and_hops_capped() {
    let long = "x".repeat(5_000);
    let t = parse(&format!("Received: from {long} by b; x\nSubject: {long}\n")).unwrap();
    assert!(t.hops[0].from.as_ref().unwrap().chars().count() <= MAX_VALUE);
    assert!(t.subject.unwrap().chars().count() <= MAX_VALUE);
    let many = "Received: from a ([81.2.69.142]) by b; Thu, 10 Dec 2026 09:00:00 +0000\n"
        .repeat(MAX_HOPS * 3);
    assert_eq!(parse(&many).unwrap().hops.len(), MAX_HOPS);
}

/// xorshift64: the same pseudo-random sequence on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

const PIECES: [&str; 32] = [
    "Received:",
    "received: ",
    "Authentication-Results:",
    "from ",
    " by ",
    " with ",
    " id ",
    " for ",
    "(",
    ")",
    "[",
    "]",
    "IPv6:",
    "::",
    "1.2.3.4",
    "81.2.69.142",
    "2a01:4f8::1",
    ";",
    "\n",
    "\r\n",
    "\n ",
    "\n\t",
    ",",
    "Dec",
    "+0000",
    "-9999",
    "99:99:99",
    "spf=",
    "dkim=pass",
    "é",
    "\u{0}",
    "\u{fffd}",
];

fn soup(rng: &mut Rng) -> String {
    let n = rng.below(400);
    (0..n).map(|_| PIECES[rng.below(PIECES.len())]).collect()
}

fn bytes(rng: &mut Rng) -> String {
    let n = rng.below(3_000);
    let raw: Vec<u8> = (0..n).map(|_| rng.next().to_le_bytes()[0]).collect();
    String::from_utf8_lossy(&raw).into_owned()
}

fn check(text: &str) {
    match parse(text) {
        Ok(t) => {
            assert!(t.hops.len() <= MAX_HOPS);
            assert!(t.hops.first().is_none_or(|h| h.delay_s.is_none()));
        }
        Err(e) => assert!(text.len() <= MAX_INPUT || e == MailError::TooLong, "{e:?}"),
    }
}

#[test]
fn garbage_and_oversized_input_never_panics() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..300 {
        check(&soup(&mut rng));
        check(&bytes(&mut rng));
    }
    let html =
        "<html><body><p>Received: from <b>x</b> by y;</p><script>alert(1)</script></body></html>";
    check(html);
    let folded = format!(
        "Received: from a{}; Thu, 10 Dec 2026 09:00:00 +0000\n",
        "\n (".repeat(50_000)
    );
    check(&folded);
    let deep = format!("Received: from a{}\n", "\n\t x".repeat(40_000));
    check(&deep);
    let parens = format!("Received: {}", "(".repeat(MAX_INPUT - 20));
    check(&parens);
    let colons = format!("Received: from {}", ":".repeat(MAX_INPUT - 20));
    check(&colons);
    let at_limit = "Received: from a ([81.2.69.142]) by b; Thu, 10 Dec 2026 09:00:00 +0000\n"
        .repeat(MAX_INPUT / 80);
    assert!(at_limit.len() <= MAX_INPUT);
    assert!(parse(&at_limit).is_ok());
    let big = "Received: from a by b; x\n".repeat(300 * 1024 / 25 + 1);
    assert!(big.len() > 300 * 1024);
    assert_eq!(parse(&big), Err(MailError::TooLong));
    let attachment = format!("{GMAIL}\n{}", "QUJD".repeat(5 * 1024 * 1024 / 4));
    assert_eq!(parse(&attachment), Err(MailError::TooLong));
    let one_over = "a".repeat(MAX_INPUT + 1);
    assert_eq!(parse(&one_over), Err(MailError::TooLong));
    for odd in [
        "Received: from a by b; Thu, 10 Dec 2026 09:00:00 +9999",
        "Received: from a by b; Thu, 10 Dec 2026 09:00:00 -2359",
        "Received: from a by b; Thu, 10 Dec 2026 09:00:00 +1400 (LINT)",
        "Received: from a by b; Thu, 10 Dec 2026 09:00:00 CEST",
        "Received: from a by b; 31 Dec 9999 23:59:60 -2359",
        "Received: from a by b; 1 Jan 0001 00:00:00 +0000",
        "Received: from a by b; Thu, 10 Dec 2026 09:00:00 (((+0000",
        "Received: from a by b;;;;",
        "Received: ;",
        "Received:",
    ] {
        check(odd);
    }
}
