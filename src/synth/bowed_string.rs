use crate::dsp::delay_line::DelayLine;
use crate::dsp::effects::{Chorus, EffectChain, Reverb};
use crate::dsp::envelope::Adsr;
use crate::dsp::filter::{BiquadFilter, FilterType, OnePole};
use crate::synth::instrument::{midi_to_freq, Instrument};
use crate::synth::voice::VoiceAllocator;

/// Digital waveguide bowed string model (Smith 1986).
///
/// The bow contact point divides the string into two segments, each
/// modelled as a delay line. A nonlinear friction curve couples the
/// bow velocity to the string, producing self-sustained oscillation.
struct BowedStringVoice {
    delay_upper: DelayLine,
    delay_lower: DelayLine,
    bow_velocity: f32,
    bow_force: f32,
    bow_position: f32,
    body: [BiquadFilter; 3],
    loss: OnePole,
    reflection_filter: OnePole,
    envelope: Adsr,
    note: u8,
    active: bool,
    sample_rate: f32,
}

impl BowedStringVoice {
    fn new(sample_rate: f32) -> Self {
        // Default to A4; delay lines resized on note_on
        let body = [
            BiquadFilter::new(FilterType::BandPass, 280.0, 3.0, sample_rate),
            BiquadFilter::new(FilterType::BandPass, 580.0, 2.5, sample_rate),
            BiquadFilter::new(FilterType::BandPass, 1000.0, 2.0, sample_rate),
        ];

        Self {
            delay_upper: DelayLine::new(1),
            delay_lower: DelayLine::new(1),
            bow_velocity: 0.0,
            bow_force: 0.0,
            bow_position: 0.13, // bow near bridge side (~1/8 of string)
            body,
            loss: OnePole::new(0.1),
            reflection_filter: OnePole::new(0.3),
            envelope: Adsr::new(0.08, 0.05, 0.85, 0.15, sample_rate),
            note: 0,
            active: false,
            sample_rate,
        }
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        let freq = midi_to_freq(note);
        let total_len = (self.sample_rate / freq) as usize;
        let upper_len = ((total_len as f32) * self.bow_position) as usize;
        let lower_len = total_len.saturating_sub(upper_len);

        self.delay_upper = DelayLine::new(upper_len.max(2));
        self.delay_lower = DelayLine::new(lower_len.max(2));

        self.bow_velocity = 0.2 * velocity;
        self.bow_force = 0.5 + 0.3 * velocity;
        self.note = note;
        self.active = true;

        // Higher notes get slightly more loss
        let brightness = 0.05 + 0.15 * (note as f32 / 127.0);
        self.loss.set_coeff(brightness);

        self.envelope = Adsr::new(0.08, 0.05, 0.85, 0.15, self.sample_rate);
        self.envelope.trigger();
    }

    fn note_off(&mut self) {
        self.envelope.release();
    }

    fn process(&mut self) -> f32 {
        if !self.active && !self.envelope.is_active() {
            return 0.0;
        }

        let env = self.envelope.next_sample();
        if env < 0.0001 && !self.active {
            return 0.0;
        }

        let bow_vel = self.bow_velocity * env;

        // Read from both sides of the bow contact point
        let v_upper = self.delay_upper.read();
        let v_lower = self.delay_lower.read();

        // String velocity at bow contact point
        let string_vel = v_upper + v_lower;

        // Relative velocity between bow and string
        let delta_v = bow_vel - string_vel;

        // Nonlinear friction curve (Friedlander approximation):
        // f(x) = x * exp(-a * x^2)
        let a = 100.0;
        let friction = delta_v * (-a * delta_v * delta_v).exp();
        let force = self.bow_force * friction;

        // Inject force into both delay lines
        let upper_in = v_lower + force;
        let lower_in = v_upper + force;

        // Apply loss and reflection at the boundaries
        let upper_reflected = self.reflection_filter.process(-upper_in);
        let lower_out = self.loss.process(lower_in);

        self.delay_upper.write(upper_reflected);
        self.delay_lower.write(lower_out);

        // Output from bridge side (lower delay line)
        let raw = v_lower;

        // Violin body resonance
        let body_out = self.body[0].process(raw) * 0.35
            + self.body[1].process(raw) * 0.35
            + self.body[2].process(raw) * 0.20;

        let output = raw * 0.4 + body_out;
        output
    }
}

/// A polyphonic bowed string ensemble (violin/strings).
///
/// 8-voice polyphony with chorus and reverb for a lush string section sound.
pub struct BowedStringEnsemble {
    voices: Vec<BowedStringVoice>,
    voice_alloc: VoiceAllocator,
    effect_chain: EffectChain,
    sample_rate: f32,
}

impl BowedStringEnsemble {
    pub fn new(sample_rate: f32) -> Self {
        let voices: Vec<BowedStringVoice> =
            (0..8).map(|_| BowedStringVoice::new(sample_rate)).collect();

        let mut effect_chain = EffectChain::new();
        effect_chain.chorus = Some(Chorus::new(0.8, 2.0, 0.3, sample_rate));
        effect_chain.reverb = Some(Reverb::new(2.0, 0.25, sample_rate));

        Self {
            voices,
            voice_alloc: VoiceAllocator::new(8),
            effect_chain,
            sample_rate,
        }
    }
}

impl Instrument for BowedStringEnsemble {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let idx = self.voice_alloc.note_on(note, velocity);
        self.voices[idx].note_on(note, velocity);
    }

    fn note_off(&mut self, note: u8) {
        let released = self.voice_alloc.note_off(note);
        for idx in released {
            self.voices[idx].note_off();
        }
    }

    fn process(&mut self) -> f32 {
        let mut sum = 0.0;
        for voice in &mut self.voices {
            sum += voice.process();
        }
        // Scale to prevent clipping
        sum *= 0.3;

        let output = self.effect_chain.process(sum);
        output.clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str {
        "Bowed Strings"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        for voice in &mut self.voices {
            voice.sample_rate = rate;
        }
    }
}
