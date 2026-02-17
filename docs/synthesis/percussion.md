# Percussion — Modal Synthesis & Noise Shaping

Drums are modelled as combinations of resonant modes (decaying sinusoids)
and shaped noise bursts.

## Kick Drum

**Physical basis**: A large membrane (22" head) struck by a beater.
The air-loaded membrane produces a fundamental that drops from ~150 Hz
at impact to ~50 Hz as the head relaxes.

**Algorithm**:
- Sine oscillator with exponential pitch sweep: `f(t) = 150 * e^(-30t) + 50`
- Sub-harmonic at 0.5x frequency adds weight
- White noise click transient (80 ms decay) for beater impact
- Tanh soft saturation for warmth

## Snare Drum

**Physical basis**: Two membranes with wire snares stretched across the
bottom head. The top head has drum-like resonant modes; the snares
add a bright, noisy sizzle.

**Algorithm**:
- 3 inharmonic body modes: 180 Hz, 330 Hz, 500 Hz
- Slight pitch sweep (+20% -> nominal) in first 10 ms
- Filtered white noise for snare wires: BP @ 3.5 kHz + HP @ 1.5 kHz

## Hi-Hat

**Physical basis**: Two cymbals clamped together. The contact between
curved metal surfaces produces dense, inharmonic modes.

**Algorithm**:
- 6 inharmonic sinusoidal modes (base 1047 Hz, ratios: 1.0, 1.342, 1.616,
  1.997, 2.320, 2.715)
- Squared-sine waveshaping for metallic "crunch"
- BP noise @ 8 kHz + HP @ 6 kHz
- Closed (60 ms) vs open (8 ms initial, long tail) decay modes

## Crash Cymbal

**Physical basis**: A freely vibrating disc of hammered bronze.
Higher modes decay first, producing the characteristic "shimmer to dark"
evolution.

**Algorithm**:
- 6 modes with independent per-mode decay rates
  (base 340 Hz, ratios: 1.0, 1.483, 2.806, 4.127, 5.654, 7.501)
- Per-mode decay: 1.5, 2.0, 3.0, 5.0, 8.0, 12.0 ms
- HP shimmer noise @ 4 kHz
