FROM rust:1.100-bookworm@sha256:49b7b30d7c9511319995d1d5f6ad7a1859588064d6d8cb67dac487c548d71d86 AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY api ./api
COPY migrations ./migrations
COPY .sqlx ./.sqlx
ENV SQLX_OFFLINE=true
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/build/target \
    cargo build --locked --release -p iam-cli && cp target/release/api-server /api-server

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 iam && useradd --uid 10001 --gid iam --no-create-home iam
COPY --from=builder /api-server /usr/local/bin/api-server
WORKDIR /app
COPY configs/default.toml configs/development.toml ./configs/
USER 10001:10001
EXPOSE 8080
HEALTHCHECK --interval=5s --timeout=2s --start-period=5s --retries=5 \
    CMD curl --fail --silent "http://127.0.0.1:${APP_SERVER__PORT:-8080}/health/ready" || exit 1
ENTRYPOINT ["/usr/local/bin/api-server"]
CMD ["serve"]
