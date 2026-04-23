# Phys-Piano & Phys-Violin Structural Fix

> Date: 2026-04-22
> Status: Approved
> Goal: Fix harsh/noisy output from PhysPiano and PhysViolin by restructuring internal gain staging, adding anti-aliasing, and calibrating modal banks against real instrument spectra.

## Problem Statement

Latest commit `d0b45d5` replaced `InstrumentType::Piano` with `PhysPianoInstrument` and added `PhysViolinInstrument`. Both produce harsh, noisy audio:

| Metric | Piano | Violin | Expected |
|--------|-------|--------|----------|
| RMS | 0.485 | 0.770 | 0.05-0.15 |
| Zero-crossing rate | 3046 Hz | 4957 Hz | ~1000-2000 Hz |
| Attack peak (10ms) | 0.998 | 0.073 | 0.1-0.3 |

Root causes:
- OUTPUT_GAIN = 5000 (piano) / 800 (violin) amplifies numerical noise
- No anti-aliasing on nonlinear sections (hammer force, bow friction)
- Modal bank gains not energy-normalized
- Piano DIRECT_MIX = 0.82 bypasses soundboard filtering
- Piano PREEMPH_GAIN_DB = 10 dB too aggressive
- Violin FRICTION_STEEPNESS = 80 creates broadband harmonics
- Violin bridge hill modes too narrow (high Q) and too loud

## Section 1: Stage-by-Stage Unity Gain

### Problem
Both models use tiny internal signals amplified by massive OUTPUT_GAIN at the end. Any numerical noise gets amplified equally.

### Solution
Each processing stage outputs peak ~1.0. Remove OUTPUT_GAIN constants. Add per-stage normalization computed at construction time.

**Piano signal chain (normalized):**
```
Hammer force    -> / (K_static * max_compression^p)     -> [-1, 1]
String output   -> already bounded by delay line energy  -> [-1, 1]
Soundboard      -> / sqrt(sum(gain_i^2 * Q_i / f_i))    -> [-1, 1]
Mix             -> weighted sum, peak ~ 1.0
Output trim     -> x0.5~2.0 (replaces x5000)
```

**Violin signal chain (normalized):**
```
Bow friction    -> / max(dv * exp(-a*dv^2))              -> [-1, 1]
String output   -> already bounded by waveguide energy   -> [-1, 1]
Body modal      -> / sqrt(sum(gain_i^2 * Q_i / f_i))    -> [-1, 1]
Mix             -> weighted sum, peak ~ 1.0
Output trim     -> x0.5~2.0 (replaces x800)
```

### Implementation
- Delete `OUTPUT_GAIN` from `piano.rs` and `violin.rs`
- Add `NormalizationContext` struct computed in `new()`:
  - `hammer_normalizer = 1.0 / (K_max * delta_max^p_max)` based on ff velocity
  - `modal_normalizer = 1.0 / sqrt(sum(gain_i^2 * Q_i / f_i))` based on impulse energy
  - `friction_normalizer = 1.0 / max_friction_force` (violin)
- Replace tanh saturation with cubic soft-knee limiter (see Section 6)

## Section 2: 2x Oversampling on Nonlinear Sections

### Problem
Nonlinear functions produce harmonics above Nyquist that fold back as metallic aliasing noise.

**Piano:** `k_eff * compression.powf(p_eff)` with p_eff 2.0-4.0
**Violin:** `dv * exp(-80 * dv^2)` with steep stick-slip transition

### Solution
2x oversampling only around the nonlinear computation (not the whole model).

```
1. Upsample input 2x (linear interpolation - sufficient for band-limited inputs)
2. Compute nonlinearity @ 88.2 kHz (2 samples per original)
3. Lowpass @ 20 kHz (1-pole filter)
4. Decimate 2x back to 44.1 kHz
```

### Implementation
Add `Oversampler2x` to `phys-core`:
```rust
pub struct Oversampler2x {
    prev_in: f64,      // for linear interpolation
    lp_state: f64,     // 1-pole lowpass state
    lp_coeff: f64,     // precomputed for cutoff @ Nyquist
}

impl Oversampler2x {
    pub fn new(sample_rate: f64) -> Self;

    /// Process a nonlinear function with 2x oversampling.
    /// `input`: current sample
    /// `f`: the nonlinear function to apply
    /// Returns: anti-aliased output at original sample rate
    pub fn process<F: Fn(f64) -> f64>(&mut self, input: f64, f: F) -> f64;
}
```

