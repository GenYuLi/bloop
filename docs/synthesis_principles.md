# Synthesis Principles

A reference for every sound engine in Bloop: the physics behind each instrument
and natural soundscape, the DSP algorithms that model them, and the key
parameters that shape the result.

---

## 1. Overview: Physical Modelling vs Sampling

Traditional samplers record real instruments and play back snippets.
Physical modelling synthesizers solve (simplified) equations of physics
in real-time. Bloop uses physical modelling throughout:

| Approach | Pros | Cons |
|----------|------|------|
| Sampling | Photorealistic timbre, low CPU | Large memory, limited expression |
| Physical modelling | Tiny memory, infinite expression, responds to dynamics | Higher CPU, requires careful tuning |

Every instrument in Bloop is a physical model. No audio samples are baked in
(except the optional `Sampler` instrument which loads user-provided files).

---

## 2. DSP Foundations

### 2.1 Delay Lines

A ring buffer that stores N samples and outputs them N samples later.
Fundamental to any vibrating-string model (Karplus-Strong, waveguide).

**Fractional delay** — when the desired period isn't an integer number of
samples, linear interpolation between adjacent buffer slots corrects the
pitch. Without this, high notes would be badly out of tune.

```
period_samples = sample_rate / frequency
int_part  = floor(period_samples)
frac_part = period_samples - int_part

output = buffer[read] * (1 - frac) + buffer[read - 1] * frac
```

### 2.2 Filters

| Type | Transfer function | Use in Bloop |
|------|-------------------|-------------|
| One-pole LP | `y[n] = (1-a)x[n] + a*y[n-1]` | String damping (guitar, piano) |
| Biquad LP/HP/BP | Second-order IIR (Audio EQ Cookbook) | Hammer shaping, body resonance, spectral shaping |
| Biquad Peaking | Parametric EQ bell | Per-track and master EQ |
| Allpass | `y[n] = a*x[n] + x[n-1] - a*y[n-1]` | Piano string dispersion |

**Allpass filters** pass all frequencies at equal amplitude but shift their
phase. In a feedback loop (like a piano string delay line), this phase shift
makes higher harmonics arrive at slightly different times, producing
**inharmonicity** — the characteristic metallic shimmer of piano strings.

### 2.3 Envelopes

Most Bloop voices use simple exponential decay:

```
amplitude = e^(-decay_rate * t)
```

This models the natural energy loss in vibrating systems.
Some instruments (kick drum, water drop) use pitch envelopes too, sweeping
frequency over time.

### 2.4 Noise Sources

- **White noise** — flat spectrum, equal energy per frequency. LCG-based PRNG
  (`state = state * 1664525 + 1013904223`). Used for excitation bursts,
  snare wire, hi-hat metallic texture.
- **Pink noise** — -3 dB/octave rolloff (Voss-McCartney algorithm, 16 rows).
  Closer to natural sounds. Used for wind, rain ambient wash, vegetation.

---

## 3. Guitar — Extended Karplus-Strong

**Physical basis**: A plucked string vibrates at its fundamental frequency
determined by length, tension, and mass. Energy gradually dissipates,
with high frequencies decaying faster than low ones.

**Algorithm**: Karplus-Strong (1983) discovered that a noise-filled delay
line with a simple averaging filter in the feedback path naturally produces
a plucked-string sound.

```
                    ┌──────────────────────┐
  noise burst  ──►  │     Delay Line       │ ──► output
                    │  (period = sr/freq)   │
                    └──────────┬───────────┘
                               │
                         ┌─────▼─────┐
                         │  y = 0.5  │  ← two-point average
                         │ (x+x[-1]) │
                         └─────┬─────┘
                               │
                         ┌─────▼─────┐
                         │  OnePole  │  ← frequency-dependent damping
                         │  LP filter│
                         └─────┬─────┘
                               │
                          feedback × 0.9997

```

**Bloop extensions**:

- **Fractional delay interpolation** — accurate pitch at all frequencies
- **Shaped excitation** — pluck position at 1/7 of string length creates
  the characteristic guitar brightness (suppresses 7th harmonic)
- **Body resonance** — 3 bandpass filters (100 Hz, 250 Hz, 450 Hz)
  model the acoustic guitar body cavity
