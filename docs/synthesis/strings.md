# String Instruments

## Acoustic Guitar — Extended Karplus-Strong with Physical Body Modeling

> DSL names: `guitar`, `acoustic_guitar` (both map to `AcousticGuitar`)

**Physical basis**: A plucked string vibrates at its fundamental frequency
determined by length, tension, and mass. Energy gradually dissipates,
with high frequencies decaying faster than low ones.

**Algorithm**: Karplus-Strong (1983) discovered that a noise-filled delay
line with a simple averaging filter in the feedback path naturally produces
a plucked-string sound.

```
                    +----------------------+
  noise burst  -->  |     Delay Line       | --> output
                    |  (period = sr/freq)   |
                    +----------+-----------+
                               |
                         +-----v-----+
                         |  y = 0.5  |  <-- two-point average
                         | (x+x[-1]) |
                         +-----+-----+
                               |
                         +-----v-----+
                         | Dispersion|  <-- allpass cascade (steel-string inharmonicity)
                         |  Allpass  |
                         +-----+-----+
                               |
                         +-----v-----+
                         |  OnePole  |  <-- frequency-dependent damping
                         |  LP filter|
                         +-----+-----+
                               |
                          feedback x 0.9997
                               |
                          +----v----+
                          |ModalBank|  <-- body resonance (100/250/450 Hz)
                          +---------+
```

**Bloop extensions**:

- **Fractional delay interpolation** — accurate pitch at all frequencies
- **Shaped excitation** — pluck position shapes the noise burst's amplitude
  envelope via `sin(π·pos/pluck_pos)`, controlling harmonic content
- **ModalBank body resonance** — parallel bandpass resonators (100 Hz, 250 Hz,
  450 Hz) model the acoustic guitar body cavity. Presets: `classical_guitar`
  (3 modes) and `dreadnought` (4 modes with extra brightness at 900 Hz)
- **Dispersion allpass** — cascaded first-order allpass filters that shift
  upper partial phases, modeling steel-string inharmonicity (higher harmonics
  become slightly sharp)
- **6-voice polyphony** with voice stealing
- **Configurable KS blend** — asymmetric two-point average (0.55/0.45 default)
  gives slightly brighter tone than standard 0.5/0.5
- **Real-time pitch bend and vibrato** — dynamic `read_at_fractional` offset
  modulates the effective delay length per sample without glitching

**Key parameters** (all editable via the parameter system):

| Parameter | Default | Range | Description |
|-----------|---------|-------|-------------|
| `output_gain` | 0.5 | 0.1-1.0 | Output volume scaling |
| `feedback` | 0.9997 | 0.990-0.9999 | String energy retention per sample |
| `brightness` | 0.5 | 0.0-1.0 | Excitation spectral brightness (0=dark/warm, 1=bright) |
| `body_mix` | 1.0 | 0.0-1.0 | 1.0=acoustic body, 0.0=dry strings (electric) |
| `pluck_pos` | 0.14 | 0.01-0.99 | Pluck position along string (0.14=1/7, bright; 0.5=midpoint, warm/hollow) |
| `dispersion_stages` | 0 | 0-16 | Number of allpass stages (0=nylon, 2-4=steel string) |
| `dispersion_coeff` | 0.5 | -0.99-0.99 | Allpass coefficient controlling inharmonicity strength |
| `body_type` | 0 | 0-1 | 0=classical guitar body, 1=dreadnought |
| `pitch_bend` | 0.0 | -12 to +12 | Real-time pitch shift in semitones |
| `vibrato_rate` | 0.0 | 0.0-10.0 | Vibrato LFO frequency (Hz) |
| `vibrato_depth` | 0.0 | 0.0-100.0 | Vibrato depth in cents (100 cents = 1 semitone) |

**Real-time pitch modulation**: `pitch_bend` and `vibrato_rate`/`vibrato_depth` are
applied per-sample by changing the effective read position in the KS delay buffer.
The buffer is pre-sized with 2.5 semitones of downward headroom so both upward and
downward pitch changes stay in range. Fractional-sample interpolation (`read_at_fractional`)
keeps the modulation smooth and artifact-free. The vibrato LFO advances in `process()`
and is summed with `pitch_bend` before being applied to all active strings.

