#!/usr/bin/env bash
# Fetch + prepare Salamander Grand Piano V3 reference samples (M2.1).
#
# Downloads the 48kHz/24bit archive (CC-BY-3.0, Alexander Holm), extracts
# the requested note/velocity WAVs, and resamples them to 44.1 kHz mono
# 32-bit float as reference/wav/midi{NN}_vel{L}.wav.
#
# Only NATIVE sampled notes are valid references (every 3rd semitone from
# A0): pitch-shifted fills have wrong inharmonicity (tech-notes §4).
#
# Usage:
#   tools/fetch_salamander.sh                 # anchor notes  A1/C4/C7 × v2/8/14
#   tools/fetch_salamander.sh --all           # every native note × 16 layers
set -euo pipefail

URL="https://freepats.zenvoid.org/Piano/SalamanderGrandPiano/SalamanderGrandPianoV3+20161209_48khz24bit.tar.xz"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DL_DIR="$ROOT/crates/phys-piano/reference/download"
WAV_DIR="$ROOT/crates/phys-piano/reference/wav"
ARCHIVE="$DL_DIR/SalamanderGrandPianoV3_48khz24bit.tar.xz"
INNER="SalamanderGrandPianoV3_48khz24bit/48khz24bit"

mkdir -p "$DL_DIR" "$WAV_DIR"

if [[ ! -f "$ARCHIVE" ]]; then
    echo "Downloading Salamander V3 (~1.3 GB)..."
    curl -L -C - -o "$ARCHIVE" "$URL"
fi

# Note-name → MIDI for the native sample grid.
note_to_midi() {
    local name=$1 letter octave base
    letter="${name%%[0-9]*}"
    octave="${name##*[!0-9]}"
    case "$letter" in
        C) base=0 ;; 'D#') base=3 ;; 'F#') base=6 ;; A) base=9 ;;
        *) echo "unsupported note $name" >&2; return 1 ;;
    esac
    echo $(( (octave + 1) * 12 + base ))
}

if [[ "${1:-}" == "--all" ]]; then
    NOTES=()
    for octave in 0 1 2 3 4 5 6 7; do
        for letter in A C 'D#' 'F#'; do
            NOTES+=("${letter}${octave}")
        done
    done
    NOTES+=(C8)
    LAYERS=$(seq 1 16)
else
    NOTES=(A1 C4 C7)
    LAYERS="2 8 14"
fi

WANTED=()
for note in "${NOTES[@]}"; do
    for layer in $LAYERS; do
        WANTED+=("$INNER/${note}v${layer}.wav")
    done
done

echo "Extracting ${#WANTED[@]} samples..."
# Single pass through the xz stream; missing members (e.g. A8) are skipped.
tar -xf "$ARCHIVE" -C "$DL_DIR" --ignore-failed-read "${WANTED[@]}" 2>/dev/null || true

converted=0
for note in "${NOTES[@]}"; do
    midi=$(note_to_midi "$note") || continue
    for layer in $LAYERS; do
        src="$DL_DIR/$INNER/${note}v${layer}.wav"
        dst="$WAV_DIR/midi$(printf '%03d' "$midi")_vel${layer}.wav"
        [[ -f "$src" ]] || continue
        [[ -f "$dst" ]] && { converted=$((converted+1)); continue; }
        ffmpeg -loglevel error -y -i "$src" -ac 1 -ar 44100 -c:a pcm_f32le "$dst"
        converted=$((converted+1))
    done
done

echo "Ready: $converted files in $WAV_DIR"
