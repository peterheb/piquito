#!/bin/sh
# Copy libpiquito's sources (the C engine and its NPU and GPU encoders,
# no CLI, no tools) into vendor/piquito, with models.json, the catalog of model files
# that build.rs makes the app's editions from, and tests/editions.tsv, what
# each known device runs, which the app's tests hold editions.rs to, with
# tests/editions-rules.json and .tsv, the made-up catalog that holds the
# rules for preview and too-new editions, tests/best.tsv, best-rules.tsv
# and bolts.tsv, the recommendation and each model's speed on each kind of
# device, tests/hybrid.tsv, the bolts a list shows for a speed beside its
# fastest, and tools/qnn/check.wav, the
# clip an NPU's graph is checked with. Record which commit they came
# from. The app builds from this copy alone; run this
# again to take a newer libpiquito.
#
#   scripts/vendor-piquito.sh [LIBPIQUITO_CHECKOUT [DEST]]
#
# The checkout defaults to ../libpiquito, then ../piquito; DEST to
# vendor/piquito.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
src=${1:-}
if [ -z "$src" ]; then
  for d in "$here/../libpiquito" "$here/../piquito"; do
    [ -f "$d/core/piquito.h" ] && src=$d && break
  done
fi
[ -n "$src" ] && [ -f "$src/core/piquito.h" ] || { echo "no libpiquito checkout found; pass its path" >&2; exit 1; }
src=$(cd "$src" && pwd)
dst="$here/${2:-vendor/piquito}"
rm -rf "$dst"
mkdir -p "$dst/core" "$dst/backend" "$dst/npu" "$dst/gpu" "$dst/tests"
cp "$src"/core/*.c "$src"/core/*.h "$dst/core/"
# piquito-c's own, not the library's: its command line, and its reading of
# models.json (the app's is editions.rs)
rm -f "$dst/core/cli.c" "$dst/core/catalog.c" "$dst/core/editions.c" "$dst/core/editions.h"
# the encoders on the Neural Engine (ane.m, through Core ML) and on a
# Snapdragon's NPU (qnn.c, through QNN), which build.rs compiles only where
# each runs
cp "$src"/npu/*.h "$src"/npu/*.c "$src"/npu/*.m "$dst/npu/"
# the encoders on a GPU through CUDA (cu_*.c, with their kernels compiled
# into kernels_ptx.h) and Vulkan (vk_*.c, with their shaders compiled into
# shaders_spv.h), which build.rs compiles for Linux and Windows, and Metal
# (mtl_*.m, with their shaders' source in kernels_mtl.h, which the Mac
# compiles when it first opens its GPU), for the Mac; gpu.c, what core/
# calls, is in every build and says "no GPU" in the others
cp "$src"/gpu/*.h "$src"/gpu/*.c "$src"/gpu/*.m "$dst/gpu/"
cp "$src/backend/kernels.h" "$src/backend/kernels.c" "$dst/backend/"
for b in "$src"/backend/*/; do
  name=$(basename "$b")
  mkdir -p "$dst/backend/$name"
  cp "$b"*.c "$dst/backend/$name/"
done
cp "$src/models.json" "$dst/models.json"
cp "$src/tests/editions.tsv" "$src/tests/editions-rules.json" "$src/tests/editions-rules.tsv" \
  "$src/tests/best.tsv" "$src/tests/best-rules.tsv" "$src/tests/bolts.tsv" "$src/tests/hybrid.tsv" "$dst/tests/"
cp "$src/LICENSE" "$dst/LICENSE"
# check.wav, the clip another chip of a graph's Hexagon is checked with
# before the graph's first run there (src-tauri/src/npucheck.rs)
mkdir -p "$dst/tools/qnn"
cp "$src/tools/qnn/check.wav" "$dst/tools/qnn/check.wav"
commit=$(git -C "$src" rev-parse --short HEAD 2>/dev/null || echo unknown)
dirty=$(git -C "$src" status --porcelain -- core backend npu gpu models.json tests/editions.tsv tests/editions-rules.json tests/editions-rules.tsv tests/best.tsv tests/best-rules.tsv tests/bolts.tsv tests/hybrid.tsv 2>/dev/null | head -1)
printf 'libpiquito %s%s, copied %s from %s\n' "$commit" "${dirty:+ (with uncommitted changes)}" "$(date -u +%Y-%m-%d)" "$src" > "$dst/VENDORED"
echo "vendored libpiquito $commit into ${2:-vendor/piquito}"
