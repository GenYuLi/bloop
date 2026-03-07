# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Bloop is a physics-based audio synthesizer in Rust that generates sound entirely from physical models (no samples). It features 18+ instruments, a custom `.bloop` DSL for composing music, a TUI editor, and WAV/MP3 export.

## Build & Run Commands

```bash
cargo build --release          # Always use release for audio work (debug is too slow)
cargo test                     # Run all tests
cargo test --lib parser        # Run parser tests only
cargo test --lib note          # Run note tests only

# Run examples
./target/release/bloop                        # Launch TUI editor
./target/release/bloop demo                   # Play built-in demo
./target/release/bloop play piano C4          # Play a single note
./target/release/bloop export song.bloop -o out.wav
./target/release/bloop analyze file.wav fft
./target/release/bloop analyze a.wav compare b.wav  # A/B comparison
```

Requires Rust 1.85+ (edition 2024). System deps: Linux needs `libasound2-dev libmp3lame-dev pkg-config`.

## Architecture

### Module Map

- **`src/main.rs`** — CLI dispatch (play/export/import/analyze/demo/TUI)
- **`src/synth/`** — Instrument implementations. All implement the `Instrument` trait (`instrument.rs`) which produces one sample at a time via `process()` or block-based via `process_block()`. Key files: `acoustic_guitar.rs` (KS + DispersionAllpass + ModalBank body), `electric_guitar.rs` (wraps AcousticGuitar + PickupModel RLC + ToneStack), `piano.rs` (commuted waveguide + scattering matrix), `drums/` (modal synthesis).
- **`src/dsp/`** — Low-level DSP primitives: oscillators, ADSR envelopes, biquad filters, delay lines, noise generators, effects chain (distortion with asymmetric tube model, tone stack, chorus, delay, reverb).
- **`src/sequencer/`** — Song structure (`Song`, `Track`, `NoteEvent`), `InstrumentType` enum (18 variants), and `Player` which drives the render pipeline.
- **`src/dsl/`** — `.bloop` file parser (hand-written recursive descent in `parser.rs`) and TOML config loader.
- **`src/audio/`** — Real-time output via `cpal`, WAV/MP3 encoding, audio file import via `symphonia`.
- **`src/analysis/`** — FFT spectral analysis, pitch estimation, convolution, A/B audio comparison (`compare.rs`).
- **`src/tui/`** — Terminal UI built on `ratatui`/`crossterm`. Modes: Timeline, PianoRoll, Mixer, InstrumentPanel, Help. The WhichKey system (`which_key.rs`) provides a hierarchical Space-activated command menu.

### Audio Pipeline

1. `Player::new(&song)` instantiates instruments via `create_instrument()` with per-track parameter overrides
2. `Player::render_to_buffer()` renders in 64-sample blocks (`BLOCK_SIZE = 64`)
3. Each block: trigger note events → `process_block()` per instrument → per-track 10-band EQ → mix by volume → master EQ → soft-clip limiter
4. Output to WAV/MP3 file or real-time via `cpal` (`AudioEngine`, 44100 Hz mono)

### Key Abstractions

- **`Instrument` trait** (`synth/instrument.rs`): `note_on`, `note_off`, `process`, `process_block`, `params`/`set_param`/`get_param` for runtime parameter control
- **`InstrumentType` enum** (`sequencer/track.rs`): Maps DSL instrument names to concrete types (19 variants); `create_instrument()` is the factory
- **`ParamDescriptor`** (`synth/instrument.rs`): Describes tunable parameters (id, name, min, max, default) — used by TUI parameter editor
- **`VoiceAllocator`** (`synth/voice.rs`): Manages polyphony for multi-voice instruments

## DSL Syntax (`.bloop` files)

See `examples/` for reference. Key syntax: `@tempo`, `@time`, track blocks with instrument names, note patterns like `C4:q`, chord symbols, `@param` for instrument parameters. Parser is in `src/dsl/parser.rs`.

## Coding Conventions

See `memory/rust-conventions.md` for full details. Key rules:

- **Hot path (process/process_block)**: No heap allocation (`Vec`, `String`, `Box`, `format!`), no I/O, no locks. Use `process_one()` for per-sample node calls. `#[inline]` on small per-sample functions.
- **Named constants**: Every magic number in DSP code gets a `SCREAMING_SNAKE` constant with a comment explaining the value.
- **Imports**: 3 blocks — `std`, `crate`, external crates.
- **File structure**: constants → struct → impl (constructors → pub &mut → pub & → private) → trait impl → tests.
- **Error handling**: `Result` for public API, never panic in hot path, `debug_assert!` for invariants.
- **New instruments**: Add to `InstrumentType` enum + `create_instrument()` factory + parser string mapping + `ParamDescriptor` for all params.
- **New DspNode**: Implement trait + register in factory + add `pub mod` in mod.rs + provide `process_one()` if per-sample + write tests.

## bloop-phys 子專案

`bloop-phys/` 是獨立 Rust workspace，專注物理建模研究（鋼琴為首要目標）。
有自己的 `CLAUDE.md`、`docs/`、`crates/`。詳見 `bloop-phys/CLAUDE.md`。

兩個專案可平行開發：
- **Bloop 主線**：Pad 改進、新樂器、DSL 功能
- **bloop-phys**：物理建模研究 → Phase D 成果帶回 Bloop

## Testing

Tests are in `dsl/parser.rs`, `dsl/token.rs`, `sequencer/note.rs`, and `dsp/graph/nodes/`. Manual testing via CLI commands and TUI. Audio changes require WAV export + user listening test before proceeding.
