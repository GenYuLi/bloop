use std::f32::consts::PI;

use crate::dsp::effects::{Chorus, Delay, EffectChain, Reverb};
use crate::dsp::envelope::Adsr;
use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::oscillator::Waveform;
use crate::synth::instrument::{midi_to_freq, Instrument, ParamDescriptor};
use crate::synth::voice::VoiceAllocator;

/// Maximum polyphony.
const MAX_VOICES: usize = 16;
/// Maximum unison oscillators per voice.
const MAX_UNISON: usize = 7;

/// Roland JP-8000 Supersaw detune ratios (Adam Szabo 2010).
/// Pairs: (inner, mid, outer) — applied as ±ratio around center frequency.
const DETUNE_RATIOS: [f32; 3] = [0.015, 0.042, 0.073];

/// Unison voice mix levels: center=1.0, inner=0.85, mid=0.7, outer=0.6.
const UNISON_MIX: [f32; 4] = [1.0, 0.85, 0.7, 0.6];

/// LFO modulation target.
#[derive(Debug, Clone, Copy, PartialEq)]
enum LfoTarget {
    Cutoff,
    Amplitude,
    Pitch,
}

/// Per-voice state for the pad synthesizer.
struct PadVoice {
    /// Phase accumulators for up to 7 unison oscillators.
    phases: [f32; MAX_UNISON],
    /// Sub-oscillator phase (-1 octave).
    sub_phase: f32,
    /// Amplitude envelope.
    amp_env: Adsr,
    /// Filter envelope (controls cutoff sweep).
    filter_env: Adsr,
    /// Base frequency (Hz).
    freq: f32,
}

impl PadVoice {
    fn new(sample_rate: f32) -> Self {
        Self {
            phases: [0.0; MAX_UNISON],
            sub_phase: 0.0,
            amp_env: Adsr::new(0.4, 0.3, 0.7, 1.5, sample_rate),
            filter_env: Adsr::new(0.8, 1.0, 0.3, 2.0, sample_rate),
            freq: 440.0,
        }
    }
}

/// Supersaw pad synthesizer with native stereo output.
///
/// Architecture per voice:
/// ```text
/// UnisonOsc (1-7 detuned saws) + SubOsc (-1 oct)
///   → mix with stereo spread
///   → Filter (LP, cutoff modulated by filter ADSR + LFO)
///   → Amplitude ADSR
/// All voices summed → EffectChain (stereo)
/// ```
pub struct SynthPad {
    voice_alloc: VoiceAllocator,
    voices: Vec<PadVoice>,
    /// Lowpass filter (shared across voices, L channel).
    filter_l: BiquadFilter,
    /// Lowpass filter (R channel, independent state).
    filter_r: BiquadFilter,
    effect_chain: EffectChain,
    sample_rate: f32,
    dt: f32,

    // === Oscillator params ===
    waveform: Waveform,
    /// Number of unison voices (1, 3, 5, or 7).
    unison_voices: usize,
    /// Detune spread: 0.0 = no detune, 1.0 = full Roland profile.
    detune_spread: f32,
    /// Stereo width: 0.0 = mono, 1.0 = full L/R spread.
    stereo_width: f32,
    /// Sub-oscillator level (0.0 = off, 1.0 = full).
    sub_level: f32,
    /// Sub-oscillator waveform (Sine or Square).
    sub_waveform: Waveform,

    // === Filter params ===
    /// Base filter cutoff (Hz).
    filter_cutoff: f32,
    filter_q: f32,
    /// Filter envelope amount: how much the filter ADSR opens the cutoff.
    /// In Hz above base_cutoff.
    filter_env_amount: f32,

    // === Amplitude ADSR (stored for cloning to new voices) ===
    amp_a: f32,
    amp_d: f32,
    amp_s: f32,
    amp_r: f32,

    // === Filter ADSR ===
    filt_a: f32,
    filt_d: f32,
    filt_s: f32,
    filt_r: f32,