Typical acoustic guitar settings:
```
@param brightness 0.25            # darker, woodier tone
@param feedback  0.9998           # slightly longer open-string sustain
@param body_mix  1.0              # full acoustic body resonance (default)
@param pluck_pos 0.17             # over soundhole (classical feel)
@param dispersion_stages 0        # nylon strings (no inharmonicity)
```

Steel-string preset:
```
@param brightness 0.6             # brighter attack
@param pluck_pos 0.14             # standard pick position
@param dispersion_stages 4        # steel-string inharmonicity
@param dispersion_coeff 0.3       # moderate inharmonicity
@param body_type 1                # dreadnought body
```

- Damping coefficient: 0.02-0.08 (scales with pitch — lower = longer sustain)
- Deactivation: sample_count > 4000 && amplitude < 0.00001

---

## Piano — Commuted Waveguide Synthesis

**Physical basis**: A piano hammer strikes 1-3 steel strings per key.
The strings vibrate through a bridge into a large wooden soundboard.
Steel strings have finite stiffness, causing higher partials to be
slightly sharp (inharmonicity).

**Algorithm**: Smith & Van Duyne (1995) — Commuted Waveguide Synthesis.

The key insight: in a linear system, convolution order can be exchanged.

```
Traditional:  excitation -> string -> soundboard -> output
                                      (expensive)

Commuted:     (excitation * soundboard_IR) -> string -> output
              +---- pre-baked ---------------+   (cheap)
```

The expensive soundboard resonance is "baked" into the excitation signal
at note-on time. Each string then only needs a delay line + simple filters,
making polyphony practical.

### Signal flow per string

```
noise burst --> hammer LP --> soundboard BPx3 --> delay line
                (velocity     (80/200/500 Hz)        |
                 x brightness)                       | read
                                                     v
                                          dispersion allpass
                                                     |
                                              loss filter (OnePole)
                                                     |
                                              feedback x 0.99985
```

### Multi-string unison & beating

Each piano key has 1-3 strings, detuned by +/-1.5 cents:

| Register | MIDI range | Strings | Detune |
|----------|-----------|---------|--------|
| Bass (A0-B2) | 21-47 | 1 wound | 0 cents |
| Tenor (C3-B3) | 48-59 | 2 (bichord) | +/-1.5 cents |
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

- **Dispersion**: thick bass strings have high stiffness -> large inharmonicity.
  Thin treble strings are nearly ideal -> low inharmonicity.
- **Loss**: reduced coefficients for longer sustain; bass strings sustain for 20+ seconds.
- **Hammer hardness**: fortissimo (high velocity) raises the cutoff -> brighter,
  more harmonic-rich tone. Pianissimo lowers it -> mellow, fewer harmonics.
- **Brightness**: a global brightness control (0=mellow, 1=bright) scales the
  hammer cutoff by 0.5x to 1.5x, affecting the tonal colour independently
  of velocity.

**Editable parameters**:

| Parameter | Default | Range | Description |
|-----------|---------|-------|-------------|
| `output_gain` | 1.0 | 0.1-1.5 | Output volume scaling |
| `brightness` | 0.5 | 0.0-1.0 | Hammer cutoff multiplier (0=mellow, 1=bright) |
| `hammer_hardness` | 0.5 | 0.0-1.0 | Hammer felt hardness (soft=rounder attack, hard=sharper transient) |
| `soundboard_mix` | 0.15 | 0.0-1.0 | Continuous soundboard resonance coupling (bridge vibration feed) |

Typical settings:
```
# Warm, mellow tone (Steinway-like)
@param brightness 0.3
@param hammer_hardness 0.4
@param soundboard_mix 0.2

# Bright, brilliant tone (Yamaha-like)
@param brightness 0.8
@param hammer_hardness 0.7
@param soundboard_mix 0.1
```

