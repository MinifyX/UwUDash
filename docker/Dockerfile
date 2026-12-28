# syntax=docker/dockerfile:1.7@sha256:a57df69d0ea827fb7266491f2813635de6f17269be881f696fbfdf2d83dda33e
#
# Builds UwUDash from source. Every base image is pinned by the digest of its multi-arch index;
# the tag stays in the line for reading.

# What the web build makes is the same on every platform, so it runs on the builder's own.
FROM --platform=$BUILDPLATFORM node:24-slim@sha256:d6aa754f16b3197301076f047b5def2f02ea1dbbc2ca920407d46d7ec7f87b20 AS web
WORKDIR /web
RUN corepack enable
COPY web/package.json web/pnpm-lock.yaml ./
RUN --mount=type=cache,target=/root/.local/share/pnpm/store CI=1 pnpm install --frozen-lockfile
COPY web/ ./
RUN pnpm build

# Rust also builds on the builder's own platform and cross-compiles for the target: emulated,
# the C parts (ring, SQLite) are slow and gcc tends to crash under qemu.
FROM --platform=$BUILDPLATFORM rust:1-slim-trixie@sha256:24e632c09342c20abf8312cf4f61430a911c01ed3a5e4c02b87292b1c39c5273 AS build
ARG TARGETARCH
RUN case "$TARGETARCH" in \
      amd64) echo x86_64 > /arch ;; arm64) echo aarch64 > /arch ;; *) exit 1 ;; esac \
 && if [ "$(dpkg --print-architecture)" != "$TARGETARCH" ]; then \
      apt-get update \
      && apt-get install -y --no-install-recommends "gcc-$(cat /arch | tr _ -)-linux-gnu" libc6-dev-"$TARGETARCH"-cross \
      && rm -rf /var/lib/apt/lists/*; \
    fi
WORKDIR /src
COPY . .
# The web app is embedded into the binary (build.rs).
COPY --from=web /web/dist /src/web/dist
# The cached target directory can hold artifacts whose sources look unchanged to cargo (context
# mtimes are unreliable on Docker Desktop); touching the sources forces this crate to rebuild.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    arch="$(cat /arch)" && triple="$arch-unknown-linux-gnu" && upper="$(echo "$arch" | tr a-z A-Z)" \
 && rustup target add "$triple" \
 && if [ "$(dpkg --print-architecture)" != "$TARGETARCH" ]; then \
      export "CARGO_TARGET_${upper}_UNKNOWN_LINUX_GNU_LINKER=$arch-linux-gnu-gcc" "CC_${arch}_unknown_linux_gnu=$arch-linux-gnu-gcc"; \
    fi \
 && touch build.rs src/lib.rs src/main.rs \
 && cargo build --release --locked --target "$triple" \
 && cp "target/$triple/release/uwudash" /usr/local/bin/uwudash

# Distroless has no shell to make /data with, so it is made here, owned by the runtime user.
FROM debian:trixie-slim@sha256:a29215f6a35e51e22adffa17f89e9d2ef06214e64a2bad10d765c46aea49f11f AS prep
COPY --from=build /usr/local/bin/uwudash /usr/local/bin/uwudash
RUN chmod 755 /usr/local/bin/uwudash && install -d -o 10001 -g 10001 /data

# glibc, ca-certificates and tzdata, but no shell and no package manager.
FROM gcr.io/distroless/cc-debian13@sha256:4594d59540d1948417f6ca2829ddd9294493a7c68b7528f4dd459de7f203a750
COPY --from=prep /usr/local/bin/uwudash /usr/local/bin/uwudash
COPY --from=prep --chown=10001:10001 /data /data
USER 10001:10001
ENV UWUDASH_DATA=/data UWUDASH_LISTEN=0.0.0.0:8080 HOME=/data
VOLUME /data
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s CMD ["/usr/local/bin/uwudash", "health"]
ENTRYPOINT ["/usr/local/bin/uwudash"]
CMD ["serve"]