    // === LFO ===
    lfo_phase: f32,
    lfo_rate: f32,
    lfo_depth: f32,
    lfo_target: LfoTarget,
    lfo_waveform: Waveform,

    // === Effects ===
    chorus_mix: f32,
    delay_time: f32,
    delay_feedback: f32,
    delay_mix: f32,
    reverb_decay: f32,
    reverb_mix: f32,
}

impl SynthPad {
    pub fn new(sample_rate: f32) -> Self {
        let voices: Vec<PadVoice> = (0..MAX_VOICES)
            .map(|_| PadVoice::new(sample_rate))
            .collect();

        let chorus_mix = 0.35;
        let delay_time = 0.4;
        let delay_feedback = 0.3;
        let delay_mix = 0.15;
        let reverb_decay = 3.0;
        let reverb_mix = 0.25;

        let mut fx = EffectChain::new();
        fx.chorus = Some(Chorus::new(0.6, 3.5, chorus_mix, sample_rate));
        fx.delay = Some(Delay::new(delay_time, delay_feedback, delay_mix, sample_rate));
        fx.reverb = Some(Reverb::new(reverb_decay, reverb_mix, sample_rate));

        Self {
            voice_alloc: VoiceAllocator::new(MAX_VOICES),
            voices,
            filter_l: BiquadFilter::new(FilterType::LowPass, 2000.0, 0.707, sample_rate),
            filter_r: BiquadFilter::new(FilterType::LowPass, 2000.0, 0.707, sample_rate),
            effect_chain: fx,
            sample_rate,
            dt: 1.0 / sample_rate,

            waveform: Waveform::Saw,
            unison_voices: 7,
            detune_spread: 0.5,
            stereo_width: 0.7,
            sub_level: 0.3,
            sub_waveform: Waveform::Sine,

            filter_cutoff: 800.0,
            filter_q: 0.707,
            filter_env_amount: 3000.0,

            amp_a: 0.4,
            amp_d: 0.3,
            amp_s: 0.7,
            amp_r: 1.5,

            filt_a: 0.8,
            filt_d: 1.0,
            filt_s: 0.3,
            filt_r: 2.0,

            lfo_phase: 0.0,
            lfo_rate: 0.3,
            lfo_depth: 0.0,
            lfo_target: LfoTarget::Cutoff,
            lfo_waveform: Waveform::Sine,

            chorus_mix,
            delay_time,
            delay_feedback,
            delay_mix,
            reverb_decay,
            reverb_mix,
        }
    }

    /// Warm pad preset: slow filter sweep, wide stereo.
    pub fn warm(sample_rate: f32) -> Self {
        let mut pad = Self::new(sample_rate);
        pad.filter_cutoff = 600.0;
        pad.filter_env_amount = 2500.0;
        pad.filt_a = 1.2;
        pad.filt_d = 1.5;
        pad.filt_s = 0.2;
        pad.amp_a = 0.6;
        pad.detune_spread = 0.4;
        pad
    }

    /// Bright pad preset: higher cutoff, faster attack.
    pub fn bright(sample_rate: f32) -> Self {
        let mut pad = Self::new(sample_rate);
        pad.filter_cutoff = 2000.0;
        pad.filter_env_amount = 4000.0;
        pad.filt_a = 0.3;
        pad.amp_a = 0.2;
        pad.detune_spread = 0.6;
        pad.stereo_width = 0.8;
        pad
    }

    /// Dark pad preset: low cutoff, no filter envelope, heavy sub.
    pub fn dark(sample_rate: f32) -> Self {
        let mut pad = Self::new(sample_rate);
        pad.filter_cutoff = 400.0;
        pad.filter_env_amount = 800.0;
        pad.filt_a = 2.0;
        pad.filt_d = 2.0;
        pad.filt_s = 0.5;
        pad.sub_level = 0.5;
        pad.lfo_rate = 0.15;
        pad.lfo_depth = 200.0;
        pad.lfo_target = LfoTarget::Cutoff;
        pad
    }

