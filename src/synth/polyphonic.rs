use crate::dsp::effects::EffectChain;
use crate::synth::instrument::{Instrument, ParamDescriptor};
use crate::synth::voice::VoiceAllocator;

/// Trait for a single audio-producing voice in a polyphonic instrument.
///
/// Each voice handles one note at a time. The `PolyphonicInstrument` wrapper
/// manages allocation, summing, effects, and clamping — eliminating boilerplate
/// that was previously duplicated across SynthLead, BowedStringEnsemble, Piano, etc.
pub trait Voice {
    fn note_on(&mut self, note: u8, velocity: f32);
    fn note_off(&mut self);
    fn process(&mut self) -> f32;
    fn is_active(&self) -> bool;
    fn set_sample_rate(&mut self, rate: f32);
}

/// Generic polyphonic instrument wrapper.
///
/// Handles voice allocation, per-voice processing, summing, effect chain,
/// and output clamping. Instruments only need to implement the `Voice` trait
/// for their per-voice logic.
pub struct PolyphonicInstrument<V: Voice> {
    voices: Vec<V>,
    voice_alloc: VoiceAllocator,
    pub effect_chain: EffectChain,
    gain: f32,
    inst_name: &'static str,
    sample_rate: f32,
}

impl<V: Voice> PolyphonicInstrument<V> {
    pub fn new(voices: Vec<V>, gain: f32, name: &'static str, sample_rate: f32) -> Self {
        let num_voices = voices.len();
        Self {
            voices,
            voice_alloc: VoiceAllocator::new(num_voices),
            effect_chain: EffectChain::new(),
            gain,
            inst_name: name,
            sample_rate,
        }
    }

    /// Set the effect chain (builder pattern).
    pub fn with_effects(mut self, chain: EffectChain) -> Self {
        self.effect_chain = chain;
        self
    }

    /// Access voices for custom inspection (e.g., TUI display).
    pub fn voices(&self) -> &[V] {
        &self.voices
    }
}

impl<V: Voice + Send + Sync> Instrument for PolyphonicInstrument<V> {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let idx = self.voice_alloc.note_on(note, velocity);
        self.voices[idx].note_on(note, velocity);
    }

    fn note_off(&mut self, note: u8) {
        let (released, count) = self.voice_alloc.note_off(note);
        for &idx in &released[..count] {
            self.voices[idx].note_off();
        }
    }

    fn process(&mut self) -> f32 {
        let sum: f32 = self
            .voices
            .iter_mut()
            .filter(|v| v.is_active())
            .map(|v| v.process())
            .sum();
        let scaled = sum * self.gain;
        self.effect_chain.process(scaled)
    }

    fn name(&self) -> &str {
        self.inst_name
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        for voice in &mut self.voices {
            voice.set_sample_rate(rate);
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor {
                id: "gain", name: "Gain",
                min: 0.05, max: 1.0, default: 0.25, value: self.gain,
                unit: "", step: 0.01,
            },
        ]
    }

    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String> {
        match id {
            "gain" => self.gain = value.clamp(0.05, 1.0),
            _ => return Err(format!("Unknown param: '{}'", id)),
        }
        Ok(())
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "gain" => Some(self.gain),
            _ => None,
        }
    }
}
