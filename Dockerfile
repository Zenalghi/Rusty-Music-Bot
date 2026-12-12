# syntax=docker/dockerfile:1

# ==========================================
# Stage 1: Builder (Multi-arch Rust release)
# ==========================================
FROM rust:1-bookworm AS builder

RUN apt-get update && apt-get install -y --no-install-recommends \
    cmake \
    pkg-config \
    libopus-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /usr/src/rdm-bot

# Cache dependency compilation separately from application source
COPY Cargo.toml Cargo.lock* ./
RUN mkdir -p src && echo "fn main() {}" > src/main.rs
RUN cargo build --release && rm -rf src

# Build the real application binary
COPY src ./src
RUN touch src/main.rs && cargo build --release

# ==========================================
# Stage 2: Minimal Runtime Image
# ==========================================
FROM debian:bookworm-slim AS runtime

ARG TARGETARCH

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    ffmpeg \
    libopus0 \
    python3 \
    && rm -rf /var/lib/apt/lists/*

# Install latest yt-dlp binary matching TARGETARCH (amd64 / arm64)
RUN set -eux; \
    case "${TARGETARCH}" in \
      amd64) YTDLP_BIN="yt-dlp_linux" ;; \
      arm64) YTDLP_BIN="yt-dlp_linux_aarch64" ;; \
      *) YTDLP_BIN="yt-dlp" ;; \
    esac; \
    curl -fSL "https://github.com/yt-dlp/yt-dlp/releases/latest/download/${YTDLP_BIN}" -o /usr/local/bin/yt-dlp; \
    chmod a+rx /usr/local/bin/yt-dlp

RUN useradd --create-home --shell /bin/bash botuser
WORKDIR /app

COPY --from=builder /usr/src/rdm-bot/target/release/rdm-bot /usr/local/bin/rdm-bot

RUN mkdir -p /app/data /app/cache /app/logs && chown -R botuser:botuser /app
USER botuser

ENV DATABASE_PATH=/app/data/bot.db \
    CACHE_DIR=/app/cache \
    LOG_DIR=/app/logs \
    HEALTH_PORT=8080

EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD curl -fsS http://127.0.0.1:${HEALTH_PORT}/health || exit 1

ENTRYPOINT ["/usr/local/bin/rdm-bot"]
