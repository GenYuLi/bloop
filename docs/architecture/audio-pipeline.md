# Audio Processing Pipeline

## Signal Flow

```
Song (tracks + events + tempo)
  |
  v
Player::new(song)
  |-- create_instrument(type, sample_rate) per track
  |-- Apply track.instrument_params via set_param()
  |-- Create GraphicEq per track
  +-- Create master GraphicEq

Player::next_sample(song)        <-- called 44,100 times/sec
  |
  |-- current_beat = sample / rate * tempo / 60
  |
  |-- For each track:
  |   |-- [AudioFile] -> read from buffer
  |   +-- [Instrument]
  |       |-- Trigger note_on/note_off by beat time
  |       |-- instrument.process() -> 1 sample
  |       |-- track EQ -> process(sample)
  |       +-- * track volume -> add to mix
  |
  |-- master EQ -> process(mix)
  +-- soft_clip(mix) -> output
```

**Key characteristic**: Everything is **sample-by-sample**. Each `process()` call
produces exactly one `f32`. There is no block-based path in the default implementation.

## Sample-by-Sample vs Block Processing

### Current: Sample-by-Sample

```
For each audio frame (44100 per second):
    For each track (N tracks):
        instrument.process() -> 1 sample     // N function calls per frame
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
- Function call overhead per sample (44,100 x N calls/sec)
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

The Instrument trait supports both with a default implementation:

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

## Common DSP Architecture

The `Player` supports both sample-by-sample (`next_sample()` for TUI/real-time)
and block-based (`render_block()` with BLOCK_SIZE=64 for offline rendering).
Block processing reduces vtable call overhead by 64x and enables SIMD
vectorization in tight loops. The `Player` mixes all tracks, applies per-track
EQ (10-band graphic) and master EQ, then soft-clips the output.

For polyphonic instruments, the `PolyphonicInstrument<V: Voice>` generic
wrapper handles voice allocation, per-voice processing, summing, effect chain,
and output clamping — eliminating boilerplate across instruments.

The parameter system allows runtime tweaking of instrument internals.
`ParamDescriptor` exposes id, name, range, default, step, and unit for each
parameter. The TUI InstrumentPanel reads these descriptors to build an
editable parameter list with progress bars and live preview.
