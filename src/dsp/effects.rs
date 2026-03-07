use std::f32::consts::PI;

use super::delay_line::DelayLine;
use super::filter::OnePole;

/// Asymmetric tube distortion modeling a 12AX7 triode preamp stage.
///
/// Unlike symmetric `tanh()` which only produces odd harmonics,
/// real vacuum tubes clip asymmetrically (soft on positive half,
/// harder on negative). This generates both even and odd harmonics —
/// even harmonics give the characteristic "warm" tube sound.
///
/// Transfer function: positive half uses soft `tanh`, negative half
/// uses harder clipping with adjustable asymmetry.
/// Ref: Yeh, Abel & Smith 2008, "Simplified models of distortion in
/// vacuum-tube amplifiers".
#[derive(Debug, Clone)]
pub struct Distortion {
    pub drive: f32,
    pub tone: f32,
    pub mix: f32,
    /// Asymmetry: 0.0 = symmetric (tanh), 1.0 = maximum asymmetry.
    pub asymmetry: f32,
    tone_filter: OnePole,
}

impl Distortion {
    pub fn new(drive: f32, tone: f32, mix: f32) -> Self {
        // tone: 0.0 = dark (heavy smoothing), 1.0 = bright (no smoothing)
        let coeff = 1.0 - tone.clamp(0.0, 1.0);
        Self {
            drive,
            tone,
            mix,
            asymmetry: 0.6,
            tone_filter: OnePole::new(coeff * 0.8),
        }
    }

    /// Asymmetric tube waveshaper.
    /// Positive half: soft tanh clipping.
    /// Negative half: harder clipping scaled by asymmetry factor.
    #[inline]
    fn tube_waveshape(&self, x: f32) -> f32 {
        if x >= 0.0 {
            // Positive: soft clipping (plate saturation)
            x.tanh()
        } else {
            // Negative: harder clipping (grid cutoff)
            // As asymmetry increases, negative half clips harder
            let hardness = 1.0 + self.asymmetry * 2.0;
            -(-x * hardness).tanh() / hardness
        }
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let driven = input * self.drive;
        let distorted = self.tube_waveshape(driven);
        let shaped = self.tone_filter.process(distorted);
        input * (1.0 - self.mix) + shaped * self.mix
    }
}

/// Chorus effect based on a modulated delay line.
///
/// A slow LFO modulates the read position of a short delay line,
/// creating a detuned copy that thickens the sound.
#[derive(Debug, Clone)]
pub struct Chorus {
    pub rate: f32,
    pub depth: f32,
    pub mix: f32,
    delay_line: DelayLine,
    lfo_phase: f32,
    sample_rate: f32,
}

impl Chorus {
    /// - `rate`: LFO frequency in Hz (0.5-3.0 typical)
    /// - `depth`: modulation depth in ms (1.0-5.0 typical)
    /// - `mix`: dry/wet ratio (0.0-1.0)
    pub fn new(rate: f32, depth: f32, mix: f32, sample_rate: f32) -> Self {
        // Buffer needs to hold base_delay + max_depth
        let max_delay_samples = ((7.0 + depth + 5.0) * sample_rate / 1000.0) as usize;
        Self {
            rate,
            depth,
            mix,
            delay_line: DelayLine::new(max_delay_samples.max(64)),
            lfo_phase: 0.0,
            sample_rate,
        }
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        self.delay_line.write(input);

        let base_delay_samples = 7.0 * self.sample_rate / 1000.0;
        let mod_samples = self.depth * self.sample_rate / 1000.0;
        let lfo = (2.0 * PI * self.lfo_phase).sin();
        let read_offset = base_delay_samples + lfo * mod_samples;

        let wet = self.delay_line.read_at_fractional(read_offset.max(0.0));

        self.lfo_phase += self.rate / self.sample_rate;
        if self.lfo_phase >= 1.0 {
            self.lfo_phase -= 1.0;
        }

        input * (1.0 - self.mix) + wet * self.mix
    }
}

/// Feedback delay (echo) effect.
#[derive(Debug, Clone)]
pub struct Delay {
    pub time: f32,
    pub feedback: f32,
    pub mix: f32,
    delay_line: DelayLine,
}

impl Delay {
    /// - `time`: delay time in seconds (0.1-1.0 typical)
    /// - `feedback`: feedback amount (0.0-0.9)
    /// - `mix`: dry/wet ratio
    pub fn new(time: f32, feedback: f32, mix: f32, sample_rate: f32) -> Self {
        let delay_samples = (time * sample_rate) as usize;
        Self {
            time,
            feedback: feedback.clamp(0.0, 0.95),
            mix,
            delay_line: DelayLine::new(delay_samples.max(1)),
        }
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let delayed = self.delay_line.read();
        self.delay_line.write(input + self.feedback * delayed);
        input * (1.0 - self.mix) + delayed * self.mix
    }
}

/// A single comb filter with damping for use in the Schroeder reverb.
#[derive(Debug, Clone)]
struct CombFilter {
    delay_line: DelayLine,
    feedback: f32,
    damp: OnePole,
}

