# Made by: Ritesh Rana · Email: contact@riteshrana.engineer
# Version: 0.1.0 · Updated: 2026-12-08
# Copyright © 2026 Ritesh Rana. All rights reserved.
# SPDX-License-Identifier: AGPL-3.0-or-later

# Builds only the API server. The website ships separately as static files.
FROM rust:1.100.1-slim AS build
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

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /api /usr/local/bin/whatsmyip-api
ENV BIND_ADDR=0.0.0.0:8090 GEOIP_DIR=/data/geoip OUI_PATH=/data/oui.csv
EXPOSE 8090
USER nonroot
ENTRYPOINT ["/usr/local/bin/whatsmyip-api"]
