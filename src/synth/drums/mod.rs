pub mod kick;
pub mod snare;
pub mod hihat;
pub mod cymbal;

use crate::synth::instrument::Instrument;
use kick::Kick;
use snare::Snare;
use hihat::HiHat;
use cymbal::Cymbal;

/// MIDI note mapping for drum sounds (General MIDI compatible).
pub const KICK_NOTE: u8 = 36;
pub const SNARE_NOTE: u8 = 38;
pub const HIHAT_CLOSED_NOTE: u8 = 42;
pub const HIHAT_OPEN_NOTE: u8 = 46;
pub const CYMBAL_NOTE: u8 = 49;

/// A complete drum kit that routes MIDI notes to individual drum synthesizers.
pub struct DrumKit {
    kick: Kick,
    snare: Snare,
    hihat: HiHat,
    cymbal: Cymbal,
    sample_rate: f32,
}

impl DrumKit {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            kick: Kick::new(sample_rate),
            snare: Snare::new(sample_rate),
            hihat: HiHat::new(sample_rate),
            cymbal: Cymbal::new(sample_rate),
            sample_rate,
        }
    }
}

impl Instrument for DrumKit {
    fn note_on(&mut self, note: u8, velocity: f32) {
        match note {
            KICK_NOTE => self.kick.trigger(velocity),
            SNARE_NOTE => self.snare.trigger(velocity),
            HIHAT_CLOSED_NOTE => self.hihat.trigger(velocity, false),
            HIHAT_OPEN_NOTE => self.hihat.trigger(velocity, true),
            CYMBAL_NOTE => self.cymbal.trigger(velocity),
            _ => {} // Unknown drum note, ignore
        }
    }

    fn note_off(&mut self, _note: u8) {
        // Drums are triggered, not held
    }

    fn process(&mut self) -> f32 {
        let k = self.kick.process();
        let s = self.snare.process();
        let h = self.hihat.process();
        let c = self.cymbal.process();

        (k + s + h + c).clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str {
        "Drums"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.kick.set_sample_rate(rate);
        self.snare.set_sample_rate(rate);
        self.hihat.set_sample_rate(rate);
        self.cymbal.set_sample_rate(rate);
    }
}
