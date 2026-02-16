# Design: Codebase Simplification + Block Processing + Noise Excitation

Date: 2026-02-16

## Goals

1. **Simplify** — extract duplicated patterns into shared abstractions
2. **Block processing** — add `process_block()` to the Instrument trait
3. **Polyphonic abstraction** — generic `PolyphonicInstrument<V>` wrapper
4. **Complex noise excitation** — unified `NoiseExciter` with filter bank and presets

---

## Part 1: PhaseAccumulator

Extracts the repeated `phase += 2π·freq·dt; if phase > 2π { phase -= 2π; }`
pattern found in 7+ locations.

### Location
`src/dsp/oscillator.rs` (add to existing file)

### API
```rust
pub struct PhaseAccumulator {
    phase: f32,
}

impl PhaseAccumulator {
    pub fn new() -> Self;
    pub fn advance(&mut self, freq: f32, dt: f32) -> f32;  // returns current phase
    pub fn sin(&self) -> f32;                                // sin(phase)
    pub fn reset(&mut self);
}
```

### Refactor targets
- `drums/kick.rs`: `self.phase` → `self.osc.advance(freq, dt)`
- `drums/snare.rs`: `self.phase1/2/3` → `self.modes[0..3].advance()`
- `drums/hihat.rs`: `self.metal_phases[i]` → `self.modes[i].advance()`
- `nature/leaf_drop.rs`: `self.mode_phases[i]` → `self.modes[i].advance()`
- `nature/wind.rs`: `self.gust_phase_slow/med/fast` → `self.gusts[0..3].advance()`
- `nature/vegetation.rs`: `self.gust_phase` → `self.gust.advance()`
- `water_drop.rs`: `drop.phase` → `drop.osc.advance()`

---

## Part 2: NoiseExciter

Unified noise excitation system replacing ad-hoc noise generation across instruments.

### Location
`src/dsp/noise.rs` (extend existing file)

### New noise colors

```rust
pub struct BrownNoise {
    rng: NoiseGen,
    state: f32,       // integrated white noise
}

pub struct VelvetNoise {
    rng: NoiseGen,
    density: f32,     // impulses per second
    counter: f32,
    sample_rate: f32,
}
```

- **BrownNoise** (−6dB/octave): integrated white noise, good for low rumble.
  `state += white() * step; state *= 0.999;`
- **VelvetNoise** (sparse impulse train): random ±1 impulses at a given density.
  Used in reverb excitation and efficient string excitation (Välimäki 2004).
  Perceptually similar to white noise but with far fewer non-zero samples.

### NoiseExciter struct

```rust
pub enum NoiseColor { White, Pink, Brown, Velvet }

pub struct NoiseExciter {
    white: NoiseGen,
    pink: Option<PinkNoise>,
    brown: Option<BrownNoise>,
    velvet: Option<VelvetNoise>,
    color: NoiseColor,
    filters: Vec<BiquadFilter>,      // cascaded filter bank
    envelope_samples: usize,         // 0 = continuous
    envelope_pos: usize,
}

impl NoiseExciter {
    // Continuous mode: generate 1 filtered noise sample
    pub fn next_sample(&mut self) -> f32;

    // Burst mode: fill a slice with shaped, filtered noise
    pub fn fill_burst(&mut self, buf: &mut [f32], velocity: f32, window: Window);

    // Block mode: fill N samples into a buffer
    pub fn fill_block(&mut self, buf: &mut [f32]);

    // Presets
    pub fn guitar_pluck(sample_rate: f32) -> Self;   // White, spatial shaping
    pub fn piano_hammer(register: PianoRegister, sample_rate: f32) -> Self;
    pub fn snare_wire(sample_rate: f32) -> Self;      // White → BP 3.5k + HP 1.5k
    pub fn rain_wash(sample_rate: f32) -> Self;       // Pink pair → LP + HP
    pub fn wind_source(sample_rate: f32) -> Self;     // Pink pair + white
}

pub enum Window { Hann, Tukey(f32), Pluck { position: f32 } }
```

### Refactor targets
- `guitar.rs`: replace inline noise burst with `NoiseExciter::guitar_pluck()`
- `piano.rs`: replace inline noise + hammer filter with `NoiseExciter::piano_hammer()`
- `drums/snare.rs`: replace per-sample noise + filters with `NoiseExciter::snare_wire()`
- `drums/hihat.rs`: replace per-sample noise + filters with configured `NoiseExciter`
- `rain.rs`: replace ambient noise sources with `NoiseExciter::rain_wash()`

---

## Part 3: process_block() on Instrument Trait

### Change to trait

```rust
pub trait Instrument: Send + Sync {
    fn note_on(&mut self, note: u8, velocity: f32);
    fn note_off(&mut self, note: u8);
    fn process(&mut self) -> f32;
    fn name(&self) -> &str;
    fn set_sample_rate(&mut self, rate: f32);

    /// Process a block of samples. Default calls process() N times.
    fn process_block(&mut self, output: &mut [f32]) {
        for sample in output.iter_mut() {
            *sample = self.process();
        }
    }
}
```

### Player changes

```rust
// Before (per-sample):
let sample = instrument.process();

// After (block-based):
const BLOCK_SIZE: usize = 64;
let mut block = [0.0f32; BLOCK_SIZE];
instrument.process_block(&mut block);
// Then mix block into output
```

The Player accumulates events per block boundary, triggers note_on/note_off
at the start of each block, then calls `process_block()`. This is a standard
approach used by most audio engines (JUCE, VST, etc.).

