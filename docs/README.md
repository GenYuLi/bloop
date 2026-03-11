# Bloop Documentation

## Getting Started

- [Getting Started](getting-started.md) — Installation, first song, troubleshooting

## User Guides

- [CLI Reference](cli-reference.md) — All commands and flags
- [DSL Syntax](dsl-syntax.md) — `.bloop` file format specification
- [TOML Config](toml-config.md) — TOML song format and preset files
- [TUI Guide](tui-guide.md) — Terminal editor walkthrough and keybindings
- [Windows Guide](windows-guide.md) — Windows-specific setup and troubleshooting

## Architecture

- [Overview](architecture/overview.md) — Module map, core traits, DSP building blocks
- [Audio Pipeline](architecture/audio-pipeline.md) — Signal flow, sample vs block processing
- [Polyphony](architecture/polyphony.md) — Voice allocation patterns, noise excitation
- [Dependencies](architecture/dependencies.md) — External crates and platform notes

## Synthesis Principles

- [Overview](synthesis/overview.md) — Physical modelling vs sampling, DSP foundations
- [Strings](synthesis/strings.md) — Acoustic Guitar, Piano (Commuted Waveguide), PhysPiano (Full Physical Model), SalamanderPiano (Multi-Sample), Bowed String, Electric Guitar, Bass Guitar
- [Percussion](synthesis/percussion.md) — Drum Kit (Modal Synthesis)
- [Nature](synthesis/nature.md) — Water Drop, Rain, Wind, Vegetation
- [Electronic](synthesis/electronic.md) — Synth Lead/Bass/Chiptune, Synth Pad, Electric Guitar
- [Effects](synthesis/effects.md) — Distortion, Chorus, Delay, Reverb
- [References](synthesis/references.md) — Academic citations and bibliography

## Translations

- **[繁體中文使用者指南](zh-tw/README.md)** — Traditional Chinese translation of this documentation
- **[繁體中文深度技術分析](../withers_doc/00_目錄.md)** — Traditional Chinese code analysis (code structure, performance, code review, tuning guide)
