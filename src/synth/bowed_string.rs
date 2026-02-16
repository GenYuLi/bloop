use crate::dsp::delay_line::DelayLine;
use crate::dsp::effects::{Chorus, EffectChain, Reverb};
use crate::dsp::envelope::Adsr;
use crate::dsp::filter::{BiquadFilter, FilterType, OnePole};
use crate::synth::instrument::midi_to_freq;
use crate::synth::polyphonic::{PolyphonicInstrument, Voice};

/// Digital waveguide bowed string model (Smith 1986).
///
/// The bow contact point divides the string into two segments, each
/// modelled as a delay line. A nonlinear friction curve couples the
/// bow velocity to the string, producing self-sustained oscillation.
///
/// Key tuning notes:
/// - friction `a` parameter controls stick/slip transition width
/// - bow_position at 0.12 avoids wolf-note instability
/// - reflection_filter smooths the nut reflection (real nut absorbs HF)
/// - body resonance gives the characteristic violin formants
pub struct BowedStringVoice {
    delay_upper: DelayLine,
    delay_lower: DelayLine,
    bow_velocity: f32,
    bow_force: f32,
    bow_position: f32,
    body: [BiquadFilter; 3],
    loss: OnePole,
    reflection_filter: OnePole,
    brightness_filter: BiquadFilter,
    envelope: Adsr,
    note: u8,
    active: bool,
    sample_rate: f32,
    /// Previous string velocity at bow for smoothing
    prev_string_vel: f32,
}

impl BowedStringVoice {
    fn new(sample_rate: f32) -> Self {
        let body = [
            // Violin body resonances (air mode, plate mode, bridge)
            BiquadFilter::new(FilterType::BandPass, 280.0, 3.0, sample_rate),
            BiquadFilter::new(FilterType::BandPass, 580.0, 2.5, sample_rate),
            BiquadFilter::new(FilterType::BandPass, 1000.0, 2.0, sample_rate),
        ];

        // Brightness filter: gentle LP to tame harsh upper harmonics
        let brightness_filter = BiquadFilter::new(FilterType::LowPass, 6000.0, 0.707, sample_rate);

        Self {
            delay_upper: DelayLine::new(1),
            delay_lower: DelayLine::new(1),
            bow_velocity: 0.0,
            bow_force: 0.0,
            bow_position: 0.12, // bow ~1/8 from bridge (typical playing position)
            body,
            loss: OnePole::new(0.05),
            reflection_filter: OnePole::new(0.15),
            brightness_filter,
            // Slow attack simulates bow catching the string gradually
            envelope: Adsr::new(0.15, 0.08, 0.80, 0.25, sample_rate),
            note: 0,
            active: false,
            sample_rate,
            prev_string_vel: 0.0,
        }
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        let freq = midi_to_freq(note);
        let total_len = (self.sample_rate / freq) as usize;
        let upper_len = ((total_len as f32) * self.bow_position) as usize;
        let lower_len = total_len.saturating_sub(upper_len);

        self.delay_upper = DelayLine::new(upper_len.max(2));
        self.delay_lower = DelayLine::new(lower_len.max(2));

        // Bow velocity scales with velocity — controls loudness
        self.bow_velocity = 0.15 + 0.15 * velocity;
        // Bow force controls how hard the bow presses — affects tone
        self.bow_force = 0.6 + 0.3 * velocity;
        self.note = note;
        self.active = true;
        self.prev_string_vel = 0.0;

        // Higher notes get slightly more loss (shorter strings lose energy faster)
        let brightness = 0.03 + 0.10 * (note as f32 / 127.0);
        self.loss.set_coeff(brightness);

        // Slower attack for lower notes (heavier strings take longer to speak)
        let attack = 0.12 + 0.08 * (1.0 - note as f32 / 127.0);
        self.envelope = Adsr::new(attack, 0.08, 0.80, 0.25, self.sample_rate);
        self.envelope.trigger();
    }

    fn note_off(&mut self) {
        self.envelope.release();
    }

    fn process(&mut self) -> f32 {
        if !self.envelope.is_active() {
            self.active = false;
            return 0.0;
        }

        let env = self.envelope.next_sample();
        if env < 0.0001 {
            return 0.0;
        }

        let bow_vel = self.bow_velocity * env;

        // Read from both sides of the bow contact point
        let v_upper = self.delay_upper.read();
        let v_lower = self.delay_lower.read();

        // String velocity at bow contact point (smoothed to avoid instability)
        let string_vel = v_upper + v_lower;
        let smooth_vel = string_vel * 0.7 + self.prev_string_vel * 0.3;
        self.prev_string_vel = smooth_vel;

        // Relative velocity between bow and string
        let delta_v = bow_vel - smooth_vel;

        // Nonlinear friction curve (Friedlander approximation):
        // f(x) = x * exp(-a * x^2)
        // `a` controls stick-slip transition: lower = wider stick region
        let a = 50.0;
        let friction = delta_v * (-a * delta_v * delta_v).exp();
        let force = self.bow_force * friction;

        // Inject force into both delay lines
        let upper_in = v_lower + force;
        let lower_in = v_upper + force;

        // Nut reflection: invert + smooth (nut absorbs high frequencies)
        let upper_reflected = self.reflection_filter.process(-upper_in);
        // Bridge side: loss filter (energy transferred to body)
        let lower_out = self.loss.process(lower_in);

        self.delay_upper.write(upper_reflected);
        self.delay_lower.write(lower_out);

        // Output from bridge side (lower delay line)
        let raw = v_lower;

        // Violin body resonance — gives the characteristic timbre
        let body_out = self.body[0].process(raw) * 0.35
            + self.body[1].process(raw) * 0.30
            + self.body[2].process(raw) * 0.20;

        let mixed = raw * 0.35 + body_out;

        // Tame harsh upper harmonics
        self.brightness_filter.process(mixed)
    }
}

impl Voice for BowedStringVoice {
    fn note_on(&mut self, note: u8, velocity: f32) {
        BowedStringVoice::note_on(self, note, velocity);
    }

    fn note_off(&mut self) {
        BowedStringVoice::note_off(self);
    }

    fn process(&mut self) -> f32 {
        BowedStringVoice::process(self)
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
    }
}

/// Constructor for a polyphonic bowed string ensemble (violin/strings).
/// 8-voice polyphony with chorus and reverb for a lush string section sound.
pub struct BowedStringEnsemble;

impl BowedStringEnsemble {
    pub fn new(sample_rate: f32) -> PolyphonicInstrument<BowedStringVoice> {
        let voices: Vec<BowedStringVoice> =
            (0..8).map(|_| BowedStringVoice::new(sample_rate)).collect();

        let mut fx = EffectChain::new();
        fx.chorus = Some(Chorus::new(0.8, 2.5, 0.3, sample_rate));
        fx.reverb = Some(Reverb::new(2.0, 0.25, sample_rate));

        PolyphonicInstrument::new(voices, 0.25, "Bowed Strings", sample_rate)
            .with_effects(fx)
    }
}
