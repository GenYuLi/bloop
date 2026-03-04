# .bloop DSL Syntax

The `.bloop` format is a text-based domain-specific language for composing music.

## File Structure

```
@tempo 120           # BPM (beats per minute)
@time 4/4            # Time signature

track melody guitar {
  @param feedback 0.9998
  C4:q D4:q E4:q G4:q |
}

track beat drums {
  K _ S _ K _ S _ |
}
```

## Global Directives

| Directive | Example | Description |
|-----------|---------|-------------|
| `@tempo` | `@tempo 120` | Beats per minute (default: 120) |
| `@time` | `@time 4/4` | Time signature (numerator/denominator) |
| `@key` | `@key "A minor"` | Key signature label (informational only) |
| `@swing` | `@swing 0.57` | Swing factor: 0.5 = straight, > 0.5 = swing (e.g. 0.67 = hard) |

## Track Definition

```
track <name> <instrument> {
  <directives and events>
}
```

- `name`: arbitrary identifier for the track
- `instrument`: one of the instrument names listed below

## Track Directives

Used inside a track block:

| Directive | Example | Description |
|-----------|---------|-------------|
| `@volume` | `@volume 0.7` | Track volume (0.0-1.0) |
| `@transpose` | `@transpose +2` | Semitone offset (+/- integer) |
| `@duration` | `@duration 8bars` | Set track length for ambient instruments |
| `@default` | `@default q` | Default note duration for notes with no `:duration` |
| `@param` | `@param feedback 0.9998` | Set an instrument parameter at the current beat |

`@duration` accepts `Nbars` (e.g. `8bars`) or `Nbeats` (e.g. `32beats`).

`@default` sets the duration assumed when a note token has no `:duration` suffix.
It can appear anywhere in the note stream and affects all subsequent notes.

`@param` placed inside the note stream fires at the beat where it appears,
creating a timed parameter change event. Multiple `@param` directives can be
placed throughout the track to automate instrument parameters.

## Melodic Notes

Format: `<note><octave>:<duration>`

```
C4:q    # C in octave 4, quarter note
E5:h    # E in octave 5, half note
Bb3:w   # B-flat in octave 3, whole note
F#4:e   # F-sharp in octave 4, eighth note
```

### Note Names

`C`, `D`, `E`, `F`, `G`, `A`, `B` with optional accidentals:
- `#` = sharp (e.g. `F#4`)
- `b` = flat (e.g. `Bb3`)

### Duration Values

| Symbol | Name | Beats |
|--------|------|-------|
| `w` | Whole note | 4.0 |
| `h` | Half note | 2.0 |
| `q` | Quarter note | 1.0 |
| `e` | Eighth note | 0.5 |
| `s` | Sixteenth note | 0.25 |

### Dotted Notes

Append `.` to multiply duration by 1.5:

```
q.    # Dotted quarter = 1.5 beats
h.    # Dotted half = 3.0 beats
```

### Triplets

Append `t` to multiply duration by 2/3:

```
qt    # Quarter triplet = 0.667 beats
et    # Eighth triplet = 0.333 beats
```

### Numeric Durations

You can also specify duration as a number of beats:

```
C4:1.5    # 1.5 beats
E4:0.333  # ~triplet eighth
```

### Ties

Use `~` to tie durations together:

```
C4:h~q    # C4 held for 2.0 + 1.0 = 3.0 beats
E4:w~h    # E4 held for 4.0 + 2.0 = 6.0 beats
```

## Rests

Use `_` with a duration:

```
_:q       # Quarter rest
_:h~q     # Rest for 3 beats (tied)
```

## Bar Lines

Use `|` as visual bar line separators. They don't affect timing but help readability.

## Velocity (Dynamics)

### Melodic notes

Append `@<value>`, `!` (accent), or `~` (ghost) after the duration:

```
C4:q@0.6    # Velocity 0.6
C4:q!       # Accent (velocity 1.0)
C4:q~       # Ghost note (velocity 0.3)
C4:q        # Default velocity (0.8)
```

### Drum events

Same suffixes on drum symbols:

```
K!    # Accented kick (velocity 1.0)
S~    # Ghost snare (velocity 0.3)
K@0.5 # Kick at velocity 0.5
H     # Default hi-hat velocity (0.7)
```

## Chords

Use chord symbols for multi-note events:

```
Cmaj:q      # C major chord, quarter note
Am7:h       # A minor 7th, half note
G7:q        # G dominant 7th
```

## Repeat Syntax

Use `[:` and `:]` with an optional repeat count:

```
[: K H S H :] x4    # Repeat 4 times
[: C4:q E4:q :]     # Repeat 2 times (default)
[: K _ S _ :] x4 H H H H    # Repeats then continues
```

Repeats can be nested.

## Drum Events

Drum tracks use single-character symbols instead of note names:

| Symbol | Drum | Default Velocity |
|--------|------|-----------------|
| `K` | Kick | 0.9 |
| `S` | Snare | 0.8 |
| `H` | Hi-Hat (closed) | 0.7 |
| `O` | Hi-Hat (open) | 0.7 |
| `C` | Crash Cymbal | 0.8 |
| `_` | Rest | — |

Each symbol occupies one beat subdivision (determined by how many symbols per bar).

### Drum MIDI Mapping

