# Windows Guide

Bloop runs natively on Windows 10/11 using the WASAPI audio backend.
No additional audio drivers are needed.

## Installing Rust

1. Download and run the Rust installer from https://rustup.rs
2. Follow the prompts to install the MSVC toolchain (recommended)
3. Restart your terminal after installation
4. Verify: `rustc --version` (should show 1.85.0 or later)

## Building Bloop

```powershell
git clone <repo-url>
cd bloop
cargo build --release
```

The binary will be at `target\release\bloop.exe`.

## Audio Backend (WASAPI)

Windows uses WASAPI (Windows Audio Session API) via the `cpal` crate.
This works out of the box with no configuration needed.

### Shared mode (default)

Bloop uses WASAPI shared mode, which allows multiple applications to
play audio simultaneously. The sample rate is determined by your system's
audio settings (typically 44.1 kHz or 48 kHz).

## MP3 Export (Optional)

WAV export always works. For MP3 export, you need the LAME library:

### Option 1: vcpkg

```powershell
# Install vcpkg if you don't have it
git clone https://github.com/microsoft/vcpkg.git
cd vcpkg
.\bootstrap-vcpkg.bat

# Install mp3lame
.\vcpkg install mp3lame:x64-windows

# Set environment for cargo to find it
$env:VCPKG_ROOT = "C:\path\to\vcpkg"
```

Then rebuild: `cargo build --release`

### Option 2: Skip MP3

If you don't need MP3 export, just use WAV:

```powershell
bloop export song.bloop -o output.wav
```

## Running

```powershell
# From the project directory
.\target\release\bloop.exe

# Or add to PATH and use directly
bloop play song.bloop
bloop demo
```

## PowerShell vs CMD

Both work. PowerShell is recommended for better Unicode support
(important for `.bloop` files with non-ASCII characters).

In PowerShell:
```powershell
.\target\release\bloop.exe play song.bloop
```

In CMD:
```cmd
target\release\bloop.exe play song.bloop
```

## Common Issues

### Audio device busy (exclusive mode)

If another application has exclusive access to the audio device, Bloop
cannot play. Close the other application or switch it to shared mode.

To check: Settings > System > Sound > Output device properties >
disable "Allow applications to take exclusive control."

### Firewall warning on first run

Windows Defender may show a network access warning. Bloop does not
use the network — you can safely deny network access.

### UTF-8 encoding for .bloop files

`.bloop` files should be saved as UTF-8. Most modern editors (VS Code,
Notepad++, even Windows Notepad) default to UTF-8.

If you see garbled text, check your file encoding:
- VS Code: bottom-right status bar shows encoding
- Notepad: Save As > Encoding > UTF-8

### TUI display issues

If the TUI doesn't render correctly:
- Use Windows Terminal (recommended) instead of the legacy console
- Ensure your terminal supports 256 colors
- Try resizing the window (minimum ~80x24)

### WSL2 Alternative

If you encounter build issues on native Windows, WSL2 (Windows Subsystem
for Linux) is an excellent alternative:

```bash
# In WSL2 (Ubuntu)
sudo apt install libasound2-dev libmp3lame-dev pkg-config
cargo build --release
```

Note: Audio output from WSL2 requires PulseAudio or PipeWire bridge
to the Windows host. Native Windows build is recommended for audio
playback.

## Performance Notes

- Release builds (`cargo build --release`) are significantly faster
  than debug builds. Always use `--release` for audio work.
- On laptops, ensure your power plan is set to "High Performance"
  to avoid audio glitches from CPU throttling.
