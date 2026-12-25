# Self-hosted Rust service; credentials are supplied at runtime, never copied from .env.
FROM node:22-bookworm-slim AS frontend
WORKDIR /build/frontend
COPY LICENSE /build/LICENSE
COPY frontend/package*.json ./
RUN npm ci
COPY frontend/ ./
COPY extensions/sdk/ /build/extensions/sdk/
COPY extensions/apps/ /build/extensions/apps/
COPY components/ /build/components/
COPY fixtures/ /build/fixtures/
COPY sdks/headless/ /build/sdks/headless/
RUN npm run build
FROM rust:1.96-bookworm AS rust
WORKDIR /build
COPY Cargo.toml Cargo.lock LICENSE move-tables.json ./
# Checked query macros compile from the committed query cache, offline.
COPY .cargo/ .cargo/
COPY .sqlx/ .sqlx/
COPY src/ src/
COPY crates/ crates/
COPY migrations/ migrations/
COPY profiles/ profiles/
COPY tools/ tools/
COPY sdks/rust/ sdks/rust/
COPY frontend/src/kit/catalog/catalog.json frontend/src/kit/catalog/catalog.json
COPY templates/ templates/
COPY components/ components/
COPY extensions/ extensions/
COPY fixtures/ fixtures/
COPY contracts/browser-reads.json contracts/browser-reads.json
COPY contracts/http/v1.openapi.json contracts/http/v1.openapi.json
COPY reference/app-manifests/ reference/app-manifests/
# Non-secret source commit reported by /health; Northflank supplies NF_GIT_SHA, other builds may pass it.
ARG NF_GIT_SHA=
ARG VEYNDO_BUILD_COMMIT=${NF_GIT_SHA}
ENV VEYNDO_BUILD_COMMIT=${VEYNDO_BUILD_COMMIT}
# One unit gives the smallest server and compiles its last crate on a single core; a builder with a time limit passes more.
ARG CODEGEN_UNITS=1
# Only the finished server stays in the layer: saving the gigabytes of the target folder can take longer than a builder allows.
RUN CARGO_PROFILE_RELEASE_CODEGEN_UNITS=${CODEGEN_UNITS} cargo build --release --locked --bin veyndo && mv target/release/veyndo /usr/local/bin/veyndo && rm -rf target
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/* && useradd -u 10001 -m commerce
WORKDIR /app
COPY --from=rust /usr/local/bin/veyndo /app/veyndo
COPY --from=frontend /build/frontend/dist /app/frontend/dist
COPY frontend/public /app/frontend/public
COPY LICENSE THIRD_PARTY.md /app/
COPY fixtures/licenses/ deploy/notices/THIRD_PARTY_NOTICES.txt /app/licenses/
# The interface is delivered to browsers, so its notices are readable there too.
COPY deploy/notices/THIRD_PARTY_NOTICES.txt /app/frontend/dist/licenses/
COPY --from=rust /usr/local/rustup/toolchains/*/share/doc/rust/COPYRIGHT-library.html /app/licenses/rust-standard-library.html
ENV BIND_ADDR=0.0.0.0:8787
USER commerce
EXPOSE 8787
HEALTHCHECK --interval=15s --timeout=3s CMD curl -fsS http://127.0.0.1:8787/health || exit 1
CMD ["/app/veyndo"]
