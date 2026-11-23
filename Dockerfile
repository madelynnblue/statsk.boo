FROM rust:1.95-slim-bookworm AS builder

WORKDIR /app

# Build dependencies in an isolated layer so they are only re-compiled when
# Cargo.toml or Cargo.lock change, not on every source edit.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src && \
    printf 'pub fn _stub(){}' > src/lib.rs && \
    printf 'fn main(){}' > src/main.rs && \
    SQLX_OFFLINE=true cargo build --release --locked && \
    rm -rf src \
           target/release/.fingerprint/statskboo-* \
           target/release/deps/libstatskboo-* \
           target/release/statskboo

# Copy application source. Migrations, templates, and favicon assets are embedded
# at compile time by sqlx::migrate!, include_str!, and include_bytes!, so they must
# be present during the build.
COPY src ./src
COPY migrations ./migrations
COPY templates ./templates
COPY assets ./assets
COPY .sqlx ./.sqlx

ENV SQLX_OFFLINE=true
RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/statskboo /usr/local/bin/statskboo

EXPOSE 8080
# Use an entrypoint (not CMD) so `docker compose run --rm statskboo rekey-cache ...`
# passes `rekey-cache` to the binary instead of trying to exec it directly.
ENTRYPOINT ["statskboo"]
