# syntax=docker/dockerfile:1

FROM rust:1.97-bookworm AS builder

RUN apt-get update \
    && apt-get install -y --no-install-recommends clang lld pkg-config libssl-dev \
    && rm -rf /var/lib/apt/lists/*

RUN rustup target add wasm32-unknown-unknown

# Must match the wasm-bindgen version resolved in Cargo.lock.
ARG WASM_BINDGEN_VERSION=0.2.108
RUN cargo install wasm-bindgen-cli --version "${WASM_BINDGEN_VERSION}" --locked

WORKDIR /src
COPY . .

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --bin backend \
    && cargo build --release -p frontend --lib --target wasm32-unknown-unknown --features hydrate \
    && mkdir -p target/site/pkg \
    && wasm-bindgen \
        --target web \
        --no-typescript \
        --out-dir target/site/pkg \
        --out-name fastsales \
        target/wasm32-unknown-unknown/release/frontend.wasm \
    && cp frontend/style/main.css target/site/pkg/fastsales.css \
    && cp -r frontend/assets/. target/site/ \
    && mkdir -p /out \
    && cp target/release/backend /out/backend \
    && cp -r target/site /out/site \
    && strip /out/backend

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 app \
    && useradd --uid 10001 --gid app --create-home app \
    && mkdir -p /app/uploads \
    && chown -R app:app /app

WORKDIR /app

COPY --from=builder --chown=app:app /out/backend /app/backend
COPY --from=builder --chown=app:app /out/site /app/target/site
# Read at runtime to resolve the Leptos site root and package names.
COPY --chown=app:app Cargo.toml /app/Cargo.toml

USER app

ENV FASTSALES_HOST=0.0.0.0 \
    FASTSALES_PORT=3000 \
    DATABASE_URL=postgres://fastsales:fastsales@localhost:5432/fastsales \
    LEPTOS_ENV=PROD \
    SEED_DATA=true

EXPOSE 3000

HEALTHCHECK --interval=10s --timeout=3s --start-period=15s --retries=5 \
    CMD curl -fsS "http://127.0.0.1:${FASTSALES_PORT}/api-doc/openapi.json" >/dev/null || exit 1

CMD ["/app/backend"]
