# syntax=docker/dockerfile:1.21@sha256:27f9262d43452075f3c410287a2c43f5ef1bf7ec2bb06e8c9eeb1b8d453087bc
# Build from the repository root. See README.md.

FROM rust:1.100.1-alpine@sha256:68c96a48cf7f805dc474b7f73379b03b79753d9894bf35d2fbdfa5c59b06e8b0 AS build
# An optional trust bundle supports a corporate TLS proxy during the build.
RUN --mount=type=secret,id=build_ca,target=/tmp/build-ca.pem \
    if [ -s /tmp/build-ca.pem ]; then export SSL_CERT_FILE=/tmp/build-ca.pem; fi \
    && apk add --no-cache build-base ca-certificates
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY apps/api/ apps/api/
COPY packages/ packages/
RUN --mount=type=secret,id=build_ca,target=/tmp/build-ca.pem \
    --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    if [ -s /tmp/build-ca.pem ]; then export CARGO_HTTP_SSL_CAINFO=/tmp/build-ca.pem CARGO_HTTP_PROXY_CAINFO=/tmp/build-ca.pem; fi \
    && target="$(rustc -vV | sed -n 's/^host: //p')" \
    && RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --locked \
        --target "$target" -p rolodex-api \
    && cp "target/$target/release/rolodex-api" /server \
    && readelf -l -d /server > /server.elf \
    && ! grep -Eq 'INTERP|NEEDED' /server.elf

FROM scratch
COPY --from=build --chmod=0555 /server /server
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt

USER 10001:10001
ENV BIND=0.0.0.0:3000
EXPOSE 3000
ENTRYPOINT ["/server"]
