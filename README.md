# bloop

> A physics-based audio synthesizer written in Rust

<p align="center">
  <a href="https://genyuli.github.io/bloop/"><img src="https://img.shields.io/badge/%E2%96%B6%20Play-%E6%B1%9F%E6%B9%96%E8%A1%8C-2ea44f?style=for-the-badge" alt="Play 江湖行 in the browser"></a>
  <a href="https://github.com/GenYuLi/bloop/raw/main/examples/jianghu_xing.mp3"><img src="https://img.shields.io/badge/%E2%AC%87%20Download-MP3-0969da?style=for-the-badge" alt="Download 江湖行 (MP3)"></a>
  <br>
  <sub>江湖行 (Wandering the Jianghu): 45 seconds, three plucked-string voices, rendered entirely by bloop.</sub>
</p>

[繁體中文](README_zh-TW.md)

Bloop generates sound from physical models — no audio samples baked in.
Plucked strings, struck membranes, turbulent airflow, and bubble resonance
are all computed in real-time from first principles.

## Features

- **18+ instruments** — acoustic guitar, piano, drums, violin, electric guitar,
  4 synth presets, water drops, rain, wind, and 4 vegetation types
- **Physics-based synthesis** — Karplus-Strong, commuted waveguide, modal synthesis,
  Minnaert resonance, Poisson process rain, Kolmogorov turbulent flow
- **.bloop DSL** — compact text format for composing music
- **TOML config** — structured alternative for programmatic song generation
- **TUI editor** — terminal-based sequencer with piano roll, mixer, and parameter editor
- **WAV/MP3 export** — offline rendering to audio files
- **Audio analysis** — FFT spectrum, pitch detection, RMS envelope, convolution
- **Cross-platform** — Linux, macOS, Windows

## Quick Start

```bash
# Install dependencies (Linux)
sudo apt install libasound2-dev libmp3lame-dev pkg-config

# Build
cargo build --release

# Play the demo
./target/release/bloop demo

# Test an instrument
./target/release/bloop play piano C4

# Launch the TUI editor
./target/release/bloop
```

## Installation

### Linux (Debian/Ubuntu)

```bash
sudo apt install libasound2-dev libmp3lame-dev pkg-config
cargo build --release
```

### macOS

```bash
brew install lame pkg-config
cargo build --release
```

### Windows

```bash
# WASAPI built-in, no audio driver needed
cargo build --release
```

For MP3 export on Windows, install LAME via vcpkg. See the [Windows Guide](docs/windows-guide.md) for details.

## Usage

### CLI Commands

| Command | Description |
|---------|-------------|
| `bloop` | Launch TUI editor |
| `bloop play song.bloop` | Play a .bloop song |
| `bloop play guitar C4` | Test an instrument |
| `bloop demo` | Play built-in demo |
| `bloop export song.bloop -o out.wav` | Export to WAV |
| `bloop export song.bloop -o out.mp3` | Export to MP3 |
| `bloop import file.wav` | Import & preview audio |
| `bloop analyze file.wav fft` | Analyze audio |

See the [CLI Reference](docs/cli-reference.md) for the complete list.

### TUI Editor

Launch with `bloop` (no arguments). Switch views with `1`-`4`:

| View | Key | Description |
|------|-----|-------------|
| Timeline | `1` | Track overview across time |
| Piano Roll | `2` | Note editing on a piano grid |
| Mixer | `3` | Track volume levels |
| Instrument Panel | `4` | Parameter editor with live preview |

Navigate with `hjkl` (vim-style), play with `Space`, quit with `q`.
See the [TUI Guide](docs/tui-guide.md) for all keybindings.

### .bloop DSL

```
@tempo 140
@time 4/4

track melody piano {
  @param brightness 0.8
  C4:q E4:q G4:q C5:q |
  E5:h. _:e G4:e |
}

track bass bass {
  C2:w | G1:w |
}

track beat drums {
  [: K H S H :] x4
}
```

