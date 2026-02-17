# Synthesis Principles — Overview

A reference for every sound engine in Bloop: the physics behind each instrument
and natural soundscape, the DSP algorithms that model them, and the key
parameters that shape the result.

## Physical Modelling vs Sampling

Traditional samplers record real instruments and play back snippets.
Physical modelling synthesizers solve (simplified) equations of physics
in real-time. Bloop uses physical modelling throughout:

| Approach | Pros | Cons |
|----------|------|------|
| Sampling | Photorealistic timbre, low CPU | Large memory, limited expression |
| Physical modelling | Tiny memory, infinite expression, responds to dynamics | Higher CPU, requires careful tuning |

Every instrument in Bloop is a physical model. No audio samples are baked in
(except the optional `Sampler` instrument which loads user-provided files).

## DSP Foundations

### Delay Lines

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

### Filters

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

### Envelopes

Most Bloop voices use simple exponential decay:

```
amplitude = e^(-decay_rate * t)
```

This models the natural energy loss in vibrating systems.
Some instruments (kick drum, water drop) use pitch envelopes too, sweeping
frequency over time.

### Noise Sources

- **White noise** — flat spectrum, equal energy per frequency. LCG-based PRNG
  (`state = state * 1664525 + 1013904223`). Used for excitation bursts,
  snare wire, hi-hat metallic texture.
- **Pink noise** — -3 dB/octave rolloff (Voss-McCartney algorithm, 16 rows).
  Closer to natural sounds. Used for wind, rain ambient wash, vegetation.
