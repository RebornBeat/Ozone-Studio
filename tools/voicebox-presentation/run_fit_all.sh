#!/usr/bin/env bash
# Y10 + Z3/Z4 (written 2026-11-25, EDITED — not run): held-out = WHOLE test corpora (test-clean + test-other) + hash-split dev speakers; the group gate uses a paired bootstrap interval, per-sex reporting;: the whole fit + gate order as ONE logged, resumable script (docs/VOICE_X1_X14_FINAL_DWELL_AND_EDIT_LEDGER §F + Y-ledger §3). Each step writes its output under ~/ozone-data/voicebox/run_<date>/ and is SKIPPED when its output exists
# (resume). Nothing is installed unless the group gate accepts it. Usage: run_fit_all.sh <train_graph_ids,comma> <heldout_graph_ids,comma> <phones_cache.json> <sexmap.json> <heldout_speakers.json>
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"; TRAIN="$1"; HELD="$2"; CACHE="$3"; SEX="$4"; HELDSPK="$5"
R="$HOME/ozone-data/voicebox/run_$(date +%Y%m%d)"; mkdir -p "$R"; PY=python3; PYV="$HOME/ozone-models/tools-venv/bin/python"; export OZONE_EXCLUDE_SPEAKERS="$HELDSPK"
IDS="${TRAIN//,/ }"
step() { local out="$1"; shift; if [ -s "$out" ]; then echo "[skip] $out"; else echo "[run ] $*"; "$@" || { echo "[FAIL] $*"; return 1; }; fi; }
step "$R/sanity.json"       $PY "$HERE/sanity_check_measures.py" "$CACHE" "$SEX" "$R/sanity.json" $IDS || { echo "sanity check failed — fitting blocked (see $R/sanity.json)"; exit 3; }
step "$R/cells.done"        bash -c "$PY $HERE/build_context_cells.py $CACHE $SEX $R/cells $IDS && touch $R/cells.done"
step "$R/thin_cells.json"   $PY "$HERE/thin_cells_report.py" "$R/cells" "$R/thin_cells.json"
step "$R/duration.json"     $PY "$HERE/fit_duration_rules.py" "$CACHE" "$R/duration.json" $IDS
step "$R/formants.json"     $PY "$HERE/fit_phone_acoustics.py" "$CACHE" "$R/formants.json" $IDS
step "$R/trajectories.json" $PY "$HERE/fit_trajectories.py" "$CACHE" "$R/trajectories.json" $IDS
step "$R/consonants.json"   $PY "$HERE/fit_consonants.py" "$CACHE" "$R/consonants.json" $IDS
step "$R/source.json"       $PY "$HERE/fit_source.py" "$CACHE" "$R/source.json" $IDS
step "$R/reductions.json"   $PY "$HERE/fit_reductions.py" "$CACHE" "$R/reductions.json" $IDS
step "$R/variation.json"    $PY "$HERE/fit_variation.py" "$R/variation.json" $IDS
for G in formants consonants transitions f0; do
  T="$R/table_$G.json"; step "$T" $PY "$HERE/assemble_tables.py" "$T" --formants "$R/formants.json" --consonants "$R/consonants.json" --transitions "$R/trajectories.json" --source "$R/source.json" --groups "$G"
  $PY "$HERE/gate_group.py" "$G" "$T" "$HELDSPK" "$HELD" --install || echo "[gate] $G not accepted"
done
# H11/H20: record every gate and the sanity report as graph entities (Run/Record with provenance) and keep the campaign state
for g in "$HOME"/ozone-data/voicebox/gates/*.json; do [ -f "$g" ] && $PY "$HERE/record_run.py" gate "$g" --containers "$TRAIN" --run-name "fit_all_$(date +%Y%m%d)" || true; done
$PY "$HERE/record_run.py" sanity "$R/sanity.json" --containers "$TRAIN" --run-name "fit_all_$(date +%Y%m%d)" || true
echo "done — records in ~/ozone-data/voicebox/gates/ and in the graph (run_record)"
