# Bloop Architecture

A real-time audio synthesis and sequencing system in Rust (edition 2024).
8,800+ lines across 61 source files.

---

## Module Map

```
src/
├── lib.rs                          Module aggregator
├── main.rs                         CLI entry point (play, export, analyze, TUI)
│
├── dsp/                            Digital Signal Processing primitives
│   ├── oscillator.rs               Waveform generator (Sine/Saw/Square/Triangle)
│   ├── envelope.rs                 ADSR + ExpDecay
│   ├── filter.rs                   BiquadFilter (LP/HP/BP/Peaking), AllpassFilter, OnePole
│   ├── delay_line.rs               Ring buffer with fractional delay interpolation
│   ├── noise.rs                    NoiseGen (LCG white), PinkNoise (Voss-McCartney)
│   ├── eq.rs                       10-band GraphicEq (ISO frequencies)
│   └── effects.rs                  Distortion, Chorus, Delay, Reverb, EffectChain
│
├── synth/                          Instrument synthesis
│   ├── instrument.rs               Instrument trait + ParamDescriptor
│   ├── voice.rs                    VoiceAllocator (polyphony management)
│   ├── params.rs                   Static parameter descriptors per instrument type
│   ├── guitar.rs                   Karplus-Strong (6-voice, configurable feedback/brightness)
│   ├── electric_guitar.rs          Guitar + pickup + cabinet + EffectChain
│   ├── piano.rs                    Commuted Waveguide (16-voice, 4 registers)
│   ├── synth_lead.rs               Subtractive synth (dual osc + ADSR + filter)
│   ├── bowed_string.rs             Waveguide bowed string (8-voice)
│   ├── sampler.rs                  Sample-based playback
│   ├── water_drop.rs               Minnaert bubble resonance
│   ├── rain.rs                     Stochastic Poisson-process rain
│   ├── drums/                      DrumKit: Kick, Snare, HiHat, Cymbal
│   └── nature/                     Wind, LeafDrop, Vegetation
│
├── sequencer/                      Song/timing management
│   ├── song.rs                     Song, TimeSignature
│   ├── track.rs                    Track, InstrumentType enum
│   ├── event.rs                    NoteEvent, ControlEvent
│   ├── note.rs                     MIDI note utilities
│   └── player.rs                   Playback engine (mix + EQ + soft clip)
│
├── audio/                          I/O and encoding
│   ├── engine.rs                   cpal real-time output + offline render
│   ├── wav.rs                      WAV file writing (16-bit PCM)
│   ├── mp3.rs                      MP3 encoding (mp3lame-encoder)
│   └── import.rs                   Decode WAV/MP3/FLAC (symphonia)
│
├── dsl/                            Domain-specific language
│   ├── parser.rs                   .bloop file parser (with @param support)
│   ├── config.rs                   TOML config loader (with [tracks.params])
│   └── preset.rs                   Preset serialization helpers (TOML export)
│
├── analysis/                       Audio analysis
│   ├── spectrum.rs                 FFT spectral analysis
│   ├── calculus.rs                 Pitch detection, RMS, derivatives
│   └── convolution.rs             Offline convolution
│
└── tui/                            Terminal user interface
    ├── app.rs                      App state machine (5 modes incl. Help)
    ├── input.rs                    Keyboard event handling + param editing
    └── views/                      PianoRoll, Timeline, Mixer, InstrumentPanel, Help
```

---

## Core Trait: `Instrument`

```rust
pub trait Instrument: Send + Sync {
    fn note_on(&mut self, note: u8, velocity: f32);
    fn note_off(&mut self, note: u8);
    fn process(&mut self) -> f32;       // Generate ONE sample
    fn name(&self) -> &str;
    fn set_sample_rate(&mut self, rate: f32);

    // Parameter system (default implementations provided)
    fn params(&self) -> Vec<ParamDescriptor> { vec![] }
    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String>;
    fn get_param(&self, id: &str) -> Option<f32> { None }
}
```

