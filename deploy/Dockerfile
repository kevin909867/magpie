# syntax=docker/dockerfile:1.7
FROM rust:1-bookworm AS builder
WORKDIR /src

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY static ./static
COPY migrations ./migrations

RUN cargo build --release --locked -p magpie-cli

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 10001 --create-home --shell /usr/sbin/nologin magpie

WORKDIR /app
COPY --from=builder /src/target/release/magpie /usr/local/bin/magpie
COPY static ./static
COPY migrations ./migrations

RUN mkdir -p /data && chown -R 10001:10001 /data /app

USER 10001
ENV MAGPIE_BIND=0.0.0.0:80 \
    MAGPIE_DATA=/data \
    MAGPIE_STATIC=/app/static \
    RUST_LOG=info

EXPOSE 80
VOLUME ["/data"]

HEALTHCHECK --interval=30s --timeout=3s --start-period=10s --retries=3 \
    CMD ["/bin/sh", "-c", "timeout 2 sh -c '</dev/tcp/127.0.0.1/80' || exit 1"]

ENTRYPOINT ["magpie"]
CMD ["serve"]
