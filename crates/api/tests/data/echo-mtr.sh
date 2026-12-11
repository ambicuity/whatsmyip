#!/bin/sh
# Made by: Ritesh Rana · Email: contact@riteshrana.engineer
# Version: 0.1.0 · Updated: 2026-12-10
# Copyright © 2026 Ritesh Rana. All rights reserved.
# SPDX-License-Identifier: AGPL-3.0-or-later
# Stands in for an mtr that fails with text built from the target: echoes its arguments
# and a reverse-DNS name to stderr, exits 2.
echo "mtr: cannot reach $* (evil.example)" >&2
exit 2
