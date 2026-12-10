# Made by: Ritesh Rana · Email: contact@riteshrana.engineer
# Version: 0.1.6 · Updated: 2026-12-10
# Copyright © 2026 Ritesh Rana. All rights reserved.
# SPDX-License-Identifier: AGPL-3.0-or-later

# Builds only the API server. The website ships separately as static files.
# Same Debian release as the runtime stage: a newer build glibc stops the binary starting.
FROM rust:1.100.1-slim-bookworm AS build
# aws-lc-sys (rustls crypto) needs cmake and a C compiler.
RUN apt-get update \
 && apt-get install -y --no-install-recommends cmake gcc g++ make \
 && rm -rf /var/lib/apt/lists/*
# Use the image's toolchain as is; rust-toolchain.toml would add wasm and extra components.
ENV RUSTUP_TOOLCHAIN=1.100.1
WORKDIR /src
COPY . .
RUN cargo build --release -p api --locked \
 && cp target/release/api /api

# Debian 12 like distroless cc-debian12 (with its CA roots, for Whois/RDAP), plus mtr for /api/mtr. Only mtr-packet gets raw
# sockets (file capability); Docker's default capability set includes NET_RAW, so the
# container needs no extra flags. The server runs as uid 65532, as with distroless nonroot.
FROM debian:12-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates mtr-tiny libcap2-bin \
 && setcap cap_net_raw+ep /usr/bin/mtr-packet \
 && chmod u-s /usr/bin/mtr-packet \
 && apt-get purge -y libcap2-bin \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --uid 65532 --no-create-home --shell /usr/sbin/nologin nonroot \
 && mkdir -p /data/db && chown 65532:65532 /data/db
COPY --from=build /api /usr/local/bin/whatsmyip-api
# SQLite (status history, share links) lives in /data/db: mount a volume there.
ENV BIND_ADDR=0.0.0.0:8090 GEOIP_DIR=/data/geoip OUI_PATH=/data/oui.csv MTR_BIN=/usr/bin/mtr DATA_DIR=/data/db
# The DNS leak listener is off unless LEAK_ZONE, LEAK_NS and LEAK_DNS_ADDR are all set. It
# listens on 5353 inside the container (a non-root user cannot bind 53, and no extra
# capability is needed); publish it as port 53: -p 53:5353/udp -p 53:5353/tcp.
EXPOSE 8090 5353/udp 5353/tcp
USER nonroot
ENTRYPOINT ["/usr/local/bin/whatsmyip-api"]
