#!/usr/bin/env bash
# Phase C2: calibrate the three anchor notes against Salamander references.
# Run AFTER the C1 self-test gate passes. Results land in test_output/calib/.
set -euo pipefail
cd "$(dirname "$0")/.."

BUDGET="${1:-3000}"
cargo build --release -p phys-calib

for midi in 60 33 96; do
    echo "=== anchor midi $midi ==="
    ./target/release/calibrate note --midi "$midi" --layers 2,8,14 --budget "$BUDGET"
done

echo
echo "Listen: test_output/calib/midi{033,060,096}_vel{2,8,14}_{before,after}.wav"
echo "Compare against crates/phys-piano/reference/wav/ originals."