- **6-voice polyphony** with voice stealing
- **Configurable KS blend** — asymmetric two-point average (0.55/0.45 default)
  gives slightly brighter tone than standard 0.5/0.5

**Key parameters** (all editable via the parameter system):

| Parameter | Default | Range | Description |
|-----------|---------|-------|-------------|
| `output_gain` | 0.5 | 0.1-1.0 | Output volume scaling |
| `feedback` | 0.9997 | 0.990-0.9999 | String energy retention per sample |
| `brightness` | 0.5 | 0.0-1.0 | Excitation spectral brightness |
| `body_mix` | 1.0 | 0.0-1.0 | 1.0=acoustic body, 0.0=dry strings (electric) |

- Damping coefficient: 0.02-0.08 (scales with pitch — lower = longer sustain)
- Pluck position: 0.14 (1/7 of string length)
- Deactivation: sample_count > 4000 && amplitude < 0.00001

---

## 4. Piano — Commuted Waveguide Synthesis

**Physical basis**: A piano hammer strikes 1-3 steel strings per key.
The strings vibrate through a bridge into a large wooden soundboard.
Steel strings have finite stiffness, causing higher partials to be
slightly sharp (inharmonicity).

**Algorithm**: Smith & Van Duyne (1995) — Commuted Waveguide Synthesis.

The key insight: in a linear system, convolution order can be exchanged.

```
Traditional:  excitation → string → soundboard → output
                                    (expensive)

Commuted:     (excitation * soundboard_IR) → string → output
              └──── pre-baked ────────────┘   (cheap)
```

The expensive soundboard resonance is "baked" into the excitation signal
at note-on time. Each string then only needs a delay line + simple filters,
making polyphony practical.

### Signal flow per string

```
noise burst ──► hammer LP ──► soundboard BP×3 ──► delay line
                (velocity     (80/200/500 Hz)        │
                 × brightness)                       │ read
                                                     ▼
                                          dispersion allpass
                                                     │
                                              loss filter (OnePole)
                                                     │
                                              feedback × 0.99985
```

### Multi-string unison & beating

Each piano key has 1-3 strings, detuned by ±1.5 cents:

| Register | MIDI range | Strings | Detune |
|----------|-----------|---------|--------|
| Bass (A0-B2) | 21-47 | 1 wound | 0 cents |
| Tenor (C3-B3) | 48-59 | 2 (bichord) | ±1.5 cents |
| Mid (C4-B5) | 60-83 | 3 (trichord) | -1.5, 0, +1.5 cents |
| Treble (C6-C8) | 84-108 | 3 (trichord) | -1.5, 0, +1.5 cents |

The slight detuning produces a characteristic slow beating (chorus effect)
that gives the piano its singing quality.

### Register-dependent parameters

| Parameter | Bass | Tenor | Mid | Treble |
|-----------|------|-------|-----|--------|
| Dispersion (allpass a) | -0.70 | -0.50 | -0.30 | -0.10 |
| Loss coefficient | 0.005 | 0.012 | 0.020 | 0.045 |
| Hammer cutoff (pp-ff) | 500-1500 Hz | 1000-2500 Hz | 1500-3500 Hz | 2000-5000 Hz |
| Excitation duration | 5 ms | 4 ms | 3 ms | 2 ms |
| Soundboard weights | 0.35/0.30/0.20/0.55 direct | (same) | (same) | (same) |

- **Dispersion**: thick bass strings have high stiffness → large inharmonicity.
  Thin treble strings are nearly ideal → low inharmonicity.
- **Loss**: reduced coefficients for longer sustain; bass strings sustain for 20+ seconds.
- **Hammer hardness**: fortissimo (high velocity) raises the cutoff → brighter,
  more harmonic-rich tone. Pianissimo lowers it → mellow, fewer harmonics.
- **Brightness**: a global brightness control (0=mellow, 1=bright) scales the
  hammer cutoff by 0.5x to 1.5x, affecting the tonal colour independently
  of velocity.

**Editable parameters**:

| Parameter | Default | Range | Description |
|-----------|---------|-------|-------------|
| `output_gain` | 0.40 | 0.1-1.0 | Output volume scaling |
| `brightness` | 0.5 | 0.0-1.0 | Hammer cutoff multiplier |

- String normalization: `/ sqrt(count)` preserves more energy than linear division
- Feedback per sample: 0.99985 (string energy retention)
- Deactivation: sample_count > 8000 && amplitude < 0.000005

