# Independent first-party service; build context is repository root, runtime contains no Python or commerce server.
FROM rust:1.96-bookworm AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock LICENSE move-tables.json ./
COPY .cargo/ .cargo/
COPY .sqlx/ .sqlx/
COPY src ./src
COPY crates/ crates/
COPY migrations/ migrations/
COPY profiles/ profiles/
COPY templates/ templates/
COPY contracts/browser-reads.json contracts/browser-reads.json
COPY contracts/http/v1.openapi.json contracts/http/v1.openapi.json
COPY tools/ tools/
COPY sdks/rust/ sdks/rust/
COPY components/ components/
COPY extensions ./extensions
COPY fixtures ./fixtures
COPY reference/app-manifests ./reference/app-manifests
RUN cargo build --locked --release --bin edi-gateway
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=build /build/target/release/edi-gateway /usr/local/bin/edi-gateway
USER 65532:65532
EXPOSE 8798
ENTRYPOINT ["/usr/local/bin/edi-gateway"]
