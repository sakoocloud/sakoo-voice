# syntax=docker/dockerfile:1
FROM --platform=$BUILDPLATFORM rust:1.96-alpine AS build
ARG TARGETARCH
WORKDIR /src
RUN case "$TARGETARCH" in amd64) echo x86_64 ;; arm64) echo aarch64 ;; esac > /arch && rustup target add "$(cat /arch)-unknown-linux-musl"
COPY . .
RUN cargo test --locked --release
RUN CARGO_ENCODED_RUSTFLAGS="-Clinker=rust-lld" cargo build --locked --release --target "$(cat /arch)-unknown-linux-musl" \
  && cp "target/$(cat /arch)-unknown-linux-musl/release/sakoo-voice" /sakoo-voice

FROM --platform=$BUILDPLATFORM alpine:3.24 AS models
ARG FROM_URL=https://raw.githubusercontent.com/dkaraush/tinyasr/8bdecc4d2bdd3eb53f3c7961372f8b102ea86dd0/models
WORKDIR /models
ADD --checksum=sha256:aaec798b1752cac92070a21f76ade1eb5773d118990345006f92891978a81514 $FROM_URL/fa.tzf.gz ./
ADD --checksum=sha256:5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53 $FROM_URL/en-ru-uk.tzf.gz ./
ADD --checksum=sha256:3c5a84e8ef21c8245f07a9fe1f3ea2c0bf1366b2a2db7ecc26668d491ecf8e79 $FROM_URL/tinylid.bin.gz ./
ADD --checksum=sha256:4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13 $FROM_URL/silero_vad.onnx.gz ./
RUN gunzip ./*.gz && chmod 0444 ./*

FROM alpine:3.24
RUN apk add --no-cache ffmpeg
COPY --from=models /models /models
COPY --from=build /sakoo-voice /usr/local/bin/sakoo-voice
COPY LICENSE /usr/share/licenses/sakoo-voice/LICENSE
USER 1000:1000
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/sakoo-voice"]