All instrument types implement this trait. The Player holds them as
`Vec<Box<dyn Instrument>>` and calls `process()` once per sample per track.

### `ParamDescriptor`

Each instrument exposes its tunable parameters via `params()`:

```rust
pub struct ParamDescriptor {
    pub id: &'static str,      // Machine-readable key (e.g. "feedback")
    pub name: &'static str,    // Display name (e.g. "Feedback")
    pub min: f32, pub max: f32,
    pub default: f32, pub value: f32,
    pub unit: &'static str,    // e.g. "Hz", "ms", "" for dimensionless
    pub step: f32,             // UI increment step size
}
```

Parameters can be set per-track via `Track.instrument_params: HashMap<String, f32>`,
in `.bloop` files via `@param key value`, or in TOML via `[tracks.params]`.

---

## Audio Processing Pipeline

```
Song (tracks + events + tempo)
  │
  ▼
Player::new(song)
  ├── create_instrument(type, sample_rate) per track
  ├── Apply track.instrument_params via set_param()
  ├── Create GraphicEq per track
  └── Create master GraphicEq

Player::next_sample(song)        ← called 44,100 times/sec
  │
  ├── current_beat = sample / rate * tempo / 60
  │
  ├── For each track:
  │   ├── [AudioFile] → read from buffer
  │   └── [Instrument]
  │       ├── Trigger note_on/note_off by beat time
  │       ├── instrument.process() → 1 sample
  │       ├── track EQ → process(sample)
  │       └── × track volume → add to mix
  │
  ├── master EQ → process(mix)
  └── soft_clip(mix) → output
```

**Key characteristic**: Everything is **sample-by-sample**. Each `process()` call
produces exactly one `f32`. There is no block-based path.

---

## Sample-by-Sample vs Block Processing

### Current: Sample-by-Sample

```
For each audio frame (44100 per second):
    For each track (N tracks):
        instrument.process() → 1 sample     // N function calls per frame
```

Each `process()` call:
- Reads 1 sample from delay lines
- Computes 1 filter output (updates 2-4 state variables)
- Computes 1 envelope step
- Returns 1 f32

**Advantages**:
- Simple mental model: state machine produces one output per tick
- Natural for feedback systems (delay lines, waveguides)
- No buffer management

**Disadvantages**:
- Function call overhead per sample (44,100 × N calls/sec)
- Cannot exploit SIMD (needs 4-8 samples at once to vectorize)
- Poor cache locality: each call touches many scattered fields
- Filter coefficient recalculation happens every sample (wasteful when params are static)

### Block Processing

```
For each audio block (e.g., 64 samples):
    For each track:
        instrument.process_block(&mut [f32; 64])    // 1 call per block
```

Each `process_block()` call:
- Fills an entire 64-sample buffer in a tight loop
- Filter coefficients computed once per block (not per sample)
- Inner loops are SIMD-friendly: `for i in 0..64 { buf[i] = ... }`

**Advantages**:
- ~10-50x fewer function calls through the trait vtable
- SIMD auto-vectorization of inner loops (compiler can use SSE/AVX)
- Better cache locality: process all samples, then move to next stage
- Filter params can be interpolated across block (smooth automation)
- Enables future parallel processing (different tracks on different threads)

**Disadvantages**:
- Feedback systems need care (delay line feedback within a block)
- More complex code: manage temporary buffers
- Latency = block size (64 samples = 1.45ms at 44.1kHz — negligible)

### How They Coexist

The Instrument trait can support both with a default implementation:

```rust
trait Instrument {
    fn process(&mut self) -> f32;

    fn process_block(&mut self, output: &mut [f32]) {
        // Default: call process() N times (backwards compatible)
        for sample in output.iter_mut() {
            *sample = self.process();
        }
    }
}
```

Instruments override `process_block()` when they want block optimization.
The Player calls `process_block()` always — old instruments work unchanged,
new/optimized instruments get the performance benefit.