- String normalization: `/ sqrt(count)` preserves more energy than linear division
- Feedback per sample: 0.99985 (string energy retention)
- Deactivation: sample_count > 8000 && amplitude < 0.000005

### Damper & sustain

- `note_off` -> damper falls -> loss coefficient jumps to 0.7 -> rapid decay
- Sustain pedal -> `note_off` is deferred -> strings ring freely

### Polyphony

16 voices with voice stealing (oldest voice recycled first).

---

## PhysPiano — Full Physical Model Piano

**Physical basis**: A grand piano hammer strikes 1–3 unison steel strings per key.
The strings vibrate into a bridge, which drives a wooden soundboard that radiates
sound into the room. The top 60 keys have a sustain pedal that lifts dampers and
allows strings to ring freely; the una corda (soft pedal) shifts the hammer to
strike fewer strings.

**Algorithm**: Multi-layer physical model (bloop-phys `phys-piano` crate).

### Signal chain

```
MIDI velocity
      |
      v
 Hammer ODE (Hertzian contact, Velocity Verlet)
      | force (pre-emphasis +10dB shelf at 2×f0)
      v
 CoupledStrings — 1/2/3 unison strings
  ├─ StiffString × N (DWGS + Thiran allpass dispersion + fractional delay)
  └─ Bridge scattering matrix (Weinreich 1977)
      | bridge_sum
      v
 SympatheticStrings (12 pitch-class resonators, KS-style)
  └─ active when sustain pedal down
      | bridge + sympathetic output
      v
 ModalSoundboard (12 modes, dipole-corrected gain, frequency-dep Q)
      |
      v
 ActionNoise (hammer click: Salamander rel*.flac or LCG fallback)
      |
      v
 Presence EQ (+5dB peaking bell at 3kHz, Q=1.0)
      |
      v
 Tanh limiter (0.25×/4× — 4× headroom, <0.4% THD at amplitude 1.0)
```

### Hammer model

Hertzian contact ODE, integrated with Velocity Verlet:

```
F_contact = K × max(0, y_hammer - y_string)^p   (p ≈ 2.5–3.0)
```

Contact lasts ~4ms, creating a band-limited force pulse. The **injection
pre-emphasis** highshelf (+10dB at 2×f₀) compensates for this bandwidth
limit — boosting upper harmonics only during the attack transient (the filter
sees zero force once the hammer leaves the string, so it has no effect on
the sustained decay). This is physically motivated by the non-uniform
stiffness frequency response of real hammer felt.

### Coupled unison strings

| Register | MIDI | Strings | Detune |
|----------|------|---------|--------|
| Bass (A0–B2) | 21–47 | 1 wound | none |
| Tenor (C3–B3) | 48–59 | 2 | ±0.5 cents |
| Mid/Treble (C4–C8) | 60–108 | 3 | –1/0/+1 cents |

Dual-decay envelope (Weinreich 1977): in-phase strings drive the bridge hard
→ fast initial decay; strings drift out of phase → slow afterglow.

### Soundboard

12 modal resonators. Low-frequency modes use dipole radiation correction
(gain ∝ (f/190)²); high-frequency modes have progressively lower Q for
faster natural decay:

| Freq | Q | Notes |
|------|---|-------|
| 65–130 Hz | 7–8 | Dipole-corrected gain |
| 190–330 Hz | 4–6 | Peak radiation band |
| 480–1800 Hz | 1.5–3.5 | Fast-decay treble modes |

### Sympathetic strings

12 KS-style resonators tuned to the 12 pitch classes (C4 octave, 261–494 Hz).
When the sustain pedal is active, the bridge signal weakly excites all
resonators; their summed output feeds back into the bridge before the
soundboard, creating the characteristic resonance halo of a grand piano with
the pedal down.

**DSL usage**:

```bloop
track piano phys_piano {
  @param gain 1.0
  @param sustain_pedal 1.0
  @param una_corda 0.0

  C4:q E4:q G4:q C5:h |
}
```

**Editable parameters**:

