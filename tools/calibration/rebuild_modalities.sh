#!/usr/bin/env bash
# Test and release-build modality pipelines one at a time under the build guard (-j1, memory cap): the crates with uncompiled edits first, then the rest.
# Writes one line per crate to $OUT (default /tmp/ozone-rebuild.txt) and the compiler errors of a failing crate to $OUT.<crate>.err.
#   tools/calibration/rebuild_modalities.sh                 all modality crates
#   tools/calibration/rebuild_modalities.sh proteomics eeg  only these
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"; cd "$ROOT"
OUT="${OUT:-/tmp/ozone-rebuild.txt}"; : > "$OUT"
export CARGO_TARGET_DIR="$ROOT/target/pipelines" OZONE_BUILD_NEED_MB="${OZONE_BUILD_NEED_MB:-2500}" OZONE_BUILD_MAX_MB="${OZONE_BUILD_MAX_MB:-2500}"
FIRST="proteomics eeg BCI chemistry math 3D CAD audio control dna electromagnetic geospatial hyperspectral kinematics radar sonar sound"
if [ "$#" -gt 0 ]; then LIST="$*"; else LIST="$FIRST $(for d in assets/pipelines/modalities/*/; do n=$(basename "$d"); case " $FIRST " in *" $n "*) ;; *) [ -f "$d/Cargo.toml" ] && echo "$n";; esac; done | tr '\n' ' ')"; fi
for c in $LIST; do
  d="assets/pipelines/modalities/$c"; [ -f "$d/Cargo.toml" ] || { echo "$c: no such crate" >> "$OUT"; continue; }
  t=$(tools/build_guarded.sh "$d" test --release --offline 2>&1); tr=$(echo "$t" | grep -E '^test result' | head -1 | cut -c1-90)
  if echo "$t" | grep -qE '^error(\[|:)'; then echo "$t" | grep -E '^error' -A12 | head -60 > "$OUT.$c.err"; echo "$c: TEST BUILD FAILED ($(grep -c '^error' "$OUT.$c.err") errors)" >> "$OUT"; continue; fi
  b=$(tools/build_guarded.sh "$d" build --release --offline 2>&1)
  if echo "$b" | grep -qE '^error(\[|:)'; then echo "$b" | grep -E '^error' -A12 | head -60 > "$OUT.$c.err"; echo "$c: RELEASE BUILD FAILED" >> "$OUT"; continue; fi
  echo "$c: ${tr:-no test line (REFUSED?)} | built" >> "$OUT"
done
echo "ALL DONE" >> "$OUT"
