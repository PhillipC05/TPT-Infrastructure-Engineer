# Rust backend (backend-rs). Build context: this directory.
FROM rust:1-slim-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends curl ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/tpt-backend /usr/local/bin/tpt-backend

RUN useradd --system --uid 10001 app \
    && mkdir -p /app/uploads \
    && chown app /app/uploads
WORKDIR /app
USER app

ENV BIND_ADDRESS=0.0.0.0:8000 \
    STORAGE_LOCAL_PATH=/app/uploads
EXPOSE 8000

HEALTHCHECK --interval=30s --timeout=10s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8000/health || exit 1

CMD ["tpt-backend"]