### Damper & sustain

- `note_off` → damper falls → loss coefficient jumps to 0.7 → rapid decay
- Sustain pedal → `note_off` is deferred → strings ring freely

### Polyphony

16 voices with voice stealing (oldest voice recycled first).

---

## 5. Drum Kit — Modal Synthesis & Noise Shaping

Drums are modelled as combinations of resonant modes (decaying sinusoids)
and shaped noise bursts.

### 5.1 Kick Drum

**Physical basis**: A large membrane (22" head) struck by a beater.
The air-loaded membrane produces a fundamental that drops from ~150 Hz
at impact to ~50 Hz as the head relaxes.

**Algorithm**:
- Sine oscillator with exponential pitch sweep: `f(t) = 150 * e^(-30t) + 50`
- Sub-harmonic at 0.5x frequency adds weight
- White noise click transient (80 ms decay) for beater impact
- Tanh soft saturation for warmth

### 5.2 Snare Drum

**Physical basis**: Two membranes with wire snares stretched across the
bottom head. The top head has drum-like resonant modes; the snares
add a bright, noisy sizzle.

**Algorithm**:
- 3 inharmonic body modes: 180 Hz, 330 Hz, 500 Hz
- Slight pitch sweep (+20% → nominal) in first 10 ms
- Filtered white noise for snare wires: BP @ 3.5 kHz + HP @ 1.5 kHz

### 5.3 Hi-Hat

**Physical basis**: Two cymbals clamped together. The contact between
curved metal surfaces produces dense, inharmonic modes.

**Algorithm**:
- 6 inharmonic sinusoidal modes (base 1047 Hz, ratios: 1.0, 1.342, 1.616,
  1.997, 2.320, 2.715)
- Squared-sine waveshaping for metallic "crunch"
- BP noise @ 8 kHz + HP @ 6 kHz
- Closed (60 ms) vs open (8 ms initial, long tail) decay modes

### 5.4 Crash Cymbal

**Physical basis**: A freely vibrating disc of hammered bronze.
Higher modes decay first, producing the characteristic "shimmer to dark"
evolution.

**Algorithm**:
- 6 modes with independent per-mode decay rates
  (base 340 Hz, ratios: 1.0, 1.483, 2.806, 4.127, 5.654, 7.501)
- Per-mode decay: 1.5, 2.0, 3.0, 5.0, 8.0, 12.0 ms
- HP shimmer noise @ 4 kHz

---

## 6. Water Drop — Minnaert Bubble Resonance

**Physical basis**: When a drop hits water, an air bubble is trapped and
oscillates. Minnaert (1933) showed the resonant frequency is inversely
proportional to bubble radius: `f = 3.26 / r` (in metres, giving kHz).

As the bubble rises, its radius changes, producing a characteristic
downward frequency chirp.

**Algorithm**:
- Sinusoidal oscillator with quadratic frequency sweep (0.6x → 1.0x base)
- Exponential amplitude decay
- Bandpass filter (Q=3.0) at resonant frequency
- Secondary ripple at 1.3x frequency (40-80 ms delayed) models bounce-back
- Duration: 50-200 ms, inversely scaled with base frequency

---

## 7. Rain — Poisson-Process Drop Ensemble

**Physical basis**: Natural rainfall is a stochastic process where individual
drops arrive at random intervals following a Poisson distribution. Each drop
is an independent acoustic event; the ensemble creates the familiar "wash."

**Algorithm**:
- Individual drops: Water Drop synth instances triggered at Poisson-distributed
  intervals with randomized pitch
- Inter-arrival time: `-ln(U) * mean_interval` (exponential distribution)
- Drop rate: 5-80 drops/second (scales as intensity^2)
- Ambient wash: pink noise → LP @ 4 kHz → HP @ 200 Hz (15% of intensity)

---

## 8. Wind — Turbulent Flow Noise Model

**Physical basis**: Wind noise originates from turbulent airflow. Kolmogorov's
theory predicts the energy spectrum of turbulence follows a -5/3 power law.
Pink noise (-3 dB/octave) is a practical approximation.

**Algorithm**:
- Pink/white noise blend (ratio adapts to intensity)
- 3-band spectral shaping:
  - LP @ 400-3400 Hz (scales with wind speed)
  - BP "whoosh" @ 200-800 Hz center
  - HP for high-frequency whistle
- Gust modulation: slow sine LFO (0.15 Hz) + random walk perturbation
- Gust depth: 40% amplitude modulation

Wind speed controls both spectral content (higher speed = more HF energy)
and amplitude.

---

## 9. Raindrop on Leaf — Thin Plate Modal Synthesis

**Physical basis**: A leaf is a thin, curved membrane. When struck by a
raindrop, it vibrates in several inharmonic modes determined by its shape,
size, and stiffness. After impact, the leaf flutters due to its low mass
and aerodynamic instability.

**Algorithm**:
- Impact transient: white noise burst (200 ms decay)
- 4 leaf vibration modes: 1200, 1850, 2700, 3900 Hz (thin-plate inharmonic
  ratios, scaled by note pitch as a "size" parameter)
- Mode decay times: 30, 45, 60, 75 ms (higher modes sustain longer in
  thin plates, unlike strings)
- Flutter modulation: 8-16 Hz amplitude wobble (leaf bouncing)
- Bandpass filter at fundamental mode (Q=0.8)

---

## 10. Vegetation Wind — Spectral Shaping & Aeolian Tones

**Physical basis**: Wind passing through vegetation produces sound whose
spectrum depends on the plant structure. Small leaves and blades produce
high-frequency rustling; large trunks and branches create low-frequency
whooshing. At certain wind speeds, vortex shedding around cylindrical
branches produces tonal "aeolian" whistles.

### 10.1 Grass

High-frequency rustling. Thousands of thin, light blades.
- Dominant energy: 2-8 kHz
- Fast flutter: 20 Hz (individual blades vibrating rapidly)
- Filter gains emphasize HP band

### 10.2 Leaves / Bush

Mid-frequency flutter. Broader, heavier leaves with more surface area.
- Dominant energy: 500-5000 Hz
- Medium flutter: 8 Hz
- Filter gains emphasize mid band with flutter modulation

### 10.3 Big Tree

Low-frequency whoosh. Large trunk and branches create turbulence at scale.
- Dominant energy: 100-1000 Hz
- Slow flutter: 3 Hz
- Filter gains emphasize LP band

### 10.4 Banyan Tree (榕樹)

Full-bandwidth response with aeolian tones. Aerial roots and dense canopy
create complex flow patterns.
- Full range: 200-4000 Hz
- Flutter: 12 Hz
- **Aeolian tones**: 3 whistling frequencies at 780, 1150, 1620 Hz (scaled
  by wind intensity), activated when intensity > 0.3
- The Strouhal number relates wind speed, obstacle diameter, and vortex
  frequency: `f = St * v / d` (St ≈ 0.2 for cylinders)

---

## 11. Synth Lead — Subtractive Synthesis

**Physical basis**: Subtractive synthesis starts with harmonically rich
waveforms (saw, square) and carves out the desired timbre by filtering away
unwanted frequencies — the opposite of additive synthesis.

**Algorithm**: Dual-oscillator subtractive synth with ADSR envelope.

```
osc1 (waveform @ freq) ──┐
                          ├── mix 50/50 ──► ADSR envelope ──► LP filter ──► effects
osc2 (waveform @ freq*detune) ─┘
```

### Oscillator detuning

The second oscillator is detuned by a configurable number of cents.
This creates a chorusing/thickening effect due to beating between the
two nearly-identical frequencies.

```
detune_ratio = 2^(cents / 1200)
osc2_freq = osc1_freq * detune_ratio
```

### Presets

| Preset | Waveform | ADSR | Filter | Effects | Character |
|--------|----------|------|--------|---------|-----------|
| Lead | Square | 0.01/0.1/0.7/0.3 | LP 3 kHz | Chorus + Delay | Bright, punchy |
| Bass | Saw | 0.005/0.1/0.8/0.1 | LP 800 Hz | — | Deep, warm |
| Pad | Saw | 0.3/0.2/0.6/1.0 | LP 2 kHz | Chorus + Reverb | Lush, slow |
| Chiptune | Square | 0.001/0.05/0.9/0.05 | LP 8 kHz | — | Sharp, 8-bit |

---

## 12. Electric Guitar — Pickup & Distortion

**Physical basis**: An electric guitar is a solid-body instrument where
string vibrations are converted to electrical signals by magnetic pickups.
The pickup emphasizes a resonant peak around 2-4 kHz (depending on pickup
type), and the signal is then processed through amplifiers and effects.

**Algorithm**: Karplus-Strong strings (with body_mix=0 to bypass acoustic
body resonance) → pickup EQ → cabinet LP → distortion → delay → reverb.

```
Guitar strings (KS, no body) ──► Pickup EQ (peaking 2.5 kHz, +8 dB)
                                            │
                                    ┌───────▼────────┐
                                    │  Cabinet LP     │
                                    │  5 kHz rolloff  │
                                    └───────┬────────┘
                                            │
                                    ┌───────▼────────┐
                                    │   Distortion    │
                                    │  tanh(x * 6.0)  │
                                    └───────┬────────┘
                                            │
                                    ┌───────▼────────┐
                                    │   Delay 350ms   │
                                    │   fb=0.25       │
                                    └───────┬────────┘
                                            │
                                    ┌───────▼────────┐
                                    │  Reverb d=1.2s  │
                                    └───────┬────────┘
                                            │
                                          output
```

### Single-coil pickup model

A peaking EQ filter at 2.5 kHz (Q=1.5, +8 dB) simulates the resonant
response of a single-coil pickup. Real pickups have an inductance L
and cable capacitance C that form a resonant circuit at:

```
f_res = 1 / (2π√(LC))
```

Typical values: L ≈ 3H, C ≈ 500pF → f_res ≈ 4 kHz for single-coil.
We use 2.5 kHz to model a slightly warmer pickup with longer cable.

### Cabinet simulation

Guitar amplifier speakers (typically 12" Celestion-type) have a natural
rolloff above 4-5 kHz. A Butterworth LP at 5 kHz removes the harsh
"fizz" that raw distortion produces. This is a critical difference
between real amplified guitar and naive digital distortion (Yeh et al., 2008).

---

## 13. Bowed String — Digital Waveguide Model

**Physical basis**: A bow drawn across a string maintains vibration through
a "stick-slip" mechanism. When the bow sticks to the string, both move
together; when the restoring force exceeds friction, the string slips and
snaps back. This alternation (Helmholtz motion) sustains the tone
continuously as long as the bow is in contact.

**Algorithm**: Smith (1986) digital waveguide bowed string.

```
         bow velocity
              │
              ▼
         ┌────────┐
    ┌───►│Friction│◄───┐
    │    │ curve  │    │
    │    └───┬────┘    │
    │        │ force   │
    │        ▼         │
  upper   inject    lower
  delay   into      delay
  line    both      line
  (nut)   lines    (bridge) ──► body resonance ──► output
    │                  │
    └── reflect ◄──────┘
```

### Nonlinear friction model (Friedlander approximation)

```
Δv = bow_velocity - string_velocity
friction(Δv) = bow_force * Δv * exp(-a * Δv²)
```

where `a ≈ 100` controls the friction curve shape. The peak of
`x * exp(-a*x²)` occurs at `x = 1/√(2a)` — this is the
maximum static friction before slip occurs.

### Violin body resonance

3 bandpass filters model the major resonance peaks:

| Frequency | Q | Gain | Physical origin |
|-----------|---|------|-----------------|
| 280 Hz | 3.0 | 0.35 | Air resonance (f-holes) |
| 580 Hz | 2.5 | 0.35 | Body plate mode |
| 1000 Hz | 2.0 | 0.20 | Bridge resonance |

### Ensemble

8-voice polyphony with chorus (rate 0.8 Hz, depth 2 ms) and
reverb (decay 2.0 s) for a lush string section sound.

---

## 14. Effects Chain

All new instruments include an optional built-in effects chain:
Distortion → Chorus → Delay → Reverb.

### 14.1 Distortion (Waveshaping)

Soft clipping via hyperbolic tangent:

```
output = tanh(input * drive)
```

`drive=1` is clean; `drive=20` is heavy distortion. A post-distortion
one-pole filter controls brightness (tone). The `tanh` function smoothly
limits the signal to ±1, producing even and odd harmonics.

### 14.2 Chorus (Modulated Delay)

A short delay line (~7 ms) whose read position is modulated by a sine LFO:

```
read_pos = base_delay + depth * sin(2π * rate * t)
```

The varying delay creates a detuned copy that, mixed with the dry signal,
produces a thickening/chorusing effect. Typical settings: rate 0.5-3 Hz,
depth 1-5 ms.

### 14.3 Delay (Feedback Echo)

A simple feedback delay line:

```
delayed = delay_line.read()
delay_line.write(input + feedback * delayed)
output = dry + wet * delayed
```

Feedback < 1.0 ensures the echoes decay; higher values produce longer
echo tails. Typical: 200-500 ms, feedback 0.2-0.5.

### 14.4 Reverb (Schroeder)

Classic Schroeder reverb architecture: 4 parallel comb filters feeding
2 series allpass filters.

```
input ──┬──► Comb 1 (1116) ──┐
        ├──► Comb 2 (1188) ──┤
        ├──► Comb 3 (1277) ──┼──► sum ──► Allpass 1 (225) ──► Allpass 2 (556) ──► output
        └──► Comb 4 (1356) ──┘
```

- **Comb filters**: create echo density. Prime-length delays avoid
  metallic coloration. Each comb includes a one-pole damping filter.
- **Allpass filters**: add diffusion (smear transients) without changing
  the spectral balance.
- Feedback is derived from decay time: `fb = exp(-3 * delay_time / decay)`

---

## 15. Common DSP Architecture

All instruments in Bloop implement the `Instrument` trait:

```rust
trait Instrument: Send + Sync {
    fn note_on(&mut self, note: u8, velocity: f32);
    fn note_off(&mut self, note: u8);
    fn process(&mut self) -> f32;
    fn name(&self) -> &str;
    fn set_sample_rate(&mut self, rate: f32);
    fn process_block(&mut self, output: &mut [f32]) { /* default: per-sample */ }

    // Parameter system (default impls return empty/error)
    fn params(&self) -> Vec<ParamDescriptor>;
    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String>;
    fn get_param(&self, id: &str) -> Option<f32>;
}
```

The parameter system allows runtime tweaking of instrument internals.
`ParamDescriptor` exposes id, name, range, default, step, and unit for each
parameter. The TUI InstrumentPanel reads these descriptors to build an
editable parameter list with progress bars and live preview.

The `Player` supports both sample-by-sample (`next_sample()` for TUI/real-time)
and block-based (`render_block()` with BLOCK_SIZE=64 for offline rendering).
Block processing reduces vtable call overhead by 64x and enables SIMD
vectorization in tight loops. The `Player` mixes all tracks, applies per-track
EQ (10-band graphic) and master EQ, then soft-clips the output.

For polyphonic instruments, the `PolyphonicInstrument<V: Voice>` generic
wrapper handles voice allocation, per-voice processing, summing, effect chain,
and output clamping — eliminating boilerplate across instruments.

---

## 16. Academic Analysis of Bloop's Implementation

### What we implement well

- **Karplus-Strong guitar**: Classic algorithm with fractional delay and
  body resonance. Matches the approach of Välimäki et al. (2006) and the
  original Karplus & Strong (1983). Our shaped excitation (pluck-point
  position at 1/7) follows Jaffe & Smith (1983).

- **Commuted piano**: Faithfully follows Smith & Van Duyne (1995). The key
  trade-off (baking soundboard IR into excitation) is correctly implemented.
  Our register-dependent dispersion follows Bank & Välimäki (2003).

- **Schroeder reverb**: The 4-comb + 2-allpass topology is the original
  Schroeder (1962) design. We add per-comb damping filters as proposed
  by Moorer (1979).

### Known limitations and future improvements

- **String excitation**: Our noise-burst excitation is simpler than the
  physical hammer-string interaction model of Chaigne & Askenfelt (1994).
  A proper felt-hammer model would improve piano attack realism.

- **Bowed string**: We use the Friedlander (1953) friction approximation
  rather than the more accurate hyperbolic model of McIntyre, Schumacher
  & Woodhouse (1983). The MSW model better captures the "bite" of
  bow attack at various contact points.

- **Distortion**: Our `tanh` waveshaping is a zero-memory nonlinearity.
  Real tube amplifiers exhibit asymmetric clipping and bias-dependent
  even harmonics (Yeh et al., 2008). Adding asymmetric soft-clipping
  and a simple tone stack would improve realism significantly.

- **Block processing**: Now implemented via `process_block()` with
  BLOCK_SIZE=64. The default implementation still calls `process()`
  per-sample; instruments can override for SIMD-optimized paths.
  Follows Pirkle (2019) recommendations.

- **Rain model**: Our Poisson process follows Ntalampiras (2014) for
  environmental sound synthesis. Adding surface-dependent impact spectra
  (e.g., asphalt vs. leaf vs. water) per Van den Doel et al. (2001)
  would improve realism.

---

## 17. References

### Foundational algorithms

1. Karplus, K. & Strong, A. (1983). "Digital Synthesis of Plucked-String
   and Drum Timbres." *Computer Music Journal*, 7(2), 43-55.

2. Jaffe, D. & Smith, J.O. (1983). "Extensions of the Karplus-Strong
   Plucked String Algorithm." *Computer Music Journal*, 7(2), 56-69.

3. Smith, J.O. (1986). "Efficient Simulation of the Reed-Bore and
   Bow-String Mechanisms." *Proc. International Computer Music
   Conference*, pp. 275-280.

4. Smith, J.O. (1992). "Physical Modeling Using Digital Waveguides."
   *Computer Music Journal*, 16(4), 74-91.

5. Smith, J.O. & Van Duyne, S.A. (1995). "Commuted Piano Synthesis."
   *Proc. International Computer Music Conference*, pp. 335-342.

### Physical acoustics

6. Minnaert, M. (1933). "On musical air-bubbles and the sounds of running
   water." *Philosophical Magazine*, 16(104), 235-248.

7. Friedlander, F.G. (1953). "On the oscillations of a bowed string."
   *Mathematical Proceedings of the Cambridge Philosophical Society*,
   49(3), 516-530.

8. Kolmogorov, A.N. (1941). "The Local Structure of Turbulence in
   Incompressible Viscous Fluid for Very Large Reynolds Numbers."
   *Doklady Akademii Nauk SSSR*, 30(4), 301-305.

9. Fletcher, N.H. & Rossing, T.D. (1998). *The Physics of Musical
   Instruments.* 2nd ed. Springer.

### Effects and signal processing

10. Schroeder, M.R. (1962). "Natural Sounding Artificial Reverberation."
    *Journal of the Audio Engineering Society*, 10(3), 219-223.

11. Moorer, J.A. (1979). "About This Reverberation Business."
    *Computer Music Journal*, 3(2), 13-28.

12. Yeh, D.T., Abel, J.S. & Smith, J.O. (2008). "Simulation of the
    Diode Limiter in Guitar Distortion Circuits by Numerical Solution
    of Ordinary Differential Equations." *Proc. DAFx*, pp. 197-204.

### Advanced string models

13. McIntyre, M.E., Schumacher, R.T. & Woodhouse, J. (1983). "On the
    oscillations of musical instruments." *Journal of the Acoustical
    Society of America*, 74(5), 1325-1345.

14. Chaigne, A. & Askenfelt, A. (1994). "Numerical Simulations of Piano
    Strings." *Journal of the Acoustical Society of America*, 95(2),
    1112-1118.

15. Bank, B. & Välimäki, V. (2003). "Robust Loss Filter Design for
    Digital Waveguide Synthesis of String Tones." *IEEE Signal Processing
    Letters*, 10(1), 18-20.

### Plucked string synthesis

16. Välimäki, V. et al. (2006). "Physical Modeling of Plucked String
    Instruments with Application to Real-Time Sound Synthesis."
    *Journal of the Audio Engineering Society*, 54(6), 477-497.

### Environmental sound synthesis

17. Van den Doel, K., Kry, P.G. & Bhatt, D. (2001). "FoleyAutomatic:
    Physically-Based Sound Effects for Interactive Simulation and
    Animation." *Proc. ACM SIGGRAPH*, pp. 537-544.

18. Ntalampiras, S. (2014). "Universal Background Model for Environmental
    Sound Classification." *Proc. IEEE ICASSP*, pp. 6324-6328.

### Textbooks

19. Cook, P.R. (2002). *Real Sound Synthesis for Interactive Applications.*
    A K Peters/CRC Press.

20. Pirkle, W.C. (2019). *Designing Audio Effect Plugins in C++.*
    2nd ed. Focal Press.

21. Smith, J.O. (2010). *Physical Audio Signal Processing.* W3K
    Publishing. Online: https://ccrma.stanford.edu/~jos/pasp/