    /// String pad preset: triangle wave, subtle detune.
    pub fn strings(sample_rate: f32) -> Self {
        let mut pad = Self::new(sample_rate);
        pad.waveform = Waveform::Triangle;
        pad.filter_cutoff = 3000.0;
        pad.filter_env_amount = 1000.0;
        pad.detune_spread = 0.25;
        pad.sub_level = 0.0;
        pad.amp_a = 0.5;
        pad.amp_r = 2.0;
        pad
    }

    /// Apply a preset by index: 0=default, 1=warm, 2=bright, 3=dark, 4=strings.
    fn apply_preset(&mut self, idx: u8) {
        match idx {
            1 => {
                self.filter_cutoff = 600.0;
                self.filter_env_amount = 2500.0;
                self.filt_a = 1.2;
                self.filt_d = 1.5;
                self.filt_s = 0.2;
                self.amp_a = 0.6;
                self.detune_spread = 0.4;
            }
            2 => {
                self.filter_cutoff = 2000.0;
                self.filter_env_amount = 4000.0;
                self.filt_a = 0.3;
                self.amp_a = 0.2;
                self.detune_spread = 0.6;
                self.stereo_width = 0.8;
            }
            3 => {
                self.filter_cutoff = 400.0;
                self.filter_env_amount = 800.0;
                self.filt_a = 2.0;
                self.filt_d = 2.0;
                self.filt_s = 0.5;
                self.sub_level = 0.5;
                self.lfo_rate = 0.15;
                self.lfo_depth = 200.0;
                self.lfo_target = LfoTarget::Cutoff;
            }
            4 => {
                self.waveform = Waveform::Triangle;
                self.filter_cutoff = 3000.0;
                self.filter_env_amount = 1000.0;
                self.detune_spread = 0.25;
                self.sub_level = 0.0;
                self.amp_a = 0.5;
                self.amp_r = 2.0;
            }
            _ => {} // 0 or invalid: keep current settings
        }
    }

    /// Generate one sample from a single oscillator at the given waveform.
    #[inline]
    fn osc_sample(waveform: Waveform, phase: f32) -> f32 {
        match waveform {
            Waveform::Sine => (2.0 * PI * phase).sin(),
            Waveform::Saw => 2.0 * (phase - (phase + 0.5).floor()),
            Waveform::Square => if phase.fract() < 0.5 { 1.0 } else { -1.0 },
            Waveform::Triangle => {
                let p = phase.fract();
                if p < 0.25 { 4.0 * p }
                else if p < 0.75 { 2.0 - 4.0 * p }
                else { -4.0 + 4.0 * p }
            }
        }
    }

    /// Compute LFO value (bipolar, -1.0 to 1.0).
    #[inline]
    fn lfo_value(&self) -> f32 {
        Self::osc_sample(self.lfo_waveform, self.lfo_phase)
    }

    /// Stereo pan position for a unison voice index.
    /// Center voice = 0.0, pairs spread left/right.
    #[inline]
    fn unison_pan(idx: usize, total: usize) -> f32 {
        if total <= 1 { return 0.0; }
        match idx {
            0 => 0.0,                  // center
            1 => -0.33,               // inner left
            2 => 0.33,                // inner right
            3 => -0.66,               // mid left
            4 => 0.66,                // mid right
            5 => -1.0,               // outer left
            6 => 1.0,                // outer right
            _ => 0.0,
        }
    }

    /// Mix level for a unison voice by index.
    #[inline]
    fn unison_level(idx: usize) -> f32 {
        match idx {
            0 => UNISON_MIX[0],
            1 | 2 => UNISON_MIX[1],
            3 | 4 => UNISON_MIX[2],
            5 | 6 => UNISON_MIX[3],
            _ => 0.5,
        }
    }

}

/// Compute detuned frequency for a unison voice (free function to avoid borrow conflicts).
#[inline]
fn unison_freq(base_freq: f32, idx: usize, detune_spread: f32) -> f32 {
    if idx == 0 { return base_freq; }
    let pair = (idx - 1) / 2; // 0, 0, 1, 1, 2, 2
    let sign = if idx % 2 == 1 { -1.0 } else { 1.0 };
    let ratio = if pair < 3 { DETUNE_RATIOS[pair] } else { 0.1 };
    base_freq * (1.0 + sign * detune_spread * ratio)
}

