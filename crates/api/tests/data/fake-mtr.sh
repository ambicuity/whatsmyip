#!/bin/sh
# Made by: Ritesh Rana · Email: contact@riteshrana.engineer
# Version: 0.1.0 · Updated: 2026-12-09
# Copyright © 2026 Ritesh Rana. All rights reserved.
# SPDX-License-Identifier: AGPL-3.0-or-later
# Stands in for mtr in tests: prints its arguments, then a two-hop raw trace.
echo "args $*"
echo "h 0 192.0.2.1"
echo "p 0 1200 0"
echo "h 1 1.1.1.1"
echo "p 1 4100 0"