impl CombFilter {
    fn new(delay_samples: usize, feedback: f32, damping: f32) -> Self {
        Self {
            delay_line: DelayLine::new(delay_samples),
            feedback,
            damp: OnePole::new(damping),
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let delayed = self.delay_line.read();
        let filtered = self.damp.process(delayed);
        self.delay_line.write(input + filtered * self.feedback);
        delayed
    }
}

/// A simple allpass delay for diffusion in the Schroeder reverb.
#[derive(Debug, Clone)]
struct AllpassDelay {
    delay_line: DelayLine,
    feedback: f32,
}

impl AllpassDelay {
    fn new(delay_samples: usize, feedback: f32) -> Self {
        Self {
            delay_line: DelayLine::new(delay_samples),
            feedback,
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let delayed = self.delay_line.read();
        let output = -input + delayed;
        self.delay_line.write(input + delayed * self.feedback);
        output
    }
}

/// Schroeder reverb: 4 parallel comb filters + 2 series allpass filters.
///
/// Classic algorithmic reverb. Prime-number delay lengths avoid metallic
/// resonance artifacts.
#[derive(Debug, Clone)]
pub struct Reverb {
    pub decay: f32,
    pub mix: f32,
    combs: [CombFilter; 4],
    allpasses: [AllpassDelay; 2],
}

impl Reverb {
    /// - `decay`: reverb tail length in seconds (0.5-5.0 typical)
    /// - `mix`: dry/wet ratio
    /// - `sample_rate`: in Hz
    pub fn new(decay: f32, mix: f32, sample_rate: f32) -> Self {
        // Scale delay lengths for non-44100 sample rates
        let scale = sample_rate / 44100.0;
        let comb_lengths = [1116, 1188, 1277, 1356];
        let allpass_lengths = [225, 556];

        // Feedback derived from decay time: fb = 10^(-3 * delay_time / decay)
        let combs = std::array::from_fn(|i| {
            let len = (comb_lengths[i] as f32 * scale) as usize;
            let delay_time = len as f32 / sample_rate;
            let fb = (-3.0 * delay_time / decay.max(0.1)).exp().min(0.98);
            CombFilter::new(len, fb, 0.2)
        });

        let allpasses = std::array::from_fn(|i| {
            let len = (allpass_lengths[i] as f32 * scale) as usize;
            AllpassDelay::new(len, 0.5)
        });

        Self {
            decay,
            mix,
            combs,
            allpasses,
        }
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        // Parallel comb filters
        let mut comb_sum = 0.0;
        for comb in &mut self.combs {
            comb_sum += comb.process(input);
        }
        comb_sum *= 0.25;

        // Series allpass filters for diffusion
        let mut out = comb_sum;
        for ap in &mut self.allpasses {
            out = ap.process(out);
        }

        input * (1.0 - self.mix) + out * self.mix
    }
}

/// Simplified guitar amp tone stack (Bass / Mid / Treble).
///
/// Models the passive RC tone stack found in Fender/Marshall amps.
/// Instead of solving the full transfer function, uses three biquad
/// shelving/peaking filters that approximate the characteristic
/// mid-scoop response.
///
/// Ref: Duncan Amps tone stack calculator; Yeh 2006 §4.3.
#[derive(Debug, Clone)]
pub struct ToneStack {
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    bass_filter: super::filter::BiquadFilter,
    mid_filter: super::filter::BiquadFilter,
    treble_filter: super::filter::BiquadFilter,
}

impl ToneStack {
    /// Create a tone stack with bass/mid/treble in 0.0–1.0 range.
    pub fn new(bass: f32, mid: f32, treble: f32, sample_rate: f32) -> Self {
        use super::filter::BiquadFilter;

        // Bass: low shelf at 200Hz, ±12dB range
        let bass_db = (bass - 0.5) * 24.0;
        let bass_filter = BiquadFilter::new_peaking(200.0, 0.7, bass_db, sample_rate);

        // Mid: peaking at 800Hz, ±12dB range (mid-scoop when low)
        let mid_db = (mid - 0.5) * 24.0;
        let mid_filter = BiquadFilter::new_peaking(800.0, 1.2, mid_db, sample_rate);

        // Treble: high shelf at 3kHz, ±12dB range
        let treble_db = (treble - 0.5) * 24.0;
        let treble_filter = BiquadFilter::new_peaking(3000.0, 0.7, treble_db, sample_rate);

        Self {
            bass, mid, treble,
            bass_filter, mid_filter, treble_filter,
        }
    }

    /// Fender-style preset: scooped mids.
    pub fn fender(sample_rate: f32) -> Self {
        Self::new(0.5, 0.3, 0.6, sample_rate)
    }

    /// Marshall-style preset: boosted mids.
    pub fn marshall(sample_rate: f32) -> Self {
        Self::new(0.5, 0.7, 0.5, sample_rate)
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let x = self.bass_filter.process(input);
        let x = self.mid_filter.process(x);
        self.treble_filter.process(x)
    }
}

/// A chain of effects applied in series: Distortion → ToneStack → Chorus → Delay → Reverb.
///
/// Each effect is optional; `None` means bypassed.
#[derive(Debug, Clone)]
pub struct EffectChain {
    pub distortion: Option<Distortion>,
    pub tone_stack: Option<ToneStack>,
    pub chorus: Option<Chorus>,
    pub delay: Option<Delay>,
    pub reverb: Option<Reverb>,
}

impl EffectChain {
    pub fn new() -> Self {
        Self {
            distortion: None,
            tone_stack: None,
            chorus: None,
            delay: None,
            reverb: None,
        }
    }

    #[inline]
    pub fn process(&mut self, mut sample: f32) -> f32 {
        if let Some(ref mut dist) = self.distortion {
            sample = dist.process(sample);
        }
        if let Some(ref mut ts) = self.tone_stack {
            sample = ts.process(sample);
        }
        if let Some(ref mut chorus) = self.chorus {
            sample = chorus.process(sample);
        }
        if let Some(ref mut delay) = self.delay {
            sample = delay.process(sample);
        }
        if let Some(ref mut reverb) = self.reverb {
            sample = reverb.process(sample);
        }
        sample
    }
}
