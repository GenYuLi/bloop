# Electronic Instruments

## Synth Lead — Subtractive Synthesis

**Physical basis**: Subtractive synthesis starts with harmonically rich
waveforms (saw, square) and carves out the desired timbre by filtering away
unwanted frequencies — the opposite of additive synthesis.

**Algorithm**: Dual-oscillator subtractive synth with ADSR envelope.

```
osc1 (waveform @ freq) -----+
                              +-- mix 50/50 --> ADSR envelope --> LP filter --> effects
osc2 (waveform @ freq*detune) +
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

| Preset | DSL name | Waveform | ADSR | Filter | Effects | Character |
|--------|----------|----------|------|--------|---------|-----------|
| Lead | `synth` / `lead` / `synth_lead` | Square | 0.01/0.1/0.7/0.3 | LP 3 kHz | Chorus + Delay | Bright, punchy |
| Bass | `bass` / `synth_bass` | Saw | 0.005/0.1/0.8/0.1 | LP 800 Hz | — | Deep, warm |
| Chiptune | `chiptune` / `chip` / `synth_chip` | Square | 0.001/0.05/0.9/0.05 | LP 8 kHz | — | Sharp, 8-bit |

**Editable parameters** (7 total, shared across all presets):

| Parameter | Default | Range | Description |
|-----------|---------|-------|-------------|
| `detune_cents` | 8.0 | 0.0-50.0 cents | Detune between osc1 and osc2 |
| `filter_cutoff` | 3000.0 | 100-12000 Hz | Lowpass filter cutoff |
| `filter_q` | 0.707 | 0.1-10.0 | Filter resonance |
| `adsr_a` | 0.01 | 0.001-2.0 s | Attack time |
| `adsr_d` | 0.1 | 0.001-2.0 s | Decay time |
| `adsr_s` | 0.7 | 0.0-1.0 | Sustain level |
| `adsr_r` | 0.3 | 0.01-5.0 s | Release time |

Typical settings:
```
# Thick lead
@param detune_cents 15
@param filter_cutoff 4000

# Sub bass
@param detune_cents 3
@param filter_cutoff 600
@param adsr_a 0.005

# Pure chiptune
@param detune_cents 0
@param filter_cutoff 8000
@param adsr_a 0.001
@param adsr_r 0.05
```

---

## Synth Pad — 7-Voice Supersaw Unison

> DSL names: `pad`, `synth_pad`

**Physical basis**: Pad sounds aim for thick, evolving textures by stacking
many slightly detuned oscillators (unison). The Roland JP-8000 Supersaw
popularised this approach in 1996.

**Algorithm**: 7-voice unison sawtooth oscillators with Roland-style detune
profile → independent amplitude and filter ADSR envelopes → lowpass filter
→ LFO modulation → stereo effects (Chorus + Delay + Reverb).

SynthPad is the first **native stereo instrument** in Bloop — its 7 unison
voices are spread across the L/R channels using `stereo_width`.

```
        Voice 1 (L far)  ───┐
        Voice 2 (L mid)  ───┤
        Voice 3 (L near) ───┤
        Voice 4 (center) ───┼──> Mix ──> LP Filter ──> Amp Env ──> Effects
        Voice 5 (R near) ───┤       ↑                                 |
        Voice 6 (R mid)  ───┤  Filter Env                        Chorus
        Voice 7 (R far)  ───┘  (cutoff sweep)                    Delay
              +                                                   Reverb
        Sub-oscillator ──────┘                                      |
        (-1 oct sine)                                            output
                                                              [L]    [R]
