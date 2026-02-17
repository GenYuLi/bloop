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

| Preset | Waveform | ADSR | Filter | Effects | Character |
|--------|----------|------|--------|---------|-----------|
| Lead | Square | 0.01/0.1/0.7/0.3 | LP 3 kHz | Chorus + Delay | Bright, punchy |
| Bass | Saw | 0.005/0.1/0.8/0.1 | LP 800 Hz | — | Deep, warm |
| Pad | Saw | 0.3/0.2/0.6/1.0 | LP 2 kHz | Chorus + Reverb | Lush, slow |
| Chiptune | Square | 0.001/0.05/0.9/0.05 | LP 8 kHz | — | Sharp, 8-bit |

## Electric Guitar — Pickup & Distortion

**Physical basis**: An electric guitar is a solid-body instrument where
string vibrations are converted to electrical signals by magnetic pickups.
The pickup emphasizes a resonant peak around 2-4 kHz (depending on pickup
type), and the signal is then processed through amplifiers and effects.

**Algorithm**: Karplus-Strong strings (with body_mix=0 to bypass acoustic
body resonance) -> pickup EQ -> cabinet LP -> distortion -> delay -> reverb.

```
Guitar strings (KS, no body) --> Pickup EQ (peaking 2.5 kHz, +8 dB)
                                            |
                                    +-------v--------+
                                    |  Cabinet LP     |
                                    |  5 kHz rolloff  |
                                    +-------+--------+
                                            |
                                    +-------v--------+
                                    |   Distortion    |
                                    |  tanh(x * 6.0)  |
                                    +-------+--------+
                                            |
                                    +-------v--------+
                                    |   Delay 350ms   |
                                    |   fb=0.25       |
                                    +-------+--------+
                                            |
                                    +-------v--------+
                                    |  Reverb d=1.2s  |
                                    +-------+--------+
                                            |
                                          output
```

### Single-coil pickup model

A peaking EQ filter at 2.5 kHz (Q=1.5, +8 dB) simulates the resonant
response of a single-coil pickup. Real pickups have an inductance L
and cable capacitance C that form a resonant circuit at:

```
f_res = 1 / (2*pi*sqrt(LC))
```

Typical values: L ~ 3H, C ~ 500pF -> f_res ~ 4 kHz for single-coil.
We use 2.5 kHz to model a slightly warmer pickup with longer cable.

### Cabinet simulation

Guitar amplifier speakers (typically 12" Celestion-type) have a natural
rolloff above 4-5 kHz. A Butterworth LP at 5 kHz removes the harsh
"fizz" that raw distortion produces. This is a critical difference
between real amplified guitar and naive digital distortion (Yeh et al., 2008).
