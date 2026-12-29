# syntax=docker/dockerfile:1
FROM rust:1.100-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d AS deps
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && cargo build --locked --release && rm -r src
FROM deps AS backend
COPY src src
COPY fixtures fixtures
COPY sources.json .
ARG RISCONTRO_REVISION=development
RUN touch src/main.rs && cargo rustc --locked --release --bin riscontro -- -C strip=none -C debuginfo=1 && \
    cd target/release && mkdir /symbols && \
    objcopy --only-keep-debug riscontro /symbols/riscontro.debug && \
    strip riscontro && objcopy --add-gnu-debuglink=/symbols/riscontro.debug riscontro && \
    sha256sum riscontro >/symbols/binary.sha256 && \
    # The first instruction of optimized main may belong to inlined std code.
    readelf --debug-dump=decodedline /symbols/riscontro.debug | \
    awk '$1 == "main.rs" && $2 > 0 && $3 ~ /^0x/ {print $3}' | \
    addr2line -e /symbols/riscontro.debug | \
    grep -m1 -E '(^|/)src/main\.rs:[1-9]' > /symbols/probe.txt

FROM scratch AS symbols
COPY --from=backend /symbols/ /

# Web assets are platform independent. Run the bundler on the builder CPU.
FROM --platform=$BUILDPLATFORM node:26-bookworm-slim@sha256:91800df00693b328158b9ed5ed77eb28d63afdba500fed37789eed57dc17e214 AS frontend
WORKDIR /app
COPY web/package*.json ./
RUN npm ci
COPY web/ .
ARG RISCONTRO_REVISION=development
RUN npm run build && echo "$RISCONTRO_REVISION" >dist/revision.txt

# The optional translation sidecar uses this same verified image. Models
# are installed by the sidecar only, never redistributed in the image.
FROM python:3.12-slim-bookworm@sha256:632b142d1919e68b62ff253ce73cec78dc0ea7ae7809f096f50e36311ac3d0b2 AS server
LABEL org.opencontainers.image.source="https://github.com/vitofico/riscontro" org.opencontainers.image.licenses="AGPL-3.0-only"
WORKDIR /app
COPY --from=backend /app/target/release/riscontro /usr/local/bin/
COPY --from=frontend /app/dist web/dist
USER 65532:65532
ENV BIND=0.0.0.0:3917 RISCONTRO_MODE=live
EXPOSE 3917
ENTRYPOINT ["/usr/local/bin/riscontro"]

FROM server AS runtime
USER root
COPY translation/requirements.txt /tmp/translation-requirements.txt
RUN apt-get update && apt-get install -y --no-install-recommends libgomp1 && rm -rf /var/lib/apt/lists/* && \
    pip install --no-cache-dir --only-binary=:all: -r /tmp/translation-requirements.txt && \
    python -c "import ctranslate2, sentencepiece" && \
    # A new volume mounted here takes this owner.
    install -d -o 65532 -g 65532 /models
COPY translation/ /app/translation/
USER 65532:65532
