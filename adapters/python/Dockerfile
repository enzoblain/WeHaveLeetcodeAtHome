# Image that checks and runs a Python answer for `whlah test`.
# Built by the CLI from this file (no build context); the base image is pinned
# by digest, so every machine runs the same Python. Nothing else is installed:
# the harness only needs the standard library.
FROM python:3.13-slim-bookworm@sha256:e7eb637a371cde6969075753238611dfda78dc9eeea4b5790708ebf4f1addee7

# Nobody in the container needs root; the CLI also passes --user.
WORKDIR /work
