# Multi-stage Dockerfile: build Frontend (Vite+React) + Backend (Rust) -> runtime Debian slim

FROM node:22-alpine AS frontend-builder
WORKDIR /frontend
COPY frontend/package*.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

FROM rust:bookworm AS backend-builder
WORKDIR /build

# Cache dependency compilation
COPY backend/Cargo.toml backend/Cargo.lock* ./
RUN mkdir -p src && echo "fn main() {}" > src/main.rs
RUN cargo build --release && rm -rf src

# Build actual backend
COPY backend/src ./src
COPY backend/migrations ./migrations
RUN touch src/main.rs && cargo build --release

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    ieee-data \
    iproute2 \
    iputils-ping \
    sqlite3 \
    tzdata \
    wireless-tools \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=backend-builder /build/target/release/wifi-monitor-backend /usr/local/bin/wifi-monitor-backend
COPY --from=frontend-builder /frontend/dist /app/frontend/dist
COPY backend/migrations /app/migrations
COPY config /app/config

RUN mkdir -p /app/data/blocklists

ENV SERVER_HOST=0.0.0.0
ENV SERVER_PORT=8090
ENV STATIC_DIR=/app/frontend/dist
ENV CONFIG_DIR=/app/config
ENV DATA_DIR=/app/data

EXPOSE 8090
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD curl -fsS "http://127.0.0.1:${SERVER_PORT:-8090}/api/health" || exit 1

CMD ["wifi-monitor-backend"]
