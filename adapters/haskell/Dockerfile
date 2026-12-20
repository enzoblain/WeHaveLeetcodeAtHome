# Image that compiles and runs a Haskell answer for `whlah test`.
# Built by the CLI from this file (no build context); the base image is pinned
# by digest, so every machine runs the same compiler (GHC 9.10.3). Nothing is
# installed: the harness needs only the packages that ship with GHC.
FROM haskell:9.10.3-slim-bookworm@sha256:61f92129747dfe41ce9d701e7b1ed04cdd82248466abc8757067fe5fab748633

WORKDIR /work
