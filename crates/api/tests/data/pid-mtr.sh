#!/bin/sh
# Made by: Ritesh Rana · Email: contact@riteshrana.engineer
# Version: 0.1.0 · Updated: 2026-12-09
# Copyright © 2026 Ritesh Rana. All rights reserved.
# SPDX-License-Identifier: AGPL-3.0-or-later
# Hangs like slow-mtr.sh but records its PID, so a test can check it was killed.
echo $$ > "${TMPDIR:-/tmp}/whatsmyip-pid-mtr.pid"
exec sleep 30