---

## Synthesis Techniques Used

| Instrument | Technique | Key Reference |
|---|---|---|
| Guitar | Extended Karplus-Strong | Karplus & Strong 1983, Jaffe & Smith 1983 |
| Piano | Commuted Waveguide Synthesis | Smith & Van Duyne 1995 |
| Drums | Modal Synthesis + Filtered Noise | Adrien 1991 |
| SynthLead | Subtractive Synthesis | Moog 1965 |
| BowedString | Digital Waveguide + Nonlinear Friction | Smith 1986, McIntyre et al. 1983 |
| ElectricGuitar | KS + Waveshaping Distortion | Karplus 1983 + Zölzer 2011 |
| WaterDrop | Minnaert Bubble Resonance | Minnaert 1933, Van den Doel 2005 |
| Rain | Stochastic Poisson Process | Cook 2002 |
| Wind | Kolmogorov Turbulent Flow | Dobashi 2003 |
| Reverb | Schroeder Comb+Allpass | Schroeder 1962 |

---

## Polyphony Patterns (Current)

Three different approaches exist:

### Pattern A: Manual Voice Lists (Guitar, Piano, LeafDrop)
```rust
struct Piano {
    voices: Vec<PianoKey>,
    // Manual find_free_voice() + allocate_voice() + voice stealing
}
```
Each instrument reimplements voice search, allocation, and stealing.

### Pattern B: VoiceAllocator (SynthLead, BowedString)
```rust
struct SynthLead {
    voice_alloc: VoiceAllocator,     // Shared allocator
    oscillators: Vec<[Oscillator; 2]>,
    envelopes: Vec<Adsr>,
}
```
Uses the shared `VoiceAllocator` but manages voice data (oscillators, envelopes)
separately in parallel `Vec`s.

### Pattern C: Fixed Routing (DrumKit)
```rust
struct DrumKit {
    kick: Kick, snare: Snare, hihat: HiHat, cymbal: Cymbal,
}
```
No voice management — each drum type is a singleton triggered by MIDI note.

---

## Noise Excitation Patterns (Current)

### Burst Fill (Guitar, Piano)
Fill a delay line with shaped white noise at note-on time.
- Guitar: spatial shaping (sine peak at pluck position)
- Piano: Hann-windowed noise → LP filter → soundboard BP resonances

### Continuous Per-Sample (Drums, Wind, Rain)
Generate noise every sample, shape with filters.
- Snare: white noise → BP 3.5kHz + HP 1.5kHz
- Wind: 2× pink + 1× white → LP + BP + HP (intensity-dependent cutoffs)
- Rain: 2× pink ambient + individual water drops

### None (SynthLead, WaterDrop, BowedString)
- SynthLead: oscillator-based (no noise)
- WaterDrop: sine oscillator with frequency sweep
- BowedString: self-oscillating friction model (no external excitation)

---

## DSP Building Blocks

### Oscillator (`dsp/oscillator.rs`)
Phase-accumulator oscillator: `phase += freq / sample_rate`, wraps at 1.0.
Waveforms: Sine (`sin(2πφ)`), Saw, Square, Triangle.
Not band-limited — aliasing at high frequencies.

### DelayLine (`dsp/delay_line.rs`)
Ring buffer with:
- `write(sample)` — push to write head
- `read()` — read at fixed delay (write_pos - length)
- `read_at_fractional(offset)` — linear interpolation for non-integer delays
- `fill_with(closure)` — bulk initialization for excitation

### BiquadFilter (`dsp/filter.rs`)
Direct Form I biquad: `y[n] = (b0*x + b1*x1 + b2*x2 - a1*y1 - a2*y2) / a0`
Types: LowPass, HighPass, BandPass, Peaking.
Coefficients from Audio EQ Cookbook.

