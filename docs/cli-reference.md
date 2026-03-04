# CLI Reference

## Synopsis

```
bloop                                    Launch TUI editor
bloop play <file.bloop|file.toml>        Play a song file
bloop play <instrument> [note]           Test an instrument
bloop play                               Play built-in demo
bloop demo                               Play built-in demo
bloop export <file> [-o output]          Export to WAV/MP3
bloop import <file>                      Import & preview audio
bloop analyze <file> <mode> [param]      Analyze audio file
bloop help                               Show help
```

## Commands

### `bloop` (no arguments)

Launch the TUI (Terminal User Interface) editor. See [TUI Guide](tui-guide.md) for details.

### `bloop play`

Play audio in real-time.

```bash
# Play a song file
bloop play song.bloop
bloop play song.toml

# Play built-in demo
bloop play
bloop demo

# Test a single instrument
bloop play guitar C4       # Guitar plays C4
bloop play piano A4        # Piano plays A4
bloop play drums           # Drum pattern
bloop play rain            # Rain soundscape
```

Each instrument test generates a 3-second audio clip, saves a WAV file (`test_<instrument>.wav`), and plays it through the default audio device.

**Available instruments:**

| Name | Instrument |
|------|-----------|
| `guitar` | Acoustic Guitar (Karplus-Strong) |
| `piano` | Piano (Commuted Waveguide) |
| `drums` | Drum Kit (Modal Synthesis) |
| `synth` / `lead` | Synth Lead (Square wave) |
| `bass` / `synth_bass` | Synth Bass (Saw wave) |
| `pad` / `synth_pad` | Synth Pad (Saw + Chorus) |
| `chiptune` / `chip` | 8-bit Chiptune (Square) |
| `eguitar` / `electric_guitar` | Electric Guitar (KS + Distortion) |
| `violin` / `strings` / `bowed` | Bowed String Ensemble (Waveguide) |
| `water` / `water_drop` | Water Drop (Minnaert) |
| `rain` | Rain (Stochastic Poisson) |
| `wind` / `breeze` | Wind (Turbulent Flow) |
| `leaf` / `leaf_drop` | Raindrop on Leaf (Thin Plate Modal) |
| `grass` | Grass Wind |
| `leaves` / `bush` | Leaves/Bush Wind |
| `tree` / `big_tree` | Big Tree Wind |
| `banyan` | Banyan Tree Wind (Aeolian Tones) |

### `bloop export`

Export a song to WAV or MP3.

```bash
bloop export song.bloop                  # Export to output.wav (default)
bloop export song.bloop -o result.wav    # Export to specified WAV file
bloop export song.bloop -o result.mp3    # Export to MP3
bloop export song.toml -o out.wav        # Works with TOML files too
```

Output format is determined by the file extension (`.wav` or `.mp3`).

### `bloop import`

Import and preview an audio file.

```bash
bloop import recording.wav     # Import WAV
bloop import track.mp3         # Import MP3
bloop import sample.flac       # Import FLAC
```

Displays format information (channels, sample rate, duration) and shows the `.bloop` syntax to use the file as a track.

### `bloop analyze`

Analyze an audio file.

```bash
bloop analyze file.wav fft                # FFT spectrum -> CSV
bloop analyze file.wav fft 8192           # Specify FFT size
bloop analyze file.wav pitch              # Fundamental frequency estimation
bloop analyze file.wav rms                # RMS loudness envelope
bloop analyze file.wav rms 2205           # Specify RMS window size
bloop analyze file.wav diff               # Differentiate signal -> WAV
bloop analyze file.wav integrate          # Integrate signal -> WAV
bloop analyze file.wav convolve           # Convolution reverb -> WAV
bloop analyze file.wav convolve 5.0       # Specify decay time (seconds)
bloop analyze old.wav compare new.wav     # A/B spectral comparison
```

**Analysis modes:**

| Mode | Output | Description |
|------|--------|-------------|
| `fft` | CSV file | Frequency spectrum (magnitude vs frequency) |
| `pitch` | Terminal | Estimated fundamental frequency in Hz |
| `rms` | Terminal | RMS loudness envelope over time |
| `diff` | WAV file | First derivative of the audio signal |
| `integrate` | WAV file | Integral of the audio signal |
| `convolve` | WAV file | Convolution with a synthetic reverb impulse response |
| `compare` | Terminal | A/B comparison: loudness, brightness, frequency balance, pitch, decay |

### `bloop help`

Print a help summary with available commands, instruments, and analysis modes.

```bash
bloop help
bloop --help
bloop -h
```
