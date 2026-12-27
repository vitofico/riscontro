# syntax=docker/dockerfile:1
FROM rust:1.96-bookworm AS deps
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && cargo build --locked --release && rm -r src
FROM deps AS backend
COPY src src
COPY fixtures fixtures
COPY sources.json .
ARG RISCONTRO_REVISION=development
RUN touch src/main.rs && cargo build --locked --release && strip target/release/riscontro

# Web assets are platform independent. Run esbuild on the builder CPU.
FROM --platform=$BUILDPLATFORM node:24-bookworm-slim AS frontend
WORKDIR /app
COPY web/package*.json ./
RUN npm ci
COPY web/ .
ARG RISCONTRO_REVISION=development
RUN npm run build && echo "$RISCONTRO_REVISION" >dist/revision.txt

# The optional translation sidecar uses this same verified image. Models
# are installed by the sidecar only, never redistributed in the image.
FROM python:3.12-slim-bookworm
COPY translation/requirements.txt /tmp/translation-requirements.txt
RUN apt-get update && apt-get install -y --no-install-recommends libgomp1 && rm -rf /var/lib/apt/lists/* && \
    pip install --no-cache-dir --only-binary=:all: -r /tmp/translation-requirements.txt && \
    python -c "import ctranslate2, sentencepiece"
COPY translation/ /app/translation/
LABEL org.opencontainers.image.source="https://github.com/vitofico/riscontro" org.opencontainers.image.licenses="AGPL-3.0-only"
WORKDIR /app
COPY --from=backend /app/target/release/riscontro /usr/local/bin/
COPY --from=frontend /app/dist web/dist
USER 65532:65532
ENV BIND=0.0.0.0:3917 RISCONTRO_MODE=live
EXPOSE 3917
ENTRYPOINT ["/usr/local/bin/riscontro"]
