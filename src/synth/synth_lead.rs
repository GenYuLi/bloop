use crate::dsp::effects::{Chorus, Delay, EffectChain};
use crate::dsp::envelope::Adsr;
use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::oscillator::{Oscillator, Waveform};
use crate::synth::instrument::{midi_to_freq, Instrument, ParamDescriptor};
use crate::synth::voice::VoiceAllocator;

const MAX_VOICES: usize = 16;

/// Maximum portamento glide time in seconds (when portamento_time = 1.0)
const PORTAMENTO_MAX_TIME_S: f32 = 0.5;
/// Minimum portamento smoothing coefficient (prevents division by zero)
const PORTAMENTO_MIN_COEFF: f32 = 1.0;

/// General-purpose subtractive synthesizer.
///
/// Dual oscillators (detunable) → ADSR envelope → lowpass filter → effect chain.
/// Used for lead, bass, pad, and chiptune presets.
pub struct SynthLead {
    voice_alloc: VoiceAllocator,
    /// Per-voice: two oscillators (osc1 + detuned osc2)
    oscillators: [[Oscillator; 2]; MAX_VOICES],
    envelopes: [Adsr; MAX_VOICES],
    /// Per-voice current frequency (smoothed toward target for portamento)
    current_freq: [f32; MAX_VOICES],
    /// Per-voice target frequency (set on note_on)
    target_freq: [f32; MAX_VOICES],
    filter: BiquadFilter,
    pub waveform: Waveform,
    pub detune_cents: f32,
    pub filter_cutoff: f32,
    pub filter_q: f32,
    effect_chain: EffectChain,
    sample_rate: f32,
    // ADSR params stored for cloning to new voices
    adsr_a: f32,
    adsr_d: f32,
    adsr_s: f32,
    adsr_r: f32,
    /// Portamento time: 0.0 = instant (no glide), 1.0 = ~500ms glide
    portamento_time: f32,
    /// Per-sample smoothing coefficient derived from portamento_time and sample_rate
    glide_coeff: f32,
}

impl SynthLead {
    pub fn new(
        waveform: Waveform,
        detune_cents: f32,
        filter_cutoff: f32,
        filter_q: f32,
        attack: f32,
        decay: f32,
        sustain: f32,
        release: f32,
        effect_chain: EffectChain,
        sample_rate: f32,
    ) -> Self {
        let oscillators: [[Oscillator; 2]; MAX_VOICES] = std::array::from_fn(|_| {
            [
                Oscillator::new(waveform, 440.0, sample_rate),
                Oscillator::new(waveform, 440.0, sample_rate),
            ]
        });

        let envelopes: [Adsr; MAX_VOICES] =
            std::array::from_fn(|_| Adsr::new(attack, decay, sustain, release, sample_rate));

        let filter = BiquadFilter::new(FilterType::LowPass, filter_cutoff, filter_q, sample_rate);

        Self {
            voice_alloc: VoiceAllocator::new(MAX_VOICES),
            oscillators,
            envelopes,
            current_freq: [440.0; MAX_VOICES],
            target_freq: [440.0; MAX_VOICES],
            filter,
            waveform,
            detune_cents,
            filter_cutoff,
            filter_q,
            effect_chain,
            sample_rate,
            adsr_a: attack,
            adsr_d: decay,
            adsr_s: sustain,
            adsr_r: release,
            portamento_time: 0.0,
            glide_coeff: PORTAMENTO_MIN_COEFF,
        }
    }

    /// Square wave lead — Undertale main melody sound.
    pub fn lead(sample_rate: f32) -> Self {
        let mut fx = EffectChain::new();
        fx.chorus = Some(Chorus::new(1.5, 2.0, 0.3, sample_rate));
        fx.delay = Some(Delay::new(0.3, 0.3, 0.2, sample_rate));
        Self::new(
            Waveform::Square,
            8.0,    // slight detune for thickness
            3000.0, // LP cutoff
            0.707,
            0.01, 0.1, 0.7, 0.3,
            fx,
            sample_rate,
        )
    }

