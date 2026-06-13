# Single-image build: compile the React SPA and the Rust backend, then ship one
# runtime image where the backend serves the static SPA *and* the API/WebSocket
# (single origin). Build context is the repo root.

# ---- Frontend build ----
FROM node:22-alpine AS frontend
WORKDIR /app/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build   # → /app/frontend/dist

# ---- Backend build ----
FROM rust:1-slim-bookworm AS backend
WORKDIR /app
# Cache dependencies: build a dummy crate from the manifests first.
COPY backend/Cargo.toml backend/Cargo.lock ./
RUN mkdir src \
    && echo "fn main() {}" > src/main.rs \
    && cargo build --release \
    && rm -rf src
COPY backend/src ./src
RUN touch src/main.rs && cargo build --release   # → /app/target/release/numbers-backend

# ---- Runtime ----
FROM debian:bookworm-slim AS runtime
WORKDIR /app
COPY --from=backend /app/target/release/numbers-backend /usr/local/bin/numbers-backend
COPY --from=frontend /app/frontend/dist /app/static

ENV PORT=8080
ENV STATIC_DIR=/app/static
ENV RUST_LOG=info
EXPOSE 8080
CMD ["numbers-backend"]
