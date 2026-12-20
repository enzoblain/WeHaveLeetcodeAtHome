# Image that compiles and runs a Rust answer for `whlah test`.
# Built by the CLI from this file (no build context); the base image is pinned
# by digest, so every machine runs the same rustc. Nothing else is installed:
# the harness only needs the standard library, and the image's gcc links.
FROM rust:1.92-slim-bookworm@sha256:f1f73538ebe623fd3673a35aff3df358ae1084c64c55646516e5b17b321b6c9b

# Nobody in the container needs root; the CLI also passes --user.
WORKDIR /work
