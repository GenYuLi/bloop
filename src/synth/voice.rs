/// A single voice in a polyphonic instrument.
///
/// Tracks which note is playing and whether the voice is active.
#[derive(Debug, Clone)]
pub struct VoiceSlot {
    pub age: u64, // sample counter for voice stealing
    pub velocity: f32,
    pub note: u8,
    pub active: bool,
}

impl VoiceSlot {
    pub fn new() -> Self {
        Self {
            note: 0,
            velocity: 0.0,
            active: false,
            age: 0,
        }
    }
}

/// Manages polyphony by allocating voices to notes.
///
/// When all voices are in use, steals the oldest voice.
pub struct VoiceAllocator {
    voices: Vec<VoiceSlot>,
    counter: u64,
}

impl VoiceAllocator {
    pub fn new(max_voices: usize) -> Self {
        Self {
            voices: (0..max_voices).map(|_| VoiceSlot::new()).collect(),
            counter: 0,
        }
    }

    /// Allocate a voice for a new note. Returns the voice index.
    pub fn note_on(&mut self, note: u8, velocity: f32) -> usize {
        self.counter += 1;

        // First, try to find an inactive voice
        if let Some(idx) = self.voices.iter().position(|v| !v.active) {
            self.voices[idx] = VoiceSlot {
                note,
                velocity,
                active: true,
                age: self.counter,
            };
            return idx;
        }

        // Voice stealing: take the oldest active voice
        let idx = self
            .voices
            .iter()
            .enumerate()
            .min_by_key(|(_, v)| v.age)
            .map(|(i, _)| i)
            .unwrap_or(0);

        self.voices[idx] = VoiceSlot {
            note,
            velocity,
            active: true,
            age: self.counter,
        };
        idx
    }

    /// Release all voices playing the given note.
    /// Returns (indices, count) — iterate `indices[..count]`.
    pub fn note_off(&mut self, note: u8) -> ([usize; 8], usize) {
        let mut released = [0usize; 8];
        let mut count = 0;
        for (i, voice) in self.voices.iter_mut().enumerate() {
            if voice.active && voice.note == note {
                voice.active = false;
                if count < 8 {
                    released[count] = i;
                    count += 1;
                }
            }
        }
        (released, count)
    }

    pub fn voices(&self) -> &[VoiceSlot] {
        &self.voices
    }

    pub fn voice_mut(&mut self, idx: usize) -> &mut VoiceSlot {
        &mut self.voices[idx]
    }
}
