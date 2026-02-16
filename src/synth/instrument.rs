/// Describes an editable parameter on an instrument.
#[derive(Debug, Clone)]
pub struct ParamDescriptor {
    pub id: &'static str,
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub value: f32,
    pub unit: &'static str,
    pub step: f32,
}

/// The core trait for all sound-producing instruments.
///
/// Each instrument processes audio one sample at a time and responds
/// to MIDI-style note on/off messages.
pub trait Instrument: Send + Sync {
    /// Trigger a note. `note` is a MIDI note number (0-127), `velocity` is 0.0..1.0.
    fn note_on(&mut self, note: u8, velocity: f32);

    /// Release a note.
    fn note_off(&mut self, note: u8);

    /// Generate the next audio sample.
    fn process(&mut self) -> f32;

    /// The display name of this instrument.
    fn name(&self) -> &str;

    /// Update the sample rate.
    fn set_sample_rate(&mut self, rate: f32);

    /// Process a block of samples. Default calls process() N times.
    /// Instruments can override this for SIMD-friendly batch processing.
    fn process_block(&mut self, output: &mut [f32]) {
        for sample in output.iter_mut() {
            *sample = self.process();
        }
    }

    /// Return descriptors for all editable parameters.
    fn params(&self) -> Vec<ParamDescriptor> {
        Vec::new()
    }

    /// Set a parameter by id. Returns Err if the id is unknown.
    fn set_param(&mut self, _id: &str, _value: f32) -> Result<(), String> {
        Err("No editable parameters".to_string())
    }

    /// Get a parameter value by id.
    fn get_param(&self, _id: &str) -> Option<f32> {
        None
    }
}

/// Convert a MIDI note number to frequency in Hz.
/// A4 (MIDI 69) = 440 Hz, equal temperament.
pub fn midi_to_freq(note: u8) -> f32 {
    440.0 * 2.0f32.powf((note as f32 - 69.0) / 12.0)
}
