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
| `output_gain` | 0.40 | 0.1-1.0 | Output volume scaling |
| `brightness` | 0.5 | 0.0-1.0 | Hammer cutoff multiplier |

- String normalization: `/ sqrt(count)` preserves more energy than linear division
- Feedback per sample: 0.99985 (string energy retention)
- Deactivation: sample_count > 8000 && amplitude < 0.000005

### Damper & sustain

- `note_off` -> damper falls -> loss coefficient jumps to 0.7 -> rapid decay
- Sustain pedal -> `note_off` is deferred -> strings ring freely

### Polyphony

16 voices with voice stealing (oldest voice recycled first).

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
