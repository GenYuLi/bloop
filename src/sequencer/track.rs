use std::collections::HashMap;
use crate::dsp::graph::definition::GraphDefinition;
use crate::sequencer::event::{NoteEvent, TrackEvent};

/// The type of instrument assigned to this track.
#[derive(Debug, Clone, PartialEq)]
pub enum InstrumentType {
    Guitar,
    /// Acoustic guitar with physical body modeling (DspGraph-driven).
    AcousticGuitar,
    Piano,
    Drums,
    WaterDrop,
    Rain,
    /// A sample-based instrument. Holds the path to the audio file.
    Sampler(String),
    /// An imported audio file played back directly (not triggered by notes).
    AudioFile(String),
    /// Wind/breeze ambient sound.
    Wind,
    /// Raindrop hitting a leaf.
    LeafDrop,
    /// Wind through grass.
    Grass,
    /// Wind through leaves/bush.
    Leaves,
    /// Wind through a large tree.
    BigTree,
    /// Wind through a banyan tree (榕樹).
    Banyan,
    /// Square/saw lead synthesizer.
    SynthLead,
    /// Sub bass synthesizer.
    SynthBass,
    /// Lush pad synthesizer.
    SynthPad,
    /// 8-bit chiptune synthesizer.
    SynthChip,
    /// Karplus-Strong acoustic guitar (EKS loop filter + dispersion + ModalBank body).
    KsGuitar,
    /// Electric guitar (Karplus-Strong + pickup + distortion).
    ElectricGuitar,
    /// Physical-modeled bass guitar (4-string KS + body resonance).
    BassGuitar,
    /// Bowed string ensemble (violin/strings).
    Violin,
    /// A user-defined modular DSP graph instrument.
    Graph(GraphDefinition),
    /// Physical-model piano (bloop-phys: hammer ODE + DWGS + modal soundboard).
    PhysPiano,
    /// Salamander Grand Piano V3 multi-sampled piano. Holds path to Samples/ dir.
    SalamanderPiano(String),
}

impl InstrumentType {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "guitar" | "acoustic_guitar" => Some(InstrumentType::AcousticGuitar),
            "piano" => Some(InstrumentType::Piano),
            "drums" => Some(InstrumentType::Drums),
            "water_drop" | "waterdrop" | "water" => Some(InstrumentType::WaterDrop),
            "rain" => Some(InstrumentType::Rain),
            "wind" | "breeze" => Some(InstrumentType::Wind),
            "leaf_drop" | "leafdrop" | "leaf" => Some(InstrumentType::LeafDrop),
            "grass" => Some(InstrumentType::Grass),
            "leaves" | "bush" => Some(InstrumentType::Leaves),
            "big_tree" | "bigtree" | "tree" => Some(InstrumentType::BigTree),
            "banyan" | "banyan_tree" => Some(InstrumentType::Banyan),
            "synth" | "synth_lead" | "lead" => Some(InstrumentType::SynthLead),
            "synth_bass" | "bass" => Some(InstrumentType::SynthBass),
            "synth_pad" | "pad" => Some(InstrumentType::SynthPad),
            "synth_chip" | "chiptune" | "chip" => Some(InstrumentType::SynthChip),
            "electric_guitar" | "eguitar" | "distortion_guitar" => {
                Some(InstrumentType::ElectricGuitar)
            }
            "ks_guitar" | "guitar_ks" | "karplus_guitar" => Some(InstrumentType::KsGuitar),
            "bass_guitar" | "bass_gtr" => Some(InstrumentType::BassGuitar),
            "violin" | "strings" | "bowed" => Some(InstrumentType::Violin),
            "phys_piano" | "physpiano" | "piano_phys" => Some(InstrumentType::PhysPiano),
            "salamander_piano" | "salamander" | "sala_piano" => Some(
                InstrumentType::SalamanderPiano(
                    "bloop-phys/sample_piano/SalamanderGrandPiano/Samples".to_string(),
                ),
            ),
            _ => None,
        }
    }
}

/// A single track in a song — holds events for one instrument.
#[derive(Debug, Clone)]
pub struct Track {
    pub name: String,
    pub instrument: InstrumentType,
    pub events: Vec<TrackEvent>,
    pub volume: f32,
    /// Stereo pan position: -1.0 = full left, 0.0 = center, 1.0 = full right.
    pub pan: f32,
    /// Per-track EQ settings (10 bands, gains in dB).
    /// None means flat (no EQ applied).
    pub eq_gains: Option<[f32; 10]>,
    /// Per-track instrument parameter overrides (applied before playback starts).
    pub instrument_params: HashMap<String, f32>,
}

impl Track {
    pub fn new(name: String, instrument: InstrumentType) -> Self {
        Self {
            name,
            instrument,
            events: Vec::new(),
            volume: 0.8,
            pan: 0.0,
            eq_gains: None,
            instrument_params: HashMap::new(),
        }
    }

    /// Add a TrackEvent.
    pub fn add_event(&mut self, event: TrackEvent) {
        self.events.push(event);
    }

    /// Convenience: add a plain NoteEvent wrapped as TrackEvent::Note.
    pub fn add_note_event(&mut self, event: NoteEvent) {
        self.events.push(TrackEvent::Note(event));
    }

    /// Sort events by beat time.
    pub fn sort_events(&mut self) {
        self.events
            .sort_by(|a, b| a.beat().partial_cmp(&b.beat()).unwrap());
    }

    /// Get the total duration of this track in beats (based on Note events only).
    pub fn duration_beats(&self) -> f32 {
        self.events
            .iter()
            .filter_map(|e| e.as_note())
            .map(|n| n.beat + n.duration_beats)
            .fold(0.0f32, f32::max)
    }

    /// Count of Note events only (used by TUI).
    pub fn note_count(&self) -> usize {
        self.events.iter().filter(|e| e.as_note().is_some()).count()
    }
}
