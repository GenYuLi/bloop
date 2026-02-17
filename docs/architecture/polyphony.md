# Polyphony Patterns

Three different polyphony approaches exist in Bloop.

## Pattern A: Manual Voice Lists (Guitar, Piano, LeafDrop)

```rust
struct Piano {
    voices: Vec<PianoKey>,
    // Manual find_free_voice() + allocate_voice() + voice stealing
}
```

Each instrument reimplements voice search, allocation, and stealing.

## Pattern B: VoiceAllocator (SynthLead, BowedString)

```rust
struct SynthLead {
    voice_alloc: VoiceAllocator,     // Shared allocator
    oscillators: Vec<[Oscillator; 2]>,
    envelopes: Vec<Adsr>,
}
```

Uses the shared `VoiceAllocator` but manages voice data (oscillators, envelopes)
separately in parallel `Vec`s.

## Pattern C: Fixed Routing (DrumKit)

```rust
struct DrumKit {
    kick: Kick, snare: Snare, hihat: HiHat, cymbal: Cymbal,
}
```

No voice management — each drum type is a singleton triggered by MIDI note.

## Noise Excitation Patterns

### Burst Fill (Guitar, Piano)
Fill a delay line with shaped white noise at note-on time.
- Guitar: spatial shaping (sine peak at pluck position)
- Piano: Hann-windowed noise -> LP filter -> soundboard BP resonances

### Continuous Per-Sample (Drums, Wind, Rain)
Generate noise every sample, shape with filters.
- Snare: white noise -> BP 3.5kHz + HP 1.5kHz
- Wind: 2x pink + 1x white -> LP + BP + HP (intensity-dependent cutoffs)
- Rain: 2x pink ambient + individual water drops

### None (SynthLead, WaterDrop, BowedString)
- SynthLead: oscillator-based (no noise)
- WaterDrop: sine oscillator with frequency sweep
- BowedString: self-oscillating friction model (no external excitation)
