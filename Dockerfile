# syntax=docker/dockerfile:1
FROM rust:1.96-bookworm AS deps
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && cargo build --locked --release && rm -r src
FROM deps AS backend
COPY src src
COPY fixtures fixtures
COPY sources.json .
RUN touch src/main.rs && cargo build --locked --release && strip target/release/riscontro

# Web assets are platform independent. Run esbuild on the builder CPU.
FROM --platform=$BUILDPLATFORM node:24-bookworm-slim AS frontend
WORKDIR /app
COPY web/package*.json ./
RUN npm ci
COPY web/ .
RUN npm run build

FROM debian:bookworm-slim
LABEL org.opencontainers.image.source="https://github.com/vitofico/riscontro" org.opencontainers.image.licenses="AGPL-3.0-only"
WORKDIR /app
COPY --from=backend /app/target/release/riscontro /usr/local/bin/
COPY --from=frontend /app/dist web/dist
USER 65532:65532
ENV BIND=0.0.0.0:3917 RISCONTRO_MODE=live
EXPOSE 3917
ENTRYPOINT ["/usr/local/bin/riscontro"]
