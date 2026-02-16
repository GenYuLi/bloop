use crate::dsp::effects::{Chorus, Delay, EffectChain, Reverb};
use crate::dsp::envelope::Adsr;
use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::oscillator::{Oscillator, Waveform};
use crate::synth::instrument::{midi_to_freq, Instrument};
use crate::synth::voice::VoiceAllocator;

const MAX_VOICES: usize = 16;

/// General-purpose subtractive synthesizer.
///
/// Dual oscillators (detunable) → ADSR envelope → lowpass filter → effect chain.
/// Used for lead, bass, pad, and chiptune presets.
pub struct SynthLead {
    voice_alloc: VoiceAllocator,
    /// Per-voice: two oscillators (osc1 + detuned osc2)
    oscillators: Vec<[Oscillator; 2]>,
    envelopes: Vec<Adsr>,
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
        let oscillators: Vec<[Oscillator; 2]> = (0..MAX_VOICES)
            .map(|_| {
                [
                    Oscillator::new(waveform, 440.0, sample_rate),
                    Oscillator::new(waveform, 440.0, sample_rate),
                ]
            })
            .collect();

        let envelopes: Vec<Adsr> = (0..MAX_VOICES)
            .map(|_| Adsr::new(attack, decay, sustain, release, sample_rate))
            .collect();

        let filter = BiquadFilter::new(FilterType::LowPass, filter_cutoff, filter_q, sample_rate);

        Self {
            voice_alloc: VoiceAllocator::new(MAX_VOICES),
            oscillators,
            envelopes,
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

    /// Saw pad — lush string-like pad.
    pub fn pad(sample_rate: f32) -> Self {
        let mut fx = EffectChain::new();
        fx.chorus = Some(Chorus::new(0.8, 3.0, 0.4, sample_rate));
        fx.reverb = Some(Reverb::new(2.5, 0.3, sample_rate));
        Self::new(
            Waveform::Saw,
            12.0,   // wider detune for lush pad
            2000.0,
            0.707,
            0.3, 0.2, 0.6, 1.0,
            fx,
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
}

impl Instrument for SynthLead {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let idx = self.voice_alloc.note_on(note, velocity);
        let freq = midi_to_freq(note);
        let ratio = self.detune_ratio();

        self.oscillators[idx][0].set_frequency(freq);
        self.oscillators[idx][0].waveform = self.waveform;
        self.oscillators[idx][0].reset();

        self.oscillators[idx][1].set_frequency(freq * ratio);
        self.oscillators[idx][1].waveform = self.waveform;
        self.oscillators[idx][1].reset();

        self.envelopes[idx] = Adsr::new(
            self.adsr_a, self.adsr_d, self.adsr_s, self.adsr_r, self.sample_rate,
        );
        self.envelopes[idx].trigger();
    }

    fn note_off(&mut self, note: u8) {
        let released = self.voice_alloc.note_off(note);
        for idx in released {
            self.envelopes[idx].release();
        }
    }

    fn process(&mut self) -> f32 {
        let mut sum = 0.0;
        for (i, voice) in self.voice_alloc.voices().iter().enumerate() {
            if !voice.active && !self.envelopes[i].is_active() {
                continue;
            }
            let osc1 = self.oscillators[i][0].next_sample();
            let osc2 = self.oscillators[i][1].next_sample();
            let mixed = (osc1 + osc2) * 0.5;
            let env = self.envelopes[i].next_sample();
            sum += mixed * env * voice.velocity;
        }

        // Global filter
        let filtered = self.filter.process(sum);

        // Effect chain
        let output = self.effect_chain.process(filtered);

        output.clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str {
        "Synth Lead"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        for osc_pair in &mut self.oscillators {
            osc_pair[0].set_sample_rate(rate);
            osc_pair[1].set_sample_rate(rate);
        }
        for env in &mut self.envelopes {
            env.set_sample_rate(rate);
        }
        self.filter.set_params(self.filter_cutoff, self.filter_q, rate);
    }
}