| Parameter | Default | Range | Description |
|-----------|---------|-------|-------------|
| `gain` | 1.0 | 0.1–5.0 | Output gain multiplier |
| `sustain_pedal` | 0.0 | 0 or 1 | Sustain pedal (lifts all dampers) |
| `una_corda` | 0.0 | 0 or 1 | Soft pedal (–1 unison string, softer felt) |

**Polyphony**: up to 88 concurrent voices (one per MIDI key).

---

## SalamanderPiano — Multi-Sample Grand Piano

**Physical basis**: Recorded samples from a Steinway B grand piano (Salamander
Grand Piano V3, 641 FLAC files). The instrument uses sample playback with
pitch-shifting and velocity interpolation, not physical modelling.

**Algorithm**: Sample playback with harmonic sympathetic resonance.

### Sample library structure

| Category | Pattern | Count | Purpose |
|----------|---------|-------|---------|
| Main samples | `A0v1.flac`–`C8v16.flac` | ~480 | 30 notes × 16 velocity layers |
| Harmonic (loud) | `harmLA0.flac`–`harmLF#7.flac` | 28 | Sympathetic resonance (vel≥45) |
| Hammer release | `rel1.flac`–`rel88.flac` | 88 | Key-click noise per MIDI note |
| Pedal sounds | `pedalD1/D2/U1/U2.flac` | 4 | Pedal down/up mechanical noise |

### Signal chain

```
MIDI note + velocity
      |
      v
Nearest sampled note (30 notes, 3-semitone grid)
Velocity layer selection (16 layers, 0–127)
      |
      v
Playback with pitch-shift rate (48→44.1kHz + semitone offset)
      |  +  sustain pedal active →
      v       harmL sympathetic voice (–20dB)
Output
```

**Sample mapping**: 30 sampled notes at A0, C1, D#1, F#1, A1, …, C8 (3-semitone
spacing). Unsampled notes are pitch-shifted from the nearest neighbor.
Pitch-shift and 48kHz→44.1kHz resampling are combined in a single playback rate:

```
rate = (48000 / 44100) × 2^((target − nearest) / 12)
```

### Velocity layers

16 layers with boundaries [26, 34, 36, 43, 46, 51, 55, 62, 67, 73, 81, 87, 95,
103, 112, 127]. The nearest layer is selected (no crossfade blending).

**DSL usage**:

```bloop
track piano salamander_piano {
  @param gain 1.0
  @param sustain_pedal 1.0

  C4:q E4:q G4:q C5:h |
}
```

**Editable parameters**:

| Parameter | Default | Range | Description |
|-----------|---------|-------|-------------|
| `gain` | 1.0 | 0.1–5.0 | Output gain multiplier |
| `sustain_pedal` | 0.0 | 0 or 1 | Sustain pedal with harmL sympathetic voices |

**Polyphony**: up to 16 simultaneous voices. Requires Salamander sample library
at `bloop-phys/sample_piano/SalamanderGrandPiano/Samples/`.

---

## Bowed String — Digital Waveguide Model

**Physical basis**: A bow drawn across a string maintains vibration through
a "stick-slip" mechanism. When the bow sticks to the string, both move
together; when the restoring force exceeds friction, the string slips and
snaps back. This alternation (Helmholtz motion) sustains the tone
continuously as long as the bow is in contact.

**Algorithm**: Smith (1986) digital waveguide bowed string.

```
         bow velocity
              |
              v
         +--------+
    +-->|Friction|<---+
    |    | curve  |    |
    |    +---+----+    |
    |        | force   |
    |        v         |
  upper   inject    lower
  delay   into      delay
  line    both      line
  (nut)   lines    (bridge) --> body resonance --> output
    |                  |
    +-- reflect <------+
```

### Nonlinear friction model (Friedlander approximation)

```
dv = bow_velocity - string_velocity
friction(dv) = bow_force * dv * exp(-a * dv^2)
```

where `a ~ 100` controls the friction curve shape. The peak of
`x * exp(-a*x^2)` occurs at `x = 1/sqrt(2a)` — this is the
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

