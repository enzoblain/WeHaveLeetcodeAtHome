# Image that compiles and runs an Odin answer for `whlah test`.
# Built by the CLI from this file (no build context); the Odin release is the
# one the CI job pins, checked against its SHA-256.
FROM debian:bookworm-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c

ARG TARGETARCH
ARG ODIN_VERSION=dev-2026-09
ARG ODIN_SHA256_AMD64=167c3e1d7056419dad2e04bb3bd98715b7ff286d4c125f3c5a5ee337c6254283
ARG ODIN_SHA256_ARM64=c150c6f2d13668f3a1c4116ef96ea85c1ba1c9ededfd76081cd3c7d4ba92aa91

# clang is the linker Odin calls.
RUN apt-get update \
    && apt-get install -y --no-install-recommends clang ca-certificates curl \
    && arch="${TARGETARCH:-amd64}" \
    && case "$arch" in \
         amd64) sha="$ODIN_SHA256_AMD64" ;; \
         arm64) sha="$ODIN_SHA256_ARM64" ;; \
         *) echo "unsupported architecture: $arch" >&2; exit 1 ;; \
       esac \
    && archive="odin-linux-${arch}-${ODIN_VERSION}.tar.gz" \
    && curl -sSfL -o "/tmp/$archive" "https://github.com/odin-lang/Odin/releases/download/${ODIN_VERSION}/$archive" \
    && echo "$sha  /tmp/$archive" | sha256sum --check --strict \
    && mkdir /opt/odin \
    && tar -xzf "/tmp/$archive" -C /opt/odin --strip-components=1 \
    && rm "/tmp/$archive" \
    && apt-get purge -y curl \
    && apt-get autoremove -y \
    && rm -rf /var/lib/apt/lists/*

ENV PATH="/opt/odin:${PATH}"
# Nobody in the container needs root; the CLI also passes --user.
WORKDIR /work
