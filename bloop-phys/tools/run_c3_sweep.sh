#!/usr/bin/env bash
# Phase C3: calibrate every Salamander note against its reference features.
#
# Resumable: skips notes whose calibrated JSON already exists, and feature
# JSONs that are already extracted — safe to Ctrl-C and rerun anytime.
#
# Usage: run_c3_sweep.sh [budget]   (default 3000)
set -euo pipefail
cd "$(dirname "$0")/.."

BUDGET="${1:-3000}"
LAYERS="2 8 14"
WAV_DIR=crates/phys-piano/reference/wav
FEAT_DIR=crates/phys-piano/reference/salamander_features
OUT_DIR=test_output/calib

cargo build --release -p phys-calib -p phys-measure
mkdir -p "$FEAT_DIR" "$OUT_DIR"

# Discover which notes we actually have (Salamander native minor-third grid).
midis=$(ls "$WAV_DIR" | sed -n 's/^midi\([0-9]\{3\}\)_vel.*/\1/p' | sort -u)

echo "== C3 feature extraction =="
for midi in $midis; do
    for layer in $LAYERS; do
        wav="$WAV_DIR/midi${midi}_vel${layer}.wav"
        json="$FEAT_DIR/midi${midi}_vel${layer}.json"
        [[ -f "$wav" ]] || continue
        [[ -f "$json" ]] && continue
        # Top-octave samples can defeat f0 detection (C8 has 1-3 partials
        # under Nyquist); a failed analysis skips the note, not the sweep.
        ./target/release/analyze_wav "$wav" "$((10#$midi))" "$layer" "$json" \
            || echo "  (analysis failed — midi $((10#$midi)) vel$layer will be skipped)"
    done
done

echo
echo "== C3 calibration sweep (budget $BUDGET per note) =="
for midi in $midis; do
    n=$((10#$midi))
    out="$OUT_DIR/midi${midi}_calibrated.json"
    [[ -f "$out" ]] && { echo "=== midi $n already calibrated, skip ==="; continue; }
    # A note is sweepable only with all three feature layers present.
    ok=1
    for layer in $LAYERS; do
        [[ -f "$FEAT_DIR/midi${midi}_vel${layer}.json" ]] || { ok=0; break; }
    done
    [[ $ok == 1 ]] || { echo "=== midi $n missing features, skip ==="; continue; }
    echo "=== midi $n ==="
    ./target/release/calibrate note --midi "$n" --layers 2,8,14 --budget "$BUDGET"
done

echo
echo "Sweep done: $(ls "$OUT_DIR"/*_calibrated.json 2>/dev/null | wc -l) calibrated notes in $OUT_DIR"