```

### Unison Detune Profile

The 7 voices use a Roland-style spread that concentrates detune near the
center for warmth, with wider detuning at the edges:

```
Voice:   1      2      3      4      5      6      7
Detune: -1.0   -0.56  -0.23  0.00  +0.23  +0.56  +1.0  (× spread)
Pan:    -width  ...    ...   0.0   ...    ...   +width
```

`detune_spread` scales the maximum detune (0.0 = unison, 1.0 = full spread ~50 cents).

### Filter ADSR

Independent from the amplitude envelope. Controls the lowpass cutoff sweep:

```
cutoff(t) = base_cutoff + filter_env_amount × filter_envelope(t)
```

This creates the characteristic "opening" sound of pad patches — slow filter
attack reveals harmonics gradually.

### LFO Routing

Single LFO with configurable target:
- **Cutoff modulation** (default): gentle filter wobble
- Rate and depth adjustable

### Presets

| Preset | Value | Character | Key settings |
|--------|-------|-----------|-------------|
| Default | 0 | Balanced Supersaw | 7 voices, spread 0.5, cutoff 800 Hz |
| Warm | 1 | Dark, lush | Lower cutoff (500 Hz), slower filter attack |
| Bright | 2 | Shimmering | Higher cutoff (2000 Hz), more filter env |
| Dark | 3 | Deep, ambient | Very low cutoff (300 Hz), long release |
| Strings | 4 | Orchestral pad | Triangle wave, less detune, medium cutoff |

**Editable parameters** (23 total):

| Parameter | Default | Range | Description |
|-----------|---------|-------|-------------|
| `preset` | 0 | 0-4 | Preset (0=Default, 1=Warm, 2=Bright, 3=Dark, 4=Strings) |
| `unison_voices` | 7 | 1-7 | Number of unison voices |
| `detune_spread` | 0.5 | 0.0-1.0 | Unison detune width |
| `stereo_width` | 0.7 | 0.0-1.0 | L/R stereo spread (0=mono, 1=full) |
| `sub_level` | 0.3 | 0.0-1.0 | Sub-oscillator level (-1 oct sine) |
| `filter_cutoff` | 800.0 | 20-12000 Hz | Base filter cutoff |
| `filter_q` | 0.707 | 0.1-10.0 | Filter resonance |
| `filter_env_amount` | 3000.0 | 0-8000 Hz | Filter envelope sweep range |
| `amp_a` | 0.4 | 0.01-4.0 s | Amplitude attack |
| `amp_d` | 0.3 | 0.01-4.0 s | Amplitude decay |
| `amp_s` | 0.7 | 0.0-1.0 | Amplitude sustain |
| `amp_r` | 1.5 | 0.05-8.0 s | Amplitude release |
| `filt_a` | 0.8 | 0.01-6.0 s | Filter attack |
| `filt_d` | 1.0 | 0.01-6.0 s | Filter decay |
| `filt_s` | 0.3 | 0.0-1.0 | Filter sustain |
| `filt_r` | 2.0 | 0.05-8.0 s | Filter release |
| `lfo_rate` | 0.3 | 0.01-10.0 Hz | LFO speed |
| `lfo_depth` | 0.0 | 0.0-4000.0 | LFO depth (cutoff modulation) |
| `chorus_mix` | 0.35 | 0.0-1.0 | Chorus wet/dry |
| `delay_time` | 0.4 | 0.05-1.0 s | Delay time |
| `delay_feedback` | 0.3 | 0.0-0.9 | Delay feedback |
| `delay_mix` | 0.15 | 0.0-1.0 | Delay wet/dry |
| `reverb_decay` | 3.0 | 0.1-8.0 s | Reverb decay |
| `reverb_mix` | 0.25 | 0.0-1.0 | Reverb wet/dry |

Typical settings:
```
# Warm evolving pad
@param preset 1
@param filter_cutoff 500
@param filt_a 1.5
@param stereo_width 0.8
@param reverb_mix 0.3

# Bright shimmering pad
@param preset 2
@param filter_cutoff 2000
@param filter_env_amount 5000
@param lfo_rate 0.5
@param lfo_depth 500

# Dark ambient texture
@param preset 3
@param amp_a 1.0
@param amp_r 4.0
@param reverb_decay 6.0
@param reverb_mix 0.4
@param delay_mix 0.2
```

---

## Electric Guitar — RLC Pickup + Tube Amplifier

> DSL names: `electric_guitar`, `eguitar`, `distortion_guitar`

**Physical basis**: An electric guitar's solid body contributes minimal
acoustic resonance. Magnetic pickups convert string velocity (dΦ/dt) into
electrical signals via electromagnetic induction. The coil's inductance L,
cable capacitance C, and resistance R form a resonant RLC circuit with a
characteristic peak that defines the pickup's tonal signature.

**Algorithm**: AcousticGuitar core (body_mix=0) → PickupModel (RLC resonance +
velocity sensing) → MultiStageDistortion (3-stage asymmetric tube model) →
ToneStack (passive Bass/Mid/Treble) → CabinetModel → stereo Delay + Reverb.

See [String Instruments — Electric Guitar](strings.md#electric-guitar--rlc-pickup--tube-amplifier-model)
for the full signal chain diagram, pickup RLC physics, amp presets, and
parameter reference.

### Key differences from the acoustic guitar

- `body_mix` is set to 0 internally (no acoustic body resonance)
- PickupModel adds +6dB/oct velocity-sensing tilt + RLC resonance peak
- MultiStageDistortion uses 3 cascaded asymmetric waveshapers with bias
  to model tube amp even-harmonic generation
- ToneStack provides independent Bass/Mid/Treble control
- CabinetModel simulates speaker rolloff (LP 4.5 kHz + presence peak)
- 4 amp presets: Clean (drive 1.5), Crunch (5.0), Overdrive (10.0), HighGain (16.0)

Ref: Horton & Moore 2009, Zollner "Physics of the Electric Guitar",
Yeh et al. 2008 (cabinet simulation).
