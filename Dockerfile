# syntax=docker/dockerfile:1

FROM rust:bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/build/target \
    cargo build --release && \
    cargo test --release && \
    cp /build/target/release/maa-web /usr/local/bin/maa-web

FROM debian:bookworm-slim AS maa-sdk
ARG TARGETARCH
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl jq tar gzip && \
    rm -rf /var/lib/apt/lists/*
COPY schema/maa_release.json /opt/maa_release.json
RUN set -eux; \
    ARCH_KEY="x86_64"; \
    if [ "${TARGETARCH}" = "arm64" ]; then ARCH_KEY="aarch64"; fi; \
    URL=$(jq -r ".assets.${ARCH_KEY}" /opt/maa_release.json); \
    mkdir -p /opt/maa; \
    curl -fSL -o /opt/maa.tar.gz "${URL}"; \
    tar -xzf /opt/maa.tar.gz -C /opt/maa; \
    rm -f /opt/maa.tar.gz /opt/maa_release.json

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    adb \
    curl \
    libatomic1 \
    libglib2.0-0 \
    libgomp1 \
    libstdc++6 \
    tini && \
    rm -rf /var/lib/apt/lists/*

COPY --from=maa-sdk /opt/maa /opt/maa
COPY --from=builder /usr/local/bin/maa-web /usr/local/bin/maa-web
COPY web /opt/maa-web/web
COPY schema /opt/maa-web/schema

# Verify all shared library dependencies of native libMaaCore.so are satisfied
RUN LD_LIBRARY_PATH=/opt/maa ldd /opt/maa/libMaaCore.so && \
    ! LD_LIBRARY_PATH=/opt/maa ldd /opt/maa/libMaaCore.so | grep -q "not found"

ENV LD_LIBRARY_PATH=/opt/maa \
    MAA_ROOT=/opt/maa \
    MAA_DATA_DIR=/data \
    MAA_SCHEMA_DIR=/opt/maa-web/schema \
    MAA_WEB_DIR=/opt/maa-web/web \
    MAA_WEB_PORT=8090 \
    RUST_LOG=info

VOLUME ["/data"]
EXPOSE 8090

HEALTHCHECK --interval=15s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8090/api/health || exit 1

ENTRYPOINT ["/usr/bin/tini", "--", "/usr/local/bin/maa-web"]
