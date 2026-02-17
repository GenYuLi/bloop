# Getting Started

## System Requirements

- **Rust** 1.85+ (edition 2024)
- **Platform**: Linux, macOS, or Windows 10/11

### Platform-specific dependencies

| Platform | Required | Optional (MP3 export) |
|----------|----------|-----------------------|
| Linux (Debian/Ubuntu) | `libasound2-dev`, `pkg-config` | `libmp3lame-dev` |
| macOS | — (CoreAudio built-in) | `lame`, `pkg-config` (via Homebrew) |
| Windows | — (WASAPI built-in) | `mp3lame` (via vcpkg) |

## Installation

### Linux (Debian/Ubuntu)

```bash
sudo apt install libasound2-dev libmp3lame-dev pkg-config
git clone <repo-url> && cd bloop
cargo build --release
```

### macOS

```bash
brew install lame pkg-config
git clone <repo-url> && cd bloop
cargo build --release
```

### Windows

```bash
# Install Rust via https://rustup.rs
git clone <repo-url> && cd bloop
cargo build --release
```

For MP3 export support, see the [Windows Guide](windows-guide.md).

## Your First Song

### 1. Play the built-in demo

```bash
./target/release/bloop demo
```

### 2. Test an instrument

```bash
./target/release/bloop play guitar C4
./target/release/bloop play piano A4
./target/release/bloop play rain
```

### 3. Write a .bloop file

Create `my_song.bloop`:

```
@tempo 120
@time 4/4

track melody guitar {
  C4:q E4:q G4:q C5:q |
  E5:h C5:h |
}

track bass bass {
  C2:w | G1:w |
}

track beat drums {
  K _ S _ K _ S _ |
  H H H H H H H H |
}
```

### 4. Play it

```bash
./target/release/bloop play my_song.bloop
```

### 5. Export to WAV or MP3

```bash
./target/release/bloop export my_song.bloop -o my_song.wav
./target/release/bloop export my_song.bloop -o my_song.mp3
```

### 6. Launch the TUI editor

```bash
./target/release/bloop
```

Use `1`-`4` to switch views, `hjkl` to navigate, `Space` to play/pause.

## Common Issues

### Linux: "ALSA lib pcm.c: cannot open"
Make sure `libasound2-dev` is installed and you have audio device access.

### macOS: build error with lame
```bash
brew reinstall lame pkg-config
export PKG_CONFIG_PATH="/usr/local/opt/lame/lib/pkgconfig"
```

### Windows: see [Windows Guide](windows-guide.md)
