#!/bin/sh
# Builds the OCaml answer with the harness for `whlah test`: `sh build.sh <src> <out>`
# compiles the answer in <src> (`NNNN-slug.ml`, the only file not named `whlah_*`)
# with the harness files next to it into <out>/harness. <src> may be read-only:
# the objects go to <out>/obj.
set -eu
src=$1
out=$2
obj=$out/obj
rm -rf "$obj"
mkdir -p "$obj"
answer=
for f in "$src"/*.ml; do
    case $(basename "$f") in
        whlah_*) ;;
        *) answer=$f ;;
    esac
done
[ -n "$answer" ] || { echo "no answer file in $src" >&2; exit 1; }
cp "$src/whlah_types.ml" "$src/whlah_runtime.ml" "$src/whlah_main.ml" "$obj/"
# The answer becomes module Whlah_answer; the line directive keeps its own file
# name and line numbers in the compiler's messages.
{
    printf '# 1 "%s"\n' "$(basename "$answer")"
    cat "$answer"
} >"$obj/whlah_answer.ml"
cd "$obj"
# ocamlfind and flambda's -O3 when they are there (the image has both), else
# the plain compiler. Warnings are silenced, as LeetCode shows none.
if command -v ocamlfind >/dev/null 2>&1 && ocamlfind ocamlopt -config | grep -q '^flambda: true'; then
    set -- ocamlfind ocamlopt -package unix -O3
    link=-linkpkg
else
    set -- ocamlopt -I +unix
    link=unix.cmxa
fi
"$@" -w -a -c whlah_types.ml
"$@" -w -a -open Whlah_types -c whlah_answer.ml
"$@" -w -a -c whlah_runtime.ml
"$@" -w -a -c whlah_main.ml
"$@" -w -a $link whlah_types.cmx whlah_answer.cmx whlah_runtime.cmx whlah_main.cmx -o "$out/harness"