Used in `Hammer::process_one()` and `BowExciter::process_one()`.

**Cost:** ~15-20 FLOP per sample per nonlinearity. Acceptable.

**Why not 4x:** Hammer contact lasts ~5ms (limited bandwidth). Bow friction's `exp(-ax^2)` approaches 0 for `|x|>0.2`. 2x pushes audible aliasing above 22 kHz.

## Section 3: Modal Bank Energy Normalization

### Problem
Piano 50 soundboard modes: raw gain sum ~12.7, but SOUNDBOARD_MIX = 0.18 → effective contribution 2.3. Meanwhile DIRECT_MIX = 0.82 passes unfiltered bridge force.

Violin 24 body modes: bridge hill modes 17-18 (2700-3000 Hz) are the loudest (gain 0.38, 0.42) with high Q (8-10), creating harsh formant spikes instead of a gentle projection bump.

### Solution
Add energy normalization to `ModalBank`:

```rust
impl ModalBank {
    pub fn new_normalized(modes: &[(f64, f64, f64)], sample_rate: f64) -> Self {
        let total_energy: f64 = modes.iter()
            .map(|&(f, q, g)| g * g * q / f)
            .sum();
        let normalizer = 1.0 / total_energy.sqrt();
        // Scale all mode gains by normalizer before constructing biquads
    }
}
```

**Piano soundboard mix rebalance:**
```
DIRECT_MIX:     0.82 -> 0.25
SOUNDBOARD_MIX: 0.18 -> 0.75
```
Real pianos: you hear soundboard radiation, not direct string vibration.

**Piano soundboard HF rolloff:**
```
HF_ROLLOFF_EXP: 0.5 -> 1.0
```
`(1800/f)^1.0` gives -12.9 dB @ 8 kHz (vs -6.5 dB with exponent 0.5). Real soundboard HF radiation efficiency drops faster.

**Violin body modes: bridge hill reshape:**

| Mode | Freq | Q (old->new) | Gain (old->new) |
|------|------|--------------|-----------------|
| 15 | 2000 Hz | 6->5 | 0.22->0.18 |
| 16 | 2300 Hz | 7->5 | 0.30->0.22 |
| 17 | 2700 Hz | 8->6 | 0.38->0.25 |
| 18 | 3000 Hz | 10->6 | 0.42->0.28 |
| 19 | 3300 Hz | 8->5 | 0.35->0.22 |
| 20 | 3700 Hz | 6->4 | 0.25->0.16 |

Bridge hill total reduced ~5 dB with wider Q. Result: gentle 2-4 kHz bump for projection, not harsh resonance peaks.

## Section 4: Piano Pre-emphasis & Direct Mix

### Problem
`PREEMPH_GAIN_DB = 10.0` boosts everything above 2xf0 by +10 dB before string injection. Combined with DIRECT_MIX = 0.82, harsh HF energy passes directly to output.

### Solution
- `PREEMPH_GAIN_DB`: 10.0 -> **4.0 dB**
- Pre-emphasis shelf frequency: 2xf0 -> **3xf0** (leave fundamental and 2nd harmonic untouched)
- Combined with Section 3's DIRECT_MIX 0.82->0.25: HF energy path doubly attenuated

### Expected Effect
- Attack clarity preserved (4 dB boost + soundboard presence modes)
- No harsh HF spikes
- Spectral centroid: ~3 kHz -> ~1.5 kHz (closer to real piano)

## Section 5: Violin Bow & Body Tuning

### Bow Friction
- `FRICTION_STEEPNESS`: 80 -> **25** (MSW 1983 suggests 10-30; wider stick-slip transition = fewer harmonics)
- Velocity smoothing ratio: 0.7/0.3 -> **0.5/0.5** (stronger lowpass, pairs with reduced steepness)
- Combined with Section 2's 2x oversampling: remaining nonlinear harmonics don't alias

