#!/bin/sh
# Builds the Haskell answer with the harness for `whlah test`: `sh build.sh <src> <out>`
# compiles the answer in <src> (`NNNN-slug.hs`, module `Solution`, the only file
# not named `Whlah*`) with the harness files next to it into <out>/harness. <src>
# may be read-only: the objects go to <out>/obj.
set -eu
src=$1
out=$2
answer=
for f in "$src"/*.hs; do
    case $(basename "$f") in
        Whlah*) ;;
        *) answer=$(basename "$f") ;;
    esac
done
[ -n "$answer" ] || { echo "no answer file in $src" >&2; exit 1; }
cd "$src"
# Relative paths keep the answer's own file name in the compiler's messages.
# Warnings are silenced, as LeetCode shows none; -T lets the harness read the
# RTS statistics it measures memory with.
exec ghc -O2 -w -v0 "-with-rtsopts=-T" -outputdir "$out/obj" -o "$out/harness" \
    WhlahMain.hs WhlahRuntime.hs WhlahTypes.hs "$answer"