### Block-aware Player loop
```
while !done:
    determine events in next 64-sample window
    for each track:
        trigger note_on/note_off for events in this window
        instrument.process_block(&mut block_buf)
        apply track EQ to block_buf (block-wise)
        mix into output block
    apply master EQ to output block
    soft_clip output block
    emit output block
```

### Which instruments benefit from block override?
- **SynthLead**: inner oscillator loop is trivially vectorizable
- **Wind/Rain**: noise generation + filtering is a tight loop
- **Drums**: individual drum process loops are simple arithmetic
- **Effects (Reverb, Delay)**: comb/allpass loops vectorize well

Feedback-heavy instruments (Guitar, Piano, BowedString) gain less from
block processing because each sample depends on the previous. They can
still use the default per-sample fallback.

---

## Part 4: PolyphonicInstrument<V>

Generic wrapper that handles voice allocation, summing, effect chain,
and clamping — eliminating ~200 lines of duplication.

### Location
`src/synth/polyphonic.rs` (new file)

### API

```rust
pub trait Voice {
    fn note_on(&mut self, note: u8, velocity: f32);
    fn note_off(&mut self);
    fn process(&mut self) -> f32;
    fn is_active(&self) -> bool;
}

pub struct PolyphonicInstrument<V: Voice> {
    voices: Vec<V>,
    voice_alloc: VoiceAllocator,
    effect_chain: EffectChain,
    gain: f32,                    // post-sum scaling
    inst_name: String,
    sample_rate: f32,
}

impl<V: Voice> PolyphonicInstrument<V> {
    pub fn new(voices: Vec<V>, gain: f32, name: &str) -> Self;
    pub fn with_effects(self, chain: EffectChain) -> Self;
}

impl<V: Voice + Send + Sync> Instrument for PolyphonicInstrument<V> {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let idx = self.voice_alloc.note_on(note, velocity);
        self.voices[idx].note_on(note, velocity);
    }

    fn note_off(&mut self, note: u8) {
        for idx in self.voice_alloc.note_off(note) {
            self.voices[idx].note_off();
        }
    }

    fn process(&mut self) -> f32 {
        let sum: f32 = self.voices.iter_mut()
            .filter(|v| v.is_active())
            .map(|v| v.process())
            .sum();
        let scaled = sum * self.gain;
        self.effect_chain.process(scaled).clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str { &self.inst_name }
    fn set_sample_rate(&mut self, rate: f32) { self.sample_rate = rate; }
}
```

### Refactor targets

| Current | Becomes |
|---|---|
| `SynthLead` (16 voices + VoiceAllocator + EffectChain) | `PolyphonicInstrument<SynthVoice>` |
| `BowedStringEnsemble` (8 voices + VoiceAllocator + EffectChain) | `PolyphonicInstrument<BowedStringVoice>` |
| `Piano` (16 voices + manual allocation) | `PolyphonicInstrument<PianoKey>` |
| `Guitar` (6 strings + manual allocation) | `PolyphonicInstrument<GuitarString>` |
| `LeafDrop` (8 voices + manual allocation) | `PolyphonicInstrument<LeafImpact>` |

Each instrument's inner voice type just needs to implement the `Voice` trait.
The outer boilerplate (allocation, summing, effects, clamping) disappears.

---

## Part 5: Additional Signal Processing Patterns

### Velvet Noise for Reverb (Välimäki et al. 2004)
Replace Schroeder comb filter excitation with velvet noise convolution.
Velvet noise = sparse ±1 impulse train. Reverb becomes a simple multiply-add
over the impulse positions — much cheaper than 4 comb filters for short decays.

### Block-wise Filter Processing
`BiquadFilter::process_block(&mut self, buf: &mut [f32])` — process an entire
buffer in a tight loop. The compiler can auto-vectorize the inner loop since
filter state is sequential (no branching).

### Interpolated Parameter Changes
When filter cutoff or volume changes mid-block, linearly interpolate across
the block to avoid zipper noise:
```rust
fn process_block_with_param(&mut self, buf: &mut [f32], start_cutoff: f32, end_cutoff: f32) {
    for (i, sample) in buf.iter_mut().enumerate() {
        let t = i as f32 / buf.len() as f32;
        let cutoff = start_cutoff + (end_cutoff - start_cutoff) * t;
        self.set_cutoff(cutoff);
        *sample = self.process(*sample);
    }
}
```

---

## Implementation Order

1. `PhaseAccumulator` — smallest change, immediately useful
2. `NoiseExciter` + BrownNoise + VelvetNoise — new noise infrastructure
3. `process_block()` on Instrument trait — backwards-compatible addition
4. Block-aware Player — change the playback loop
5. `Voice` trait + `PolyphonicInstrument<V>` — biggest refactor
6. Migrate instruments to use new abstractions (one at a time)
7. Block-optimized `process_block()` overrides for SynthLead, Wind, Drums
8. Verify: `cargo check`, play all instruments, compare audio quality

Each step compiles and works independently. No big-bang rewrite.

---

## Risk Assessment

| Change | Risk | Mitigation |
|---|---|---|
| PhaseAccumulator | Low | Pure extraction, same math |
| NoiseExciter | Low-Medium | New code, but instruments can adopt incrementally |
| process_block() trait | Low | Default impl = no behavior change |
| Block Player | Medium | Event timing quantized to block boundaries (1.45ms) |
| PolyphonicInstrument | Medium-High | Type system complexity, voice lifetime management |

The block boundary quantization (64 samples = 1.45ms) is imperceptible for
musical timing. Professional DAWs (Ableton, Logic) use 64-512 sample blocks.
