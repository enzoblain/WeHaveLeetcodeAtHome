# Image that compiles and runs an OCaml answer for `whlah test`.
# Built by the CLI from this file (no build context); the base image is pinned
# by digest, so every machine runs the same compiler (OCaml 5.3 with flambda).
# ocamlfind is pinned too; it is the only package installed, and the harness
# needs nothing but the standard library and `unix`.
FROM ocaml/opam:debian-12-ocaml-5.3-flambda@sha256:98aa57683b3ec7918b2c3405d75e2791a34aed7ee15116b7248691760addf33b

RUN opam install -y ocamlfind.1.9.8 && chmod 755 /home/opam

# The CLI runs the containers as the user's ids, who must read the opam switch;
# the base image's entry point (`opam exec`) needs an opam root of their own.
ENV PATH=/home/opam/.opam/5.3/bin:/usr/local/bin:/usr/bin:/bin \
    OCAMLFIND_CONF=/home/opam/.opam/5.3/lib/findlib.conf
ENTRYPOINT []
WORKDIR /work
