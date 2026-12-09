#!/bin/sh
# Made by: Ritesh Rana · Email: contact@riteshrana.engineer
# Version: 0.1.0 · Updated: 2026-12-09
# Copyright © 2026 Ritesh Rana. All rights reserved.
# SPDX-License-Identifier: AGPL-3.0-or-later
# An mtr whose reverse-DNS name is not valid UTF-8.
printf "h 0 192.0.2.1\nd 0 r\377uter.example\nx 0 1\np 0 1000 1\n"
