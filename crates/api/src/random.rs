// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Unguessable ids from the operating system's random source.

/// `len` characters drawn evenly from an ASCII `alphabet`: bytes that would favour the
/// first letters are skipped rather than wrapped. Any other alphabet gives empty text.
pub fn text(len: usize, alphabet: &[u8]) -> Result<String, getrandom::Error> {
    if alphabet.is_empty() || !alphabet.is_ascii() {
        return Ok(String::new());
    }
    let n = alphabet.len();
    let fair = 256 - 256 % n;
    let mut out = String::with_capacity(len);
    let mut buf = [0u8; 64];
    while out.len() < len {
        getrandom::fill(&mut buf)?;
        out.extend(
            buf.iter()
                .map(|&b| usize::from(b))
                .filter(|&b| b < fair)
                .map(|b| char::from(alphabet[b % n]))
                .take(len - out.len()),
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const HEX: &[u8] = b"0123456789abcdef";

    #[test]
    fn text_has_the_length_and_only_the_alphabet() {
        let t = text(16, HEX).unwrap();
        assert_eq!(t.len(), 16);
        assert!(t.bytes().all(|b| HEX.contains(&b)), "{t}");
    }

    #[test]
    fn every_letter_is_used_and_draws_differ() {
        let ab = b"abc";
        let seen: HashSet<char> = text(300, ab).unwrap().chars().collect();
        assert_eq!(seen.len(), 3);
        let draws: HashSet<String> = (0..200).map(|_| text(10, HEX).unwrap()).collect();
        assert_eq!(draws.len(), 200);
    }

    #[test]
    fn empty_or_non_ascii_alphabet_gives_empty_text() {
        assert_eq!(text(5, b"").unwrap(), "");
        assert_eq!(text(5, &[b'a', 0xC3]).unwrap(), "");
    }
}