    /// Saw bass — sub bass preset.
    pub fn bass(sample_rate: f32) -> Self {
        Self::new(
            Waveform::Saw,
            3.0,
            800.0,
            0.707,
            0.005, 0.1, 0.8, 0.1,
            EffectChain::new(),
            sample_rate,
        )
    }

    /// Square chiptune — 8-bit style.
    pub fn chiptune(sample_rate: f32) -> Self {
        Self::new(
            Waveform::Square,
            0.0,    // no detune for pure 8-bit
            8000.0, // bright
            0.707,
            0.001, 0.05, 0.9, 0.05,
            EffectChain::new(),
            sample_rate,
        )
    }

    fn detune_ratio(&self) -> f32 {
        2.0f32.powf(self.detune_cents / 1200.0)
    }

    /// Compute per-sample glide coefficient from portamento_time (0.0–1.0).
    /// Returns 1.0 (instant) when time is 0, smaller values for slower glide.
    fn compute_glide_coeff(portamento_time: f32, sample_rate: f32) -> f32 {
        if portamento_time <= 0.0 {
            return PORTAMENTO_MIN_COEFF;
        }
        // Time constant in seconds, linearly mapped from portamento_time
        let time_s = portamento_time * PORTAMENTO_MAX_TIME_S;
        // Exponential smoothing: coeff = 1 - e^(-1 / (time_s * sample_rate))
        let samples = time_s * sample_rate;
        if samples < 1.0 {
            return PORTAMENTO_MIN_COEFF;
        }
        1.0 - (-1.0 / samples).exp()
    }

}

impl Instrument for SynthLead {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let freq = midi_to_freq(note);

        // Check if this voice was previously active (for portamento)
        let idx = self.voice_alloc.note_on(note, velocity);
        let was_active = self.envelopes[idx].is_active();

        self.target_freq[idx] = freq;

        if was_active && self.portamento_time > 0.0 {
            // Portamento: keep current_freq where it is, glide toward target
            // Don't reset oscillators — continuous phase for smooth glide
        } else {
            // No portamento or fresh voice: jump to target frequency instantly
            self.current_freq[idx] = freq;
            self.oscillators[idx][0].reset();
            self.oscillators[idx][1].reset();
        }

        let ratio = self.detune_ratio();
        self.oscillators[idx][0].set_frequency(self.current_freq[idx]);
        self.oscillators[idx][0].waveform = self.waveform;

        self.oscillators[idx][1].set_frequency(self.current_freq[idx] * ratio);
        self.oscillators[idx][1].waveform = self.waveform;

