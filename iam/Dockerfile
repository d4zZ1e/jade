FROM rust:1.100-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d AS builder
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

FROM debian:bookworm-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c AS runtime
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