## Electric Guitar — RLC Pickup + Tube Amplifier Model

> DSL names: `electric_guitar`, `eguitar`, `distortion_guitar`

**Physical basis**: An electric guitar's solid body contributes minimal
acoustic resonance. Instead, magnetic pickups convert string velocity into
electrical signals. The pickup coil inductance L, cable capacitance C, and
resistance R form a resonant RLC circuit that shapes the frequency response
with a characteristic resonance peak.

**Algorithm**: AcousticGuitar core (with `body_mix=0`) → PickupModel RLC →
MultiStageDistortion (asymmetric tube model) → ToneStack EQ → CabinetModel →
stereo effects (Delay + Reverb).

```
Guitar Strings (KS, body_mix=0)
         |
   +-----v------+
   | PickupModel |  RLC resonance peak + velocity sensing highpass
   | (SingleCoil |  SingleCoil: 4.5kHz, Humbucker: 3.2kHz, P90: 3.8kHz
   |  / HB / P90)|
   +-----+------+
         |
   +-----v---------+
   | MultiStage     |  3-stage asymmetric tube distortion
   | Distortion     |  positive bias + soft-clip per stage
   +-----+----------+
         |
   +-----v------+
   | ToneStack   |  Bass / Mid / Treble (Fender-style passive EQ)
   +-----+------+
         |
   +-----v------+
   | CabinetModel|  LP @ 4.5kHz + presence peak 2.5kHz
   +-----+------+
         |
   +-----v------+     +--------+
   |   Delay    |---->| Reverb | --> output (stereo)
   +------------+     +--------+
```

### PickupModel RLC

Physics-based magnetic pickup with two components:
1. **Velocity sensing tilt**: pickups sense dΦ/dt (string velocity), not
   displacement → +6dB/oct rising slope (1st-order highpass)
2. **RLC resonance peak**: coil inductance + cable capacitance form a
   resonant circuit at `f_res = 1/(2π√(LC))`

| Pickup Type | L (H) | R (Ω) | C (pF) | f_res | Q | Character |
|-------------|-------|--------|--------|-------|---|-----------|
| SingleCoil | 2.5 | 6000 | 500 | ~4.5 kHz | ~2.2 | Bright, glassy |
| Humbucker | 5.0 | 10000 | 500 | ~3.2 kHz | ~1.6 | Warm, thick |
| P90 | 3.5 | 8000 | 500 | ~3.8 kHz | ~1.7 | Mid-range bite |

### MultiStageDistortion (asymmetric tube model)

3 cascaded waveshaper stages modeling vacuum tube behavior:
- **Asymmetric transfer**: `tanh(x * gain + bias)` — positive bias shifts
  the clipping threshold, producing even harmonics (2nd, 4th) that give
  tube amps their warm, musical distortion character
- Per-stage interstage coupling filter (LP rolloff) prevents aliasing buildup
- `drive` parameter scales all 3 stage gains proportionally

### ToneStack

Passive EQ modeled after Fender-style tone circuits:
- **Bass**: shelving around 250 Hz
- **Mid**: peaking around 700 Hz
- **Treble**: shelving around 3.5 kHz

### Amp Presets

| Preset | Value | Drive | Character |
|--------|-------|-------|-----------|
| Clean | 0 | 1.5 | Transparent, no breakup |
| Crunch | 1 | 5.0 | Edge of breakup, touch-sensitive |
| Overdrive | 2 | 10.0 | Sustained distortion, singing lead |
| HighGain | 3 | 16.0 | Heavy saturation, metal/rock |

**Editable parameters** (inherits all 12 AcousticGuitar params, plus):

