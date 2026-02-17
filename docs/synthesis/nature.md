# Nature Sounds

## Water Drop — Minnaert Bubble Resonance

**Physical basis**: When a drop hits water, an air bubble is trapped and
oscillates. Minnaert (1933) showed the resonant frequency is inversely
proportional to bubble radius: `f = 3.26 / r` (in metres, giving kHz).

As the bubble rises, its radius changes, producing a characteristic
downward frequency chirp.

**Algorithm**:
- Sinusoidal oscillator with quadratic frequency sweep (0.6x -> 1.0x base)
- Exponential amplitude decay
- Bandpass filter (Q=3.0) at resonant frequency
- Secondary ripple at 1.3x frequency (40-80 ms delayed) models bounce-back
- Duration: 50-200 ms, inversely scaled with base frequency

## Rain — Poisson-Process Drop Ensemble

**Physical basis**: Natural rainfall is a stochastic process where individual
drops arrive at random intervals following a Poisson distribution. Each drop
is an independent acoustic event; the ensemble creates the familiar "wash."

**Algorithm**:
- Individual drops: Water Drop synth instances triggered at Poisson-distributed
  intervals with randomized pitch
- Inter-arrival time: `-ln(U) * mean_interval` (exponential distribution)
- Drop rate: 5-80 drops/second (scales as intensity^2)
- Ambient wash: pink noise -> LP @ 4 kHz -> HP @ 200 Hz (15% of intensity)

## Wind — Turbulent Flow Noise Model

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

## Raindrop on Leaf — Thin Plate Modal Synthesis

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

## Vegetation Wind — Spectral Shaping & Aeolian Tones

**Physical basis**: Wind passing through vegetation produces sound whose
spectrum depends on the plant structure. Small leaves and blades produce
high-frequency rustling; large trunks and branches create low-frequency
whooshing. At certain wind speeds, vortex shedding around cylindrical
branches produces tonal "aeolian" whistles.

### Grass

High-frequency rustling. Thousands of thin, light blades.
- Dominant energy: 2-8 kHz
- Fast flutter: 20 Hz (individual blades vibrating rapidly)
- Filter gains emphasize HP band

### Leaves / Bush

Mid-frequency flutter. Broader, heavier leaves with more surface area.
- Dominant energy: 500-5000 Hz
- Medium flutter: 8 Hz
- Filter gains emphasize mid band with flutter modulation

### Big Tree

Low-frequency whoosh. Large trunk and branches create turbulence at scale.
- Dominant energy: 100-1000 Hz
- Slow flutter: 3 Hz
- Filter gains emphasize LP band

### Banyan Tree

Full-bandwidth response with aeolian tones. Aerial roots and dense canopy
create complex flow patterns.
- Full range: 200-4000 Hz
- Flutter: 12 Hz
- **Aeolian tones**: 3 whistling frequencies at 780, 1150, 1620 Hz (scaled
  by wind intensity), activated when intensity > 0.3
- The Strouhal number relates wind speed, obstacle diameter, and vortex
  frequency: `f = St * v / d` (St ~ 0.2 for cylinders)