        self.envelopes[idx] = Adsr::new(
            self.adsr_a, self.adsr_d, self.adsr_s, self.adsr_r, self.sample_rate,
        );
        self.envelopes[idx].trigger();
    }

    fn note_off(&mut self, note: u8) {
        let (released, count) = self.voice_alloc.note_off(note);
        for &idx in &released[..count] {
            self.envelopes[idx].release();
        }
    }

    fn process(&mut self) -> f32 {
        let glide_coeff = self.glide_coeff;
        let detune_ratio = self.detune_ratio();

        let mut sum = 0.0;
        for i in 0..MAX_VOICES {
            let voice = &self.voice_alloc.voices()[i];
            if !voice.active && !self.envelopes[i].is_active() {
                continue;
            }
            let velocity = voice.velocity;

            // Portamento: smoothly interpolate current_freq toward target_freq
            let cur = self.current_freq[i];
            let tgt = self.target_freq[i];
            if (cur - tgt).abs() > 0.01 {
                self.current_freq[i] = cur + (tgt - cur) * glide_coeff;
                self.oscillators[i][0].set_frequency(self.current_freq[i]);
                self.oscillators[i][1].set_frequency(self.current_freq[i] * detune_ratio);
            }

            let osc1 = self.oscillators[i][0].next_sample();
            let osc2 = self.oscillators[i][1].next_sample();
            let mixed = (osc1 + osc2) * 0.5;
            let env = self.envelopes[i].next_sample();
            sum += mixed * env * velocity;
        }

        // Global filter
        let filtered = self.filter.process(sum);

        // Effect chain
        self.effect_chain.process(filtered)
    }

    fn name(&self) -> &str {
        "Synth Lead"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.glide_coeff = Self::compute_glide_coeff(self.portamento_time, rate);
        for osc_pair in &mut self.oscillators {
            osc_pair[0].set_sample_rate(rate);
            osc_pair[1].set_sample_rate(rate);
        }
        for env in &mut self.envelopes {
            env.set_sample_rate(rate);
        }
        self.filter.set_params(self.filter_cutoff, self.filter_q, rate);
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor {
                id: "detune_cents", name: "Detune",
                min: 0.0, max: 50.0, default: 8.0, value: self.detune_cents,
                unit: "cents", step: 0.5,
            },
            ParamDescriptor {
                id: "filter_cutoff", name: "Filter Cutoff",
                min: 100.0, max: 12000.0, default: 3000.0, value: self.filter_cutoff,
                unit: "Hz", step: 50.0,
            },
            ParamDescriptor {
                id: "filter_q", name: "Filter Q",
                min: 0.1, max: 10.0, default: 0.707, value: self.filter_q,
                unit: "", step: 0.1,
            },
            ParamDescriptor {
                id: "adsr_a", name: "Attack",
                min: 0.001, max: 2.0, default: 0.01, value: self.adsr_a,
                unit: "s", step: 0.01,
            },
            ParamDescriptor {
                id: "adsr_d", name: "Decay",
                min: 0.001, max: 2.0, default: 0.1, value: self.adsr_d,
                unit: "s", step: 0.01,
            },
            ParamDescriptor {
                id: "adsr_s", name: "Sustain",
                min: 0.0, max: 1.0, default: 0.7, value: self.adsr_s,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "adsr_r", name: "Release",
                min: 0.01, max: 5.0, default: 0.3, value: self.adsr_r,
                unit: "s", step: 0.01,
            },
            ParamDescriptor {
                id: "portamento_time", name: "Portamento",
                min: 0.0, max: 1.0, default: 0.0, value: self.portamento_time,
                unit: "", step: 0.01,
            },
        ]
    }

    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String> {
        match id {
            "detune_cents" => self.detune_cents = value.clamp(0.0, 50.0),
            "filter_cutoff" => {
                self.filter_cutoff = value.clamp(100.0, 12000.0);
                self.filter.set_params(self.filter_cutoff, self.filter_q, self.sample_rate);
            }
            "filter_q" => {
                self.filter_q = value.clamp(0.1, 10.0);
                self.filter.set_params(self.filter_cutoff, self.filter_q, self.sample_rate);
            }
            "adsr_a" => self.adsr_a = value.clamp(0.001, 2.0),
            "adsr_d" => self.adsr_d = value.clamp(0.001, 2.0),
            "adsr_s" => self.adsr_s = value.clamp(0.0, 1.0),
            "adsr_r" => self.adsr_r = value.clamp(0.01, 5.0),
            "portamento_time" | "portamento" => {
                self.portamento_time = value.clamp(0.0, 1.0);
                self.glide_coeff = Self::compute_glide_coeff(self.portamento_time, self.sample_rate);
            }
            _ => return Err(format!("Unknown synth param: '{}'", id)),
        }
        Ok(())
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "detune_cents" => Some(self.detune_cents),
            "filter_cutoff" => Some(self.filter_cutoff),
            "filter_q" => Some(self.filter_q),
            "adsr_a" => Some(self.adsr_a),
            "adsr_d" => Some(self.adsr_d),
            "adsr_s" => Some(self.adsr_s),
            "adsr_r" => Some(self.adsr_r),
            "portamento_time" | "portamento" => Some(self.portamento_time),
            _ => None,
        }
    }
}