| MIDI Note | Drum |
|-----------|------|
| C2 (36) | Kick |
| D2 (38) | Snare |
| F#2 (42) | Hi-Hat Closed |
| A#2 (46) | Hi-Hat Open |
| C#3 (49) | Crash Cymbal |

## Instrument Names

| DSL Name | Instrument |
|----------|-----------|
| `guitar` / `acoustic_guitar` | Acoustic Guitar (KS + ModalBank body) |
| `piano` | Piano (Commuted Waveguide) |
| `drums` | Drum Kit (Modal Synthesis) |
| `synth` / `lead` | Synth Lead (Square wave) |
| `bass` / `synth_bass` | Synth Bass (Saw wave) |
| `pad` / `synth_pad` | Synth Pad (Saw + Chorus) |
| `chiptune` / `chip` | 8-bit Chiptune (Square) |
| `eguitar` / `electric_guitar` | Electric Guitar (KS + Distortion) |
| `violin` / `strings` / `bowed` | Bowed String Ensemble |
| `water` / `water_drop` | Water Drop (Minnaert) |
| `rain` | Rain (Stochastic) |
| `wind` / `breeze` | Wind (Turbulent Flow) |
| `leaf` / `leaf_drop` | Raindrop on Leaf |
| `grass` | Grass Wind |
| `leaves` / `bush` | Leaves/Bush Wind |
| `tree` / `big_tree` | Big Tree Wind |
| `banyan` | Banyan Tree Wind (Aeolian Tones) |
| `sampler(<path>)` | Sample-based playback from file |
| `audio(<path>)` | Audio file playback |

## Expressive Performance Techniques

### Portamento and Glissando

Slide from one note to the next using `~>` (smooth portamento) or `->` (discrete glissando):

```
C4:q ~> E4:q    # Smooth portamento: pitch glides continuously C4 → E4
C4:q -> E4:q    # Glissando: steps discretely through semitones C4 → E4
```

The source note's duration is its own held length; the target note's duration
controls how long it rings after the slide arrives.

### Post-Note Modifiers

Apply expressive modifiers immediately after a note token:

```
G4:q   bend(+2)            # Bend up 2 semitones during the note
A4:h   vibrato(5.0, 25c)   # Vibrato at 5.0 Hz, ±25 cent depth
C4:h   roll(16)            # Rapid re-strike as 16th-note subdivisions
A4:q   trill(B4)           # Rapid alternation between A4 and B4
```

Multiple modifiers can be chained on one note:

```
A4:h   bend(+1.5)   vibrato(4.0, 15c)
```

### @param Ramp (Automation)

Linearly interpolate a parameter over a duration:

```
@param filter_cutoff 500 : 4beats   # ramp to 500 over 4 beats
@param brightness 0.8 : 2bars       # ramp to 0.8 over 2 bars
@param vibrato_depth 40 : q         # ramp over a quarter note
```

Ramp duration formats: `Nbars` · `Nbeats` · any note symbol (`q`, `h`, `w`, `e`, `s`).

The ramp fires from the current parameter value to the target value, interpolated
at control rate (once per audio block, 64 samples).

---

## Song Structure: Sections and Arrangement

Use `section` and `arrange` blocks to compose multi-part songs from reusable
sections instead of writing every track end-to-end.

### Defining Sections

```
section verse {
    track melody guitar {
        C4:q D4:q E4:q G4:q |
    }
    track beat drums {
        K _ S _ K _ S _ |
    }
}

section chorus {
    track melody guitar {
        E4:h G4:q E4:q |
    }
    track beat drums {
        K H S H K H S H |
    }
}
```

Each `section` block contains one or more `track` blocks, just like a top-level file.

### Arranging Sections

```
arrange {
    verse x2
    chorus
    verse x2
    chorus x2
}
```

- Sections are laid out sequentially in time.
- `x N` repeats a section N times (default 1).
- Tracks with the **same name** across sections are merged into one output track;
  their events are offset to the correct beat position automatically.

---

## Common @param Examples

```
@param feedback 0.9998        # Guitar: string feedback coefficient
@param brightness 0.25        # Guitar/Piano: tonal brightness (0=dark, 1=bright)
@param output_gain 0.6        # Any: output volume
@param body_mix 0.0           # Guitar: 0=electric, 1=acoustic
@param pitch_bend +2.0        # Guitar: pitch shift in semitones (±12)
@param vibrato_rate 5.0       # Guitar: vibrato LFO rate (Hz)
@param vibrato_depth 25.0     # Guitar: vibrato depth (cents; 100c = 1 semitone)
@param filter_cutoff 2000     # SynthLead: LP filter cutoff (Hz)
```

## Complete Example

```
@tempo 140
@time 4/4

track melody piano {
  @param brightness 0.8
  @volume 0.7
  C4:e E4:e G4:e C5:e | E5:q. C5:e |
  D5:e C5:e B4:e G4:e | A4:h. _:q |
}

track harmony pad {
  @param filter_cutoff 1500
  Cmaj:w | Cmaj:w |
  G7:w | Am7:w |
}

track bass bass {
  @transpose -12
  C3:q _:e C3:e _:q C3:q | E3:q _:e E3:e _:q E3:q |
  G2:q _:e G2:e _:q G2:q | A2:q _:e A2:e _:q A2:q |
}

track beat drums {
  [: K H S H K H S! H :] x4
}

track ambience rain {
  @duration 16bars
}
```
