# TOML Configuration Format

Bloop supports TOML as an alternative to the `.bloop` DSL for song definition.
TOML is better suited for programmatic generation and when precise control
over individual note events is needed.

## Song Structure

```toml
tempo = 120
time_signature = "4/4"

[[tracks]]
name = "Melody"
instrument = "guitar"
volume = 0.8

[tracks.params]
feedback = 0.9998
brightness = 0.7

[[tracks.events]]
note = "C4"
beat = 0.0
duration = 1.0
velocity = 0.8

[[tracks.events]]
note = "E4"
beat = 1.0
duration = 0.5
velocity = 0.7
```

## Top-Level Fields

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `tempo` | float | 120.0 | Beats per minute |
| `time_signature` | string | `"4/4"` | Time signature as "numerator/denominator" |

## Track Fields

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `name` | string | yes | Track identifier |
| `instrument` | string | yes | Instrument type name |
| `volume` | float | 1.0 | Track volume (0.0-1.0) |

## Track Parameters

The `[tracks.params]` section sets instrument-specific parameters.
Available parameters depend on the instrument type (see the Instrument Panel
in the TUI or the [DSL syntax](dsl-syntax.md) for common parameters).

```toml
[tracks.params]
feedback = 0.9998        # Guitar: string feedback
brightness = 0.7         # Guitar/Piano: tonal brightness
output_gain = 0.6        # Any: output volume
body_mix = 0.0           # Guitar: 0=electric, 1=acoustic
filter_cutoff = 2000     # SynthLead: LP filter cutoff (Hz)
```

## Note Events

Each note event in `[[tracks.events]]`:

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `note` | string | yes | Note name (e.g. "C4", "F#5", "Bb3") |
| `beat` | float | yes | Start time in beats from track beginning |
| `duration` | float | yes | Duration in beats |
| `velocity` | float | 0.8 | Note velocity (0.0-1.0) |

## Drum Events in TOML

For drum tracks, use MIDI note names:

```toml
[[tracks]]
name = "Beat"
instrument = "drums"

[[tracks.events]]
note = "C2"        # Kick
beat = 0.0
duration = 0.5
velocity = 0.9

[[tracks.events]]
note = "D2"        # Snare
beat = 1.0
duration = 0.5
velocity = 0.8

[[tracks.events]]
note = "F#2"       # Hi-Hat
beat = 0.5
duration = 0.25
velocity = 0.7
```

## Preset Files

Presets save instrument parameter snapshots. Created via `Ctrl+S` in the
TUI Instrument Panel.

```toml
# preset_melody_guitar.toml
track = "melody"
instrument = "guitar"

[params]
feedback = 0.9998
brightness = 0.7
output_gain = 0.6
```

## Complete Example

```toml
tempo = 140
time_signature = "4/4"

[[tracks]]
name = "lead"
instrument = "piano"
volume = 0.7

[tracks.params]
brightness = 0.8

[[tracks.events]]
note = "C4"
beat = 0.0
duration = 0.5
velocity = 0.8

[[tracks.events]]
note = "E4"
beat = 0.5
duration = 0.5
velocity = 0.8

[[tracks.events]]
note = "G4"
beat = 1.0
duration = 0.5
velocity = 0.8

[[tracks.events]]
note = "C5"
beat = 1.5
duration = 0.5
velocity = 0.8

[[tracks]]
name = "bass"
instrument = "bass"
volume = 0.6

[[tracks.events]]
note = "C2"
beat = 0.0
duration = 4.0
velocity = 0.8

[[tracks]]
name = "beat"
instrument = "drums"

[[tracks.events]]
note = "C2"
beat = 0.0
duration = 0.5
velocity = 0.9

[[tracks.events]]
note = "D2"
beat = 1.0
duration = 0.5
velocity = 0.8

[[tracks.events]]
note = "F#2"
beat = 0.0
duration = 0.25
velocity = 0.7

[[tracks.events]]
note = "F#2"
beat = 0.5
duration = 0.25
velocity = 0.7

[[tracks.events]]
note = "F#2"
beat = 1.0
duration = 0.25
velocity = 0.7

[[tracks.events]]
note = "F#2"
beat = 1.5
duration = 0.25
velocity = 0.7
```
