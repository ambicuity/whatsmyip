#!/bin/sh
# Made by: Ritesh Rana · Email: contact@riteshrana.engineer
# Version: 0.1.0 · Updated: 2026-12-09
# Copyright © 2026 Ritesh Rana. All rights reserved.
# SPDX-License-Identifier: AGPL-3.0-or-later
# Stands in for an mtr without raw-socket permission: says why on stderr, exits 1.
echo "mtr-packet: Failure to open IPv4 sockets: Operation not permitted" >&2
exit 1
