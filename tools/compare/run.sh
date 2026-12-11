#!/bin/sh
# Made by: Ritesh Rana · Email: contact@riteshrana.engineer
# Version: 0.1.0 · Updated: 2026-12-10
# Copyright © 2026 Ritesh Rana. All rights reserved.
# SPDX-License-Identifier: AGPL-3.0-or-later
# Runs every comparison script against one deployment; non-zero exit when any fails.
# Usage: tools/compare/run.sh [base-url]   (default: production)
set -u
base="${1:-https://whatsmyip.riteshrana.engineer}"
dir="$(cd "$(dirname "$0")" && pwd)"
status=0
for script in geo.py records.py; do
    echo "== $script against $base"
    if python3 -I "$dir/$script" "$base"; then
        echo "PASS $script"
    else
        echo "FAIL $script"
        status=1
    fi
done
exit "$status"
