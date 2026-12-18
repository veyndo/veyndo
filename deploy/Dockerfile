# Self-hosted Rust service; credentials are supplied at runtime, never copied from .env.
FROM node:22-bookworm-slim AS frontend
WORKDIR /build/frontend
COPY LICENSE /build/LICENSE
COPY sdks/ui-headless/ /build/sdks/ui-headless/
COPY sdks/ui-patterns/ /build/sdks/ui-patterns/
COPY sdks/typescript/src/ /build/sdks/typescript/src/
COPY frontend/package*.json ./
RUN npm ci
COPY frontend/ ./
COPY extensions/sdk/ /build/extensions/sdk/
COPY extensions/apps/ /build/extensions/apps/
COPY components/ /build/components/
COPY fixtures/ /build/fixtures/
RUN npm run build
FROM rust:1.96-bookworm AS rust
WORKDIR /build
COPY Cargo.toml Cargo.lock LICENSE ./
# Checked query macros compile from the committed query cache, offline.
COPY .cargo/ .cargo/
COPY .sqlx/ .sqlx/
COPY src/ src/
COPY crates/ crates/
COPY tools/ tools/
COPY sdks/rust/ sdks/rust/
COPY frontend/src/kit/catalog/catalog.json frontend/src/kit/catalog/catalog.json
COPY templates/ templates/
COPY components/ components/
COPY extensions/ extensions/
COPY fixtures/ fixtures/
COPY contracts/browser-reads.json contracts/browser-reads.json
COPY reference/app-manifests/ reference/app-manifests/
# Non-secret source commit reported by /health; Northflank supplies NF_GIT_SHA, other builds may pass it.
ARG NF_GIT_SHA=
ARG VEYNDO_BUILD_COMMIT=${NF_GIT_SHA}
ENV VEYNDO_BUILD_COMMIT=${VEYNDO_BUILD_COMMIT}
RUN cargo build --release --locked --bin veyndo
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/* && useradd -u 10001 -m commerce
WORKDIR /app
COPY --from=rust /build/target/release/veyndo /app/veyndo
COPY --from=frontend /build/frontend/dist /app/frontend/dist
COPY frontend/public /app/frontend/public
COPY LICENSE THIRD_PARTY.md /app/
COPY fixtures/licenses/ /app/licenses/
ENV BIND_ADDR=0.0.0.0:8787
USER commerce
EXPOSE 8787
HEALTHCHECK --interval=15s --timeout=3s CMD curl -fsS http://127.0.0.1:8787/health || exit 1
CMD ["/app/veyndo"]