impl Instrument for SynthPad {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let idx = self.voice_alloc.note_on(note, velocity);
        let voice = &mut self.voices[idx];
        voice.freq = midi_to_freq(note);

        // Reset oscillator phases with slight random offset for natural sound
        for i in 0..MAX_UNISON {
            // Use a simple deterministic "random" based on note + index
            voice.phases[i] = ((note as f32 * 0.123 + i as f32 * 0.371) % 1.0).abs();
        }
        voice.sub_phase = 0.0;

        // Reset envelopes
        voice.amp_env = Adsr::new(
            self.amp_a, self.amp_d, self.amp_s, self.amp_r, self.sample_rate,
        );
        voice.amp_env.trigger();

        voice.filter_env = Adsr::new(
            self.filt_a, self.filt_d, self.filt_s, self.filt_r, self.sample_rate,
        );
        voice.filter_env.trigger();
    }

    fn note_off(&mut self, note: u8) {
        let (released, count) = self.voice_alloc.note_off(note);
        for &idx in &released[..count] {
            self.voices[idx].amp_env.release();
            self.voices[idx].filter_env.release();
        }
    }

    fn process(&mut self) -> f32 {
        let [l, r] = self.process_stereo();
        (l + r) * 0.5
    }

    fn is_stereo(&self) -> bool {
        true
    }

    fn process_stereo(&mut self) -> [f32; 2] {
        let lfo = self.lfo_value();
        self.lfo_phase += self.lfo_rate * self.dt;
        if self.lfo_phase >= 1.0 { self.lfo_phase -= 1.0; }

        // Compute effective filter cutoff
        let mut cutoff = self.filter_cutoff;
        let mut amp_lfo_mod = 1.0;
        let mut pitch_lfo_mod = 0.0;

        match self.lfo_target {
            LfoTarget::Cutoff => {
                cutoff += lfo * self.lfo_depth;
            }
            LfoTarget::Amplitude => {
                amp_lfo_mod = 1.0 + lfo * self.lfo_depth * 0.01;
            }
            LfoTarget::Pitch => {
                pitch_lfo_mod = lfo * self.lfo_depth;
            }
        }

        let mut mix_l = 0.0f32;
        let mut mix_r = 0.0f32;
        let n_unison = self.unison_voices;
        let detune_spread = self.detune_spread;
        let stereo_width = self.stereo_width;
        let waveform = self.waveform;
        let sub_waveform = self.sub_waveform;
        let sub_level = self.sub_level;
        let dt = self.dt;

        for (vi, voice_slot) in self.voice_alloc.voices().iter().enumerate() {
            let voice = &mut self.voices[vi];

            if !voice_slot.active && !voice.amp_env.is_active() {
                continue;
            }

            let amp_env = voice.amp_env.next_sample();
            let filt_env = voice.filter_env.next_sample();

            if amp_env < 0.0001 {
                continue;
            }

            let base_freq = voice.freq * (1.0 + pitch_lfo_mod * 0.01);
            let vel = voice_slot.velocity;

            // Sum unison oscillators with stereo placement
            let mut voice_l = 0.0f32;
            let mut voice_r = 0.0f32;

            for u in 0..n_unison {
                let freq = unison_freq(base_freq, u, detune_spread);
                let sample = Self::osc_sample(waveform, voice.phases[u]);
                voice.phases[u] += freq * dt;
                if voice.phases[u] >= 1.0 { voice.phases[u] -= voice.phases[u].floor(); }

                let level = Self::unison_level(u);
                let pan = Self::unison_pan(u, n_unison) * stereo_width;
                // Simple linear pan: L = (1-pan)/2, R = (1+pan)/2
                let pan_l = ((1.0 - pan) * 0.5).clamp(0.0, 1.0);
                let pan_r = ((1.0 + pan) * 0.5).clamp(0.0, 1.0);
                voice_l += sample * level * pan_l;
                voice_r += sample * level * pan_r;
            }

            // Normalize by unison count
            let norm = 1.0 / (n_unison as f32).sqrt();
            voice_l *= norm;
            voice_r *= norm;

            // Sub-oscillator (mono, equal to both channels)
            if sub_level > 0.0 {
                let sub_freq = base_freq * 0.5; // -1 octave
                let sub = Self::osc_sample(sub_waveform, voice.sub_phase) * sub_level;
                voice.sub_phase += sub_freq * dt;
                if voice.sub_phase >= 1.0 { voice.sub_phase -= voice.sub_phase.floor(); }
                voice_l += sub;
                voice_r += sub;
            }

            // Apply envelopes
            let gain = amp_env * vel * amp_lfo_mod;
            mix_l += voice_l * gain;
            mix_r += voice_r * gain;

            // Accumulate filter envelope for cutoff modulation
            cutoff += filt_env * self.filter_env_amount / MAX_VOICES as f32;
        }

        // Apply filter (L/R independent)
        let effective_cutoff = cutoff.clamp(20.0, 18000.0);
        self.filter_l.set_params(effective_cutoff, self.filter_q, self.sample_rate);
        self.filter_r.set_params(effective_cutoff, self.filter_q, self.sample_rate);
        mix_l = self.filter_l.process(mix_l);
        mix_r = self.filter_r.process(mix_r);

        // Effect chain (stereo)
        self.effect_chain.process_stereo([mix_l, mix_r])
    }

    fn process_block_stereo(&mut self, output: &mut [f32]) {
        let frames = output.len() / 2;
        for i in 0..frames {
            let [l, r] = self.process_stereo();
            output[i * 2] = l;
            output[i * 2 + 1] = r;
        }
    }

    fn name(&self) -> &str {
        "Synth Pad"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.dt = 1.0 / rate;
        for voice in &mut self.voices {
            voice.amp_env.set_sample_rate(rate);
            voice.filter_env.set_sample_rate(rate);
        }
        self.filter_l.set_params(self.filter_cutoff, self.filter_q, rate);
        self.filter_r.set_params(self.filter_cutoff, self.filter_q, rate);
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor {
                id: "unison_voices", name: "Unison Voices",
                min: 1.0, max: 7.0, default: 7.0, value: self.unison_voices as f32,
                unit: "", step: 2.0,
            },
            ParamDescriptor {
                id: "detune_spread", name: "Detune Spread",
                min: 0.0, max: 1.0, default: 0.5, value: self.detune_spread,
                unit: "", step: 0.05,
            },
            ParamDescriptor {
                id: "stereo_width", name: "Stereo Width",
                min: 0.0, max: 1.0, default: 0.7, value: self.stereo_width,
                unit: "", step: 0.05,
            },
            ParamDescriptor {
                id: "sub_level", name: "Sub Level",
                min: 0.0, max: 1.0, default: 0.3, value: self.sub_level,
                unit: "", step: 0.05,
            },
            ParamDescriptor {
                id: "filter_cutoff", name: "Filter Cutoff",
                min: 20.0, max: 12000.0, default: 800.0, value: self.filter_cutoff,
                unit: "Hz", step: 50.0,
            },
            ParamDescriptor {
                id: "filter_q", name: "Filter Q",
                min: 0.1, max: 10.0, default: 0.707, value: self.filter_q,
                unit: "", step: 0.1,
            },
            ParamDescriptor {
                id: "filter_env_amount", name: "Filter Env Amount",
                min: 0.0, max: 8000.0, default: 3000.0, value: self.filter_env_amount,
                unit: "Hz", step: 100.0,
            },
            ParamDescriptor {
                id: "amp_a", name: "Amp Attack",
                min: 0.01, max: 4.0, default: 0.4, value: self.amp_a,
                unit: "s", step: 0.05,
            },
            ParamDescriptor {
                id: "amp_d", name: "Amp Decay",
                min: 0.01, max: 4.0, default: 0.3, value: self.amp_d,
                unit: "s", step: 0.05,
            },
            ParamDescriptor {
                id: "amp_s", name: "Amp Sustain",
                min: 0.0, max: 1.0, default: 0.7, value: self.amp_s,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "amp_r", name: "Amp Release",
                min: 0.05, max: 8.0, default: 1.5, value: self.amp_r,
                unit: "s", step: 0.1,
            },
            ParamDescriptor {
                id: "filt_a", name: "Filter Attack",
                min: 0.01, max: 6.0, default: 0.8, value: self.filt_a,
                unit: "s", step: 0.05,
            },
            ParamDescriptor {
                id: "filt_d", name: "Filter Decay",
                min: 0.01, max: 6.0, default: 1.0, value: self.filt_d,
                unit: "s", step: 0.05,
            },
            ParamDescriptor {
                id: "filt_s", name: "Filter Sustain",
                min: 0.0, max: 1.0, default: 0.3, value: self.filt_s,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "filt_r", name: "Filter Release",
                min: 0.05, max: 8.0, default: 2.0, value: self.filt_r,
                unit: "s", step: 0.1,
            },
            ParamDescriptor {
                id: "lfo_rate", name: "LFO Rate",
                min: 0.01, max: 10.0, default: 0.3, value: self.lfo_rate,
                unit: "Hz", step: 0.05,
            },
            ParamDescriptor {
                id: "lfo_depth", name: "LFO Depth",
                min: 0.0, max: 4000.0, default: 0.0, value: self.lfo_depth,
                unit: "", step: 10.0,
            },
            ParamDescriptor {
                id: "chorus_mix", name: "Chorus Mix",
                min: 0.0, max: 1.0, default: 0.35, value: self.chorus_mix,
                unit: "", step: 0.05,
            },
            ParamDescriptor {
                id: "delay_time", name: "Delay Time",
                min: 0.05, max: 1.0, default: 0.4, value: self.delay_time,
                unit: "s", step: 0.01,
            },
            ParamDescriptor {
                id: "delay_feedback", name: "Delay Feedback",
                min: 0.0, max: 0.9, default: 0.3, value: self.delay_feedback,
                unit: "", step: 0.05,
            },
            ParamDescriptor {
                id: "delay_mix", name: "Delay Mix",
                min: 0.0, max: 1.0, default: 0.15, value: self.delay_mix,
                unit: "", step: 0.05,
            },
            ParamDescriptor {
                id: "reverb_decay", name: "Reverb Decay",
                min: 0.1, max: 8.0, default: 3.0, value: self.reverb_decay,
                unit: "s", step: 0.1,
            },
            ParamDescriptor {
                id: "reverb_mix", name: "Reverb Mix",
                min: 0.0, max: 1.0, default: 0.25, value: self.reverb_mix,
                unit: "", step: 0.05,
            },
        ]
    }

    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String> {
        match id {
            "unison_voices" => {
                // Snap to odd values: 1, 3, 5, 7
                let v = (value.round() as usize).clamp(1, MAX_UNISON);
                self.unison_voices = if v <= 1 { 1 } else if v <= 3 { 3 } else if v <= 5 { 5 } else { 7 };
            }
            "detune_spread" => self.detune_spread = value.clamp(0.0, 1.0),
            "stereo_width" => self.stereo_width = value.clamp(0.0, 1.0),
            "sub_level" => self.sub_level = value.clamp(0.0, 1.0),
            "filter_cutoff" => {
                self.filter_cutoff = value.clamp(20.0, 12000.0);
                self.filter_l.set_params(self.filter_cutoff, self.filter_q, self.sample_rate);
                self.filter_r.set_params(self.filter_cutoff, self.filter_q, self.sample_rate);
            }
            "filter_q" => {
                self.filter_q = value.clamp(0.1, 10.0);
                self.filter_l.set_params(self.filter_cutoff, self.filter_q, self.sample_rate);
                self.filter_r.set_params(self.filter_cutoff, self.filter_q, self.sample_rate);
            }
            "filter_env_amount" => self.filter_env_amount = value.clamp(0.0, 8000.0),
            "amp_a" => self.amp_a = value.clamp(0.01, 4.0),
            "amp_d" => self.amp_d = value.clamp(0.01, 4.0),
            "amp_s" => self.amp_s = value.clamp(0.0, 1.0),
            "amp_r" => self.amp_r = value.clamp(0.05, 8.0),
            "filt_a" => self.filt_a = value.clamp(0.01, 6.0),
            "filt_d" => self.filt_d = value.clamp(0.01, 6.0),
            "filt_s" => self.filt_s = value.clamp(0.0, 1.0),
            "filt_r" => self.filt_r = value.clamp(0.05, 8.0),
            "lfo_rate" => self.lfo_rate = value.clamp(0.01, 10.0),
            "lfo_depth" => self.lfo_depth = value.clamp(0.0, 4000.0),
            "lfo_target" => {
                self.lfo_target = match value as u8 {
                    0 => LfoTarget::Cutoff,
                    1 => LfoTarget::Amplitude,
                    2 => LfoTarget::Pitch,
                    _ => LfoTarget::Cutoff,
                };
            }
            "chorus_mix" => {
                self.chorus_mix = value.clamp(0.0, 1.0);
                if let Some(ref mut c) = self.effect_chain.chorus {
                    c.mix = self.chorus_mix;
                }
            }
            "delay_time" => {
                self.delay_time = value.clamp(0.05, 1.0);
                self.effect_chain.delay = Some(Delay::new(
                    self.delay_time, self.delay_feedback, self.delay_mix, self.sample_rate,
                ));
            }
            "delay_feedback" => {
                self.delay_feedback = value.clamp(0.0, 0.9);
                if let Some(ref mut d) = self.effect_chain.delay {
                    d.feedback = self.delay_feedback;
                }
            }
            "delay_mix" => {
                self.delay_mix = value.clamp(0.0, 1.0);
                if let Some(ref mut d) = self.effect_chain.delay {
                    d.mix = self.delay_mix;
                }
            }
            "reverb_decay" => {
                self.reverb_decay = value.clamp(0.1, 8.0);
                self.effect_chain.reverb = Some(Reverb::new(
                    self.reverb_decay, self.reverb_mix, self.sample_rate,
                ));
            }
            "reverb_mix" => {
                self.reverb_mix = value.clamp(0.0, 1.0);
                if let Some(ref mut r) = self.effect_chain.reverb {
                    r.mix = self.reverb_mix;
                }
            }
            "preset" => {
                self.apply_preset(value as u8);
            }
            _ => return Err(format!("Unknown pad param: '{}'", id)),
        }
        Ok(())
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "unison_voices" => Some(self.unison_voices as f32),
            "detune_spread" => Some(self.detune_spread),
            "stereo_width" => Some(self.stereo_width),
            "sub_level" => Some(self.sub_level),
            "filter_cutoff" => Some(self.filter_cutoff),
            "filter_q" => Some(self.filter_q),
            "filter_env_amount" => Some(self.filter_env_amount),
            "amp_a" => Some(self.amp_a),
            "amp_d" => Some(self.amp_d),
            "amp_s" => Some(self.amp_s),
            "amp_r" => Some(self.amp_r),
            "filt_a" => Some(self.filt_a),
            "filt_d" => Some(self.filt_d),
            "filt_s" => Some(self.filt_s),
            "filt_r" => Some(self.filt_r),
            "lfo_rate" => Some(self.lfo_rate),
            "lfo_depth" => Some(self.lfo_depth),
            "lfo_target" => Some(self.lfo_target as u8 as f32),
            "chorus_mix" => Some(self.chorus_mix),
            "delay_time" => Some(self.delay_time),
            "delay_feedback" => Some(self.delay_feedback),
            "delay_mix" => Some(self.delay_mix),
            "reverb_decay" => Some(self.reverb_decay),
            "reverb_mix" => Some(self.reverb_mix),
            _ => None,
        }
    }
}
