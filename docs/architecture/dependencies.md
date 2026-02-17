# External Dependencies

| Crate | Version | Purpose |
|---|---|---|
| `cpal` | 0.15 | Cross-platform real-time audio I/O |
| `symphonia` | 0.5 | Audio file decoding (WAV/MP3/FLAC) |
| `mp3lame-encoder` | 0.2 | MP3 encoding |
| `serde` + `toml` | 1.x / 0.8 | TOML config parsing |
| `ratatui` + `crossterm` | 0.29 / 0.28 | Terminal UI rendering |
| `winnow` | 0.6 | Parser combinators (DSL tokenizer) |
| `rustfft` | 6.2 | FFT spectral analysis |
| `rand` | 0.8 | Random number generation |
| `rayon` | 1.11 | Data parallelism |

## Audio Backend Notes

- **Linux**: ALSA via `cpal`. Requires `libasound2-dev` at build time.
- **macOS**: CoreAudio via `cpal`. No extra dependencies needed.
- **Windows**: WASAPI via `cpal`. No extra dependencies needed.

## MP3 Encoding

MP3 export requires the LAME library:
- **Linux**: `sudo apt install libmp3lame-dev pkg-config`
- **macOS**: `brew install lame pkg-config`
- **Windows**: `vcpkg install mp3lame` (optional — WAV export always works)