### Body Filters
- `BODY_FILTER_CUTOFF`: 8000 -> **5500 Hz** (real violin energy drops fast above 5-6 kHz)
- `DEFAULT_BRIGHTNESS_CUTOFF`: 6000 -> **4500 Hz** (brightness=0.5 maps to more natural timbre)
- `MIN_BRIGHTNESS_CUTOFF`: 2000 Hz (unchanged)
- `MAX_BRIGHTNESS_CUTOFF`: 12000 -> **8000 Hz**

## Section 6: Output Stage & Verification

### Soft-Clip Replacement

Replace `(x * 0.25).tanh() * 4.0` with cubic soft-knee limiter:

```rust
fn soft_clip(x: f64) -> f64 {
    if x.abs() <= 1.0 {
        x  // fully transparent
    } else if x.abs() <= 2.0 {
        let sign = x.signum();
        let ax = x.abs();
        sign * (ax - (ax - 1.0).powi(3) / 3.0)
    } else {
        x.signum() * 4.0 / 3.0  // hard limit
    }
}
```

Zero distortion at signal <= 1.0. Only activates on overload. With correct gain staging, this should rarely engage.

### Verification Strategy

**Automated checks (integration tests):**

| Test | Piano C4 mf | Violin A4 mf |
|------|-------------|---------------|
| Peak | < 0.8 | < 0.8 |
| RMS | 0.05-0.20 | 0.05-0.20 |
| ZCR | < 2000 Hz | < 3000 Hz |

**Spectral calibration (piano vs Salamander):**
- Use `phys-measure` LSD on C4 single note
- Target LSD < 15 dB
- Spectral centroid 500-1500 Hz

**Spectral targets (violin, from literature):**
- Spectral centroid: 1000-2500 Hz (depends on bow position)
- Bridge hill peak: +5~8 dB @ 2.5-3.5 kHz (relative to 1 kHz)
- HF rolloff: -12 dB/oct above 5 kHz

**Listening test:** Export WAV after each step, user approval before proceeding.

## Files to Modify

**phys-core (shared):**
- `crates/phys-core/src/modal.rs` — add `new_normalized()`
- `crates/phys-core/src/exciter.rs` — FRICTION_STEEPNESS, velocity smoothing, 2x oversample
- New: `crates/phys-core/src/oversample.rs` — `Oversampler2x`

**phys-piano:**
- `crates/phys-piano/src/piano.rs` — delete OUTPUT_GAIN, add NormalizationContext, use soft_clip
- `crates/phys-piano/src/coupled_strings.rs` — PREEMPH_GAIN_DB 10->4, shelf freq 2x->3x
- `crates/phys-piano/src/hammer.rs` — add 2x oversampling around force computation
- `crates/phys-piano/src/soundboard.rs` — DIRECT_MIX 0.82->0.25, SOUNDBOARD_MIX 0.18->0.75, HF_ROLLOFF_EXP 0.5->1.0, use new_normalized()

**phys-violin:**
- `crates/phys-violin/src/violin.rs` — delete OUTPUT_GAIN, add NormalizationContext, body filter cutoffs, use soft_clip
- `crates/phys-violin/src/body.rs` — bridge hill Q/gain reshape, use new_normalized()
- `crates/phys-violin/src/bowed_string.rs` — velocity smoothing ratio

**Bloop wrapper (no structural changes needed):**
- `src/synth/phys_piano_instrument.rs` — may remove presence EQ (soundboard now handles it)
- `src/synth/phys_violin_instrument.rs` — no changes expected

## Build Order

1. `Oversampler2x` in phys-core (no dependencies)
2. `ModalBank::new_normalized()` in phys-core (no dependencies)
3. `soft_clip()` utility in phys-core (no dependencies)
4. Piano gain normalization + pre-emphasis + soundboard mix (Sections 1, 3, 4)
5. Piano hammer oversampling (Section 2)
6. Violin gain normalization + body tuning (Sections 1, 3, 5)
7. Violin bow oversampling + friction fix (Sections 2, 5)
8. Verification tests (Section 6)
9. WAV export + listening test
