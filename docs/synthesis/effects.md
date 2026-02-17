# Effects Chain

All new instruments include an optional built-in effects chain:
Distortion -> Chorus -> Delay -> Reverb.

## Distortion (Waveshaping)

Soft clipping via hyperbolic tangent:

```
output = tanh(input * drive)
```

`drive=1` is clean; `drive=20` is heavy distortion. A post-distortion
one-pole filter controls brightness (tone). The `tanh` function smoothly
limits the signal to +/-1, producing even and odd harmonics.

## Chorus (Modulated Delay)

A short delay line (~7 ms) whose read position is modulated by a sine LFO:

```
read_pos = base_delay + depth * sin(2*pi * rate * t)
```

The varying delay creates a detuned copy that, mixed with the dry signal,
produces a thickening/chorusing effect. Typical settings: rate 0.5-3 Hz,
depth 1-5 ms.

## Delay (Feedback Echo)

A simple feedback delay line:

```
delayed = delay_line.read()
delay_line.write(input + feedback * delayed)
output = dry + wet * delayed
```

Feedback < 1.0 ensures the echoes decay; higher values produce longer
echo tails. Typical: 200-500 ms, feedback 0.2-0.5.

## Reverb (Schroeder)

Classic Schroeder reverb architecture: 4 parallel comb filters feeding
2 series allpass filters.

```
input --+---> Comb 1 (1116) ---+
        +---> Comb 2 (1188) ---+
        +---> Comb 3 (1277) ---+---> sum ---> Allpass 1 (225) ---> Allpass 2 (556) ---> output
        +---> Comb 4 (1356) ---+
```

- **Comb filters**: create echo density. Prime-length delays avoid
  metallic coloration. Each comb includes a one-pole damping filter.
- **Allpass filters**: add diffusion (smear transients) without changing
  the spectral balance.
- Feedback is derived from decay time: `fb = exp(-3 * delay_time / decay)`