### AllpassFilter (`dsp/filter.rs`)
First-order allpass: `y[n] = a*x[n] + x[n-1] - a*y[n-1]`
Used for piano string inharmonicity (dispersion).

### OnePole (`dsp/filter.rs`)
`y[n] = (1-coeff)*x[n] + coeff*y[n-1]`
One-pole lowpass for smoothing and damping.

### ADSR (`dsp/envelope.rs`)
State machine: Idle → Attack (linear) → Decay (exponential) → Sustain → Release (exponential) → Idle.
Time tracking: `time_in_stage += 1/sample_rate`.

### ExpDecay (`dsp/envelope.rs`)
`y[n] = y[n-1] * (1 - decay_rate/sample_rate)`
For percussion: fast exponential falloff.

### NoiseGen (`dsp/noise.rs`)
LCG (Linear Congruential Generator): `state = state * 1664525 + 1013904223`.
White noise: uniform [-1.0, 1.0].

### PinkNoise (`dsp/noise.rs`)
Voss-McCartney: 16-row accumulator, one row updated per sample based on
trailing zeros of counter. Produces ≈ -3dB/octave.

### EffectChain (`dsp/effects.rs`)
Optional series: Distortion (tanh waveshaping) → Chorus (modulated delay) →
Delay (feedback echo) → Reverb (Schroeder 4-comb + 2-allpass).

---

## Duplicated Code Patterns

These patterns are repeated across 5+ instruments and are candidates for
extraction into shared abstractions:

### 1. Phase Accumulation (7+ copies)
```rust
phase += 2.0 * PI * freq * dt;
if phase > 2.0 * PI { phase -= 2.0 * PI; }
```
Found in: Kick, Snare, HiHat, LeafDrop, Wind, Vegetation, WaterDrop.

### 2. Voice Sum + Clamp (5+ copies)
```rust
let mut sum = 0.0;
for voice in &mut self.voices { sum += voice.process(); }
sum *= scale;
let output = self.effect_chain.process(sum);
output.clamp(-1.0, 1.0)
```
Found in: SynthLead, BowedString, Piano, Guitar, LeafDrop.

### 3. Manual Voice Allocation (3 copies)
Find-free → voice-steal-oldest logic, duplicated with minor variations.
Found in: Piano, Guitar, LeafDrop.

### 4. Noise Burst Generation (3+ copies)
Seeded RNG → windowed white noise → velocity scaling.
Found in: Guitar, Piano, LeafDrop.

### 5. Intensity/Velocity Clamping (3 copies)
```rust
self.intensity = velocity.clamp(0.0, 1.0);
```
Found in: Wind, Rain, Vegetation.

---

## External Dependencies

| Crate | Purpose |
|---|---|
| `cpal` | Cross-platform real-time audio I/O |
| `symphonia` | Audio file decoding (WAV/MP3/FLAC) |
| `mp3lame-encoder` | MP3 encoding |
| `serde` + `toml` | TOML config parsing |
| `ratatui` + `crossterm` | Terminal UI rendering |

---

## File Format: .bloop DSL

```
@tempo 120
@time 4/4

track melody guitar {
  @param feedback 0.9998
  @param brightness 0.7
  C4:q D4:q E4:q G4:q |
}

track beat drums {
  K _ S _ K _ S _ | H H H H
}
```

Directives: `@tempo <BPM>`, `@time <N/D>`.
Tracks: `track <name> <instrument> { ... }`.
Melodic notes: `<note>:<duration>` (e.g. `C4:q`, `E4:h`). Rests: `_:q`.
Drum events: `K`(kick) `S`(snare) `H`(hihat) `O`(open hihat) `C`(cymbal) `_`(rest).
Per-track parameters: `@param <key> <value>` inside track block.

### TOML Format with Parameters

```toml
tempo = 120
time_signature = "4/4"

[[tracks]]
name = "lead"
instrument = "guitar"
volume = 0.8

[tracks.params]
feedback = 0.9998
brightness = 0.7
```
