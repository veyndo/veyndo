# Independent Rust migration service. Build context: repository root; no interpreter or commerce server in runtime.
FROM rust:1.96-bookworm AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock LICENSE ./
COPY .cargo/ .cargo/
COPY .sqlx/ .sqlx/
COPY src ./src
COPY crates/ crates/
COPY migrations/ migrations/
COPY tools/ tools/
COPY sdks/rust/ sdks/rust/
COPY components/ components/
COPY extensions ./extensions
COPY fixtures ./fixtures
COPY reference/app-manifests ./reference/app-manifests
RUN cargo build --locked --release --package veyndo-migration --bin migration-assistant
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=build /build/target/release/migration-assistant /usr/local/bin/migration-assistant
COPY LICENSE THIRD_PARTY.md /app/
COPY fixtures/licenses/ deploy/notices/THIRD_PARTY_NOTICES.txt /app/licenses/
COPY --from=build /usr/local/rustup/toolchains/*/share/doc/rust/COPYRIGHT-library.html /app/licenses/rust-standard-library.html
USER 65532:65532
ENV MIGRATION_BIND=0.0.0.0:8809
EXPOSE 8809
ENTRYPOINT ["/usr/local/bin/migration-assistant", "serve"]