| Parameter | Default | Range | Description |
|-----------|---------|-------|-------------|
| `amp_preset` | 1 (Crunch) | 0-3 | Amp preset (0=Clean, 1=Crunch, 2=Overdrive, 3=HighGain) |
| `drive` | 5.0 | 1.0-20.0 | Preamp gain / distortion amount |
| `bass` | 0.5 | 0.0-1.0 | ToneStack bass EQ |
| `mid` | 0.5 | 0.0-1.0 | ToneStack mid EQ |
| `treble` | 0.5 | 0.0-1.0 | ToneStack treble EQ |
| `delay_time` | 0.35 | 0.05-1.0 s | Post-amp delay time |
| `delay_feedback` | 0.25 | 0.0-0.9 | Delay feedback |
| `reverb_decay` | 1.2 | 0.1-5.0 s | Reverb decay time |
| `reverb_mix` | 0.15 | 0.0-1.0 | Reverb wet/dry mix |

Typical settings:
```
# Clean jazz tone
@param amp_preset 0
@param drive 1.5
@param treble 0.4
@param reverb_mix 0.3

# Crunchy blues
@param amp_preset 1
@param drive 6.0
@param bass 0.6
@param mid 0.7

# High-gain metal
@param amp_preset 3
@param drive 16.0
@param bass 0.7
@param mid 0.4
@param treble 0.6
```

---

## Bass Guitar — 4-String Physical Model

> DSL names: `bass_guitar`, `bass_gtr`

**Physical basis**: A bass guitar uses thicker, longer strings tuned an octave
below a standard guitar (E1-G3 range). The longer delay lines produce
fundamentals from 41 Hz (E1) to 196 Hz (G3). Bass strings have significant
inharmonicity due to their mass and stiffness.

**Algorithm**: Karplus-Strong with style-dependent excitation, DispersionAllpass
for inharmonicity, OnePole frequency-dependent damping, and ModalBank body
resonance tuned to bass frequencies.

```
Excitation (style-dependent)
         |
   +-----v------+
   |  Delay Line |  (period = sr/freq, up to ~1075 samples for E1)
   +-----+------+
         |
   +-----v-----------+
   | DispersionAllpass|  2 stages for bass inharmonicity
   +-----+-----------+
         |
   +-----v------+
   |  OnePole LP |  frequency-dependent damping
   +-----+------+
         |
    feedback x 0.99985
         |
   +-----v------+
   |  ModalBank  |  bass body resonance (65/120/200/350/500/700 Hz)
   +-----+------+
         |
       output
```

### Pluck Styles

| Style | Value | Damping | Excitation | Character |
|-------|-------|---------|------------|-----------|
| Finger | 0 | 0.04 | Rounded, longer attack | Warm, thumpy (Motown) |
| Pick | 1 | 0.025 | Sharp transient, bright | Aggressive, defined (punk/rock) |
| Slap | 2 | 0.08 | Very short, percussive burst | Funky, snappy (slap bass) |
| Pop | 3 | 0.06 | Short bright snap | Bright pop, string release |

Each style has a different excitation envelope shape and damping coefficient
that models the physical interaction between finger/pick and string.

**Editable parameters** (8 total):

| Parameter | Default | Range | Description |
|-----------|---------|-------|-------------|
| `output_gain` | 0.6 | 0.1-1.0 | Output volume |
| `feedback` | 0.99985 | 0.990-0.9999 | String sustain |
| `brightness` | 0.4 | 0.0-1.0 | Excitation spectral brightness |
| `body_mix` | 0.8 | 0.0-1.0 | Body resonance mix |
| `style` | 0 (Finger) | 0-3 | Pluck style (0=Finger, 1=Pick, 2=Slap, 3=Pop) |
| `pitch_bend` | 0.0 | -12 to +12 st | Real-time pitch shift in semitones |
| `vibrato_rate` | 0.0 | 0.0-10.0 Hz | Vibrato LFO frequency |
| `vibrato_depth` | 0.0 | 0.0-100.0 ct | Vibrato depth in cents |

4-voice polyphony (one per string).

Typical settings:
```
# Finger bass (default warm tone)
@param style 0
@param brightness 0.3
@param body_mix 0.9

# Slap bass (funky, percussive)
@param style 2
@param brightness 0.6
@param body_mix 0.7

# Pick bass (aggressive rock)
@param style 1
@param brightness 0.5
@param feedback 0.9997
```
