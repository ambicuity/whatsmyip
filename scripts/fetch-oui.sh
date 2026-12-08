#!/usr/bin/env bash
# Made by: Ritesh Rana · Email: contact@riteshrana.engineer
# Version: 0.1.0 · Updated: 2026-12-08
# Copyright © 2026 Ritesh Rana. All rights reserved.
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Downloads the IEEE MA-L registry used by /api/mac to $OUI_PATH (default data/oui.csv).
# The file is public but large; it is never committed.
set -euo pipefail

OUI_URL="https://standards-oui.ieee.org/oui/oui.csv"
OUT="${OUI_PATH:-data/oui.csv}"
mkdir -p "$(dirname "$OUT")"
TMP="$(mktemp "${OUT}.XXXXXX")"
trap 'rm -f "$TMP"' EXIT
curl --fail --silent --show-error --location --user-agent "whatsmyip-oui-fetch" "$OUI_URL" -o "$TMP"
head -1 "$TMP" | grep -q '^Registry,Assignment,Organization Name' || { echo "unexpected format" >&2; exit 1; }
mv "$TMP" "$OUT"
trap - EXIT
echo "saved $(($(wc -l < "$OUT") - 1)) vendor prefixes to $OUT"