See the [DSL Syntax Reference](docs/dsl-syntax.md) for the full specification.

### TOML Config

```toml
tempo = 140
time_signature = "4/4"

[[tracks]]
name = "melody"
instrument = "piano"
volume = 0.8

[tracks.params]
brightness = 0.8

[[tracks.events]]
note = "C4"
beat = 0.0
duration = 1.0
velocity = 0.8
```

See the [TOML Config Reference](docs/toml-config.md) for details.

## Instruments

### Melodic

| Name | Type | Technique |
|------|------|-----------|
| `guitar` | Acoustic Guitar | Karplus-Strong plucked string |
| `piano` | Piano | Commuted Waveguide (4 registers, 16 voices) |
| `eguitar` | Electric Guitar | KS + pickup + cabinet + distortion |
| `violin` | Bowed String Ensemble | Digital waveguide + friction model |

### Synthesizers

| Name | Type | Character |
|------|------|-----------|
| `synth` / `lead` | Synth Lead | Bright, punchy (square wave) |
| `bass` | Synth Bass | Deep, warm (saw wave) |
| `pad` | Synth Pad | Lush, slow (saw + chorus + reverb) |
| `chiptune` | Chiptune | Sharp, 8-bit (square wave) |

### Percussion

| Name | Type | Technique |
|------|------|-----------|
| `drums` | Drum Kit | Modal synthesis (kick, snare, hi-hat, cymbal) |

### Nature / Environment

| Name | Type | Technique |
|------|------|-----------|
| `water` | Water Drop | Minnaert bubble resonance |
| `rain` | Rain | Poisson-process drop ensemble |
| `wind` | Wind | Kolmogorov turbulent flow |
| `leaf` | Raindrop on Leaf | Thin plate modal synthesis |
| `grass` | Grass Wind | High-frequency rustling |
| `leaves` | Leaves/Bush Wind | Mid-frequency flutter |
| `tree` | Big Tree Wind | Low-frequency whoosh |
| `banyan` | Banyan Tree Wind | Full-bandwidth + aeolian tones |

## Examples

### Ambient rain scene

```
@tempo 60

track rain rain {
  @duration 16bars
}

track wind wind {
  @duration 16bars
}

track drops water {
  C5:w | E5:w | G5:w | C6:w |
}
```

### Rock riff

```
@tempo 130

track riff eguitar {
  E3:e E3:e _:e E3:e _:e G3:e _:e A3:e |
  E3:e E3:e _:e E3:e _:e D4:e _:e C4:e |
}

track beat drums {
  [: K H S H K K S H :] x4
}
```

## Documentation

- [Getting Started](docs/getting-started.md)
- [CLI Reference](docs/cli-reference.md)
- [DSL Syntax](docs/dsl-syntax.md)
- [TOML Config](docs/toml-config.md)
- [TUI Guide](docs/tui-guide.md)
- [Windows Guide](docs/windows-guide.md)
- [Architecture](docs/architecture/overview.md)
- [Synthesis Principles](docs/synthesis/overview.md)
- [繁體中文文件](withers_doc/)

See the [docs/ index](docs/README.md) for the full documentation list.

## Building from Source

```bash
# Requirements: Rust 1.85+ (edition 2024)
git clone <repo-url>
cd bloop

# Debug build
cargo build

# Release build (recommended for audio work)
cargo build --release

# Run tests
cargo test
```

## License

MIT. See [LICENSE](LICENSE).

`examples/hopes_and_dreams.bloop` is a fan arrangement of "Hopes and Dreams" from Undertale, composed by Toby Fox. The composition belongs to its author and is not covered by the MIT license.

The sampled `salamander_piano` instrument and the piano calibration reference data in `bloop-phys` use [Salamander Grand Piano V3](https://freepats.zenvoid.org/Piano/acoustic-grand-piano.html) by Alexander Holm, licensed under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). The samples are not part of this repository; `bloop-phys/tools/fetch_salamander.sh` downloads them.
