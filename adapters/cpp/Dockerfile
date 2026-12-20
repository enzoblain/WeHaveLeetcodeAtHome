# Image that compiles and runs a C++ answer for `whlah test`.
# Built by the CLI from this file (no build context); the base image is pinned
# by digest, so every machine runs the same g++ (GCC 14.3). Nothing else is
# installed: the harness only needs the standard library.
FROM gcc:14.3.0-bookworm@sha256:5e927c284bf55a7dc796262e311a0703344f62f41f5621eb56843111b1d37e15

# Nobody in the container needs root; the CLI also passes --user.
WORKDIR /work
