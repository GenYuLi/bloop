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

/// Stereo chorus effect with L/R phase-offset LFOs.
///
/// Each channel has its own modulated delay line with a 90° LFO phase
/// offset, creating natural stereo width.
#[derive(Debug, Clone)]
pub struct Chorus {
    pub rate: f32,
    pub depth: f32,
    pub mix: f32,
    delay_line_l: DelayLine,
    delay_line_r: DelayLine,
    lfo_phase: f32,
    sample_rate: f32,
}

/// LFO phase offset between L/R channels (90° = π/2).
const CHORUS_STEREO_PHASE_OFFSET: f32 = 0.25;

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
            delay_line_l: DelayLine::new(max_delay_samples.max(64)),
            delay_line_r: DelayLine::new(max_delay_samples.max(64)),
            lfo_phase: 0.0,
            sample_rate,
        }
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let [l, _] = self.process_stereo([input, input]);
        l
    }

    /// Process stereo: L/R have independent LFO-modulated delay lines
    /// with 90° phase offset for natural stereo width.
    #[inline]
    pub fn process_stereo(&mut self, input: [f32; 2]) -> [f32; 2] {
        self.delay_line_l.write(input[0]);
        self.delay_line_r.write(input[1]);

        let base_delay_samples = 7.0 * self.sample_rate / 1000.0;
        let mod_samples = self.depth * self.sample_rate / 1000.0;

        let lfo_l = (2.0 * PI * self.lfo_phase).sin();
        let lfo_r = (2.0 * PI * (self.lfo_phase + CHORUS_STEREO_PHASE_OFFSET)).sin();

        let offset_l = base_delay_samples + lfo_l * mod_samples;
        let offset_r = base_delay_samples + lfo_r * mod_samples;

        let wet_l = self.delay_line_l.read_at_fractional(offset_l.max(0.0));
        let wet_r = self.delay_line_r.read_at_fractional(offset_r.max(0.0));

        self.lfo_phase += self.rate / self.sample_rate;
        if self.lfo_phase >= 1.0 {
            self.lfo_phase -= 1.0;
        }

        let dry = 1.0 - self.mix;
        [
            input[0] * dry + wet_l * self.mix,
            input[1] * dry + wet_r * self.mix,
        ]
    }
}

/// Stereo ping-pong delay effect.
///
/// L and R echoes alternate: first echo on opposite channel, second on same, etc.
#[derive(Debug, Clone)]
pub struct Delay {
    pub time: f32,
    pub feedback: f32,
    pub mix: f32,
    delay_line_l: DelayLine,
    delay_line_r: DelayLine,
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
            delay_line_l: DelayLine::new(delay_samples.max(1)),
            delay_line_r: DelayLine::new(delay_samples.max(1)),
        }
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let [l, _] = self.process_stereo([input, input]);
        l
    }

    /// Ping-pong delay: L reads from R's feedback and vice versa.
    #[inline]
    pub fn process_stereo(&mut self, input: [f32; 2]) -> [f32; 2] {
        let delayed_l = self.delay_line_l.read();
        let delayed_r = self.delay_line_r.read();
        // Cross-feed: L delay gets R feedback, R delay gets L feedback
        self.delay_line_l.write(input[0] + self.feedback * delayed_r);
        self.delay_line_r.write(input[1] + self.feedback * delayed_l);
        let dry = 1.0 - self.mix;
        [
            input[0] * dry + delayed_l * self.mix,
            input[1] * dry + delayed_r * self.mix,
        ]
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

/// Stereo Schroeder reverb.
///
/// L/R use different comb filter subsets for decorrelation:
/// combs 0,2 → left, combs 1,3 → right. Allpass diffusion is shared.
#[derive(Debug, Clone)]
pub struct Reverb {
    pub decay: f32,
    pub mix: f32,
    combs_l: [CombFilter; 4],
    combs_r: [CombFilter; 4],
    allpasses_l: [AllpassDelay; 2],
    allpasses_r: [AllpassDelay; 2],
}

/// Slightly different delay lengths for R channel to decorrelate L/R.
const REVERB_COMB_LENGTHS_L: [usize; 4] = [1116, 1188, 1277, 1356];
const REVERB_COMB_LENGTHS_R: [usize; 4] = [1139, 1211, 1300, 1379];
const REVERB_AP_LENGTHS_L: [usize; 2] = [225, 556];
const REVERB_AP_LENGTHS_R: [usize; 2] = [241, 572];

impl Reverb {
    /// - `decay`: reverb tail length in seconds (0.5-5.0 typical)
    /// - `mix`: dry/wet ratio
    /// - `sample_rate`: in Hz
    pub fn new(decay: f32, mix: f32, sample_rate: f32) -> Self {
        let scale = sample_rate / 44100.0;

        let make_combs = |lengths: &[usize; 4]| -> [CombFilter; 4] {
            std::array::from_fn(|i| {
                let len = (lengths[i] as f32 * scale) as usize;
                let delay_time = len as f32 / sample_rate;
                let fb = (-3.0 * delay_time / decay.max(0.1)).exp().min(0.98);
                CombFilter::new(len, fb, 0.2)
            })
        };

        let make_allpasses = |lengths: &[usize; 2]| -> [AllpassDelay; 2] {
            std::array::from_fn(|i| {
                let len = (lengths[i] as f32 * scale) as usize;
                AllpassDelay::new(len, 0.5)
            })
        };

        Self {
            decay,
            mix,
            combs_l: make_combs(&REVERB_COMB_LENGTHS_L),
            combs_r: make_combs(&REVERB_COMB_LENGTHS_R),
            allpasses_l: make_allpasses(&REVERB_AP_LENGTHS_L),
            allpasses_r: make_allpasses(&REVERB_AP_LENGTHS_R),
        }
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        self.process_stereo([input, input])[0]
    }

    /// Process stereo reverb with decorrelated L/R comb filter banks.
    #[inline]
    pub fn process_stereo(&mut self, input: [f32; 2]) -> [f32; 2] {
        // L channel
        let mut comb_sum_l = 0.0;
        for comb in &mut self.combs_l {
            comb_sum_l += comb.process(input[0]);
        }
        comb_sum_l *= 0.25;
        let mut out_l = comb_sum_l;
        for ap in &mut self.allpasses_l {
            out_l = ap.process(out_l);
        }

        // R channel
        let mut comb_sum_r = 0.0;
        for comb in &mut self.combs_r {
            comb_sum_r += comb.process(input[1]);
        }
        comb_sum_r *= 0.25;
        let mut out_r = comb_sum_r;
        for ap in &mut self.allpasses_r {
            out_r = ap.process(out_r);
        }

        let dry = 1.0 - self.mix;
        [
            input[0] * dry + out_l * self.mix,
            input[1] * dry + out_r * self.mix,
        ]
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

// ---------------------------------------------------------------------------
// CabinetModel — parametric guitar speaker cabinet simulation
// ---------------------------------------------------------------------------

/// Parametric guitar cabinet model using cascaded biquad filters.
///
/// Real speaker cabinets have a complex frequency response:
/// - HP roll-off below ~80Hz (sealed enclosure)
/// - Resonance peak at 100-150Hz (enclosure + speaker)
/// - Presence peak at 2-4kHz (cone breakup)
/// - Sharp LP above 5-6kHz (speaker mass + cone modes)
///
/// Four biquad filters approximate this response far more accurately than
/// a single LP, while remaining ~25x cheaper than 512-sample convolution.
///
/// Ref: Jensen, Hélie 2011 "Improved virtual analog models of guitar amplifiers"
#[derive(Debug, Clone)]
pub struct CabinetModel {
    /// HP baffle roll-off (enclosure size → low-frequency cutoff)
    baffle_hp: super::filter::BiquadFilter,
    /// Low resonance peak (enclosure + speaker cone fundamental)
    resonance: super::filter::BiquadFilter,
    /// Presence peak (cone breakup / horn effect)
    presence: super::filter::BiquadFilter,
    /// Speaker LP roll-off (speaker mass limits HF extension)
    speaker_lp: super::filter::BiquadFilter,
}

/// Cabinet type presets with physically-motivated parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CabinetType {
    /// Marshall 4x12 closed-back: tight low end, scooped mids, present highs
    Marshall4x12,
    /// Fender 1x12 open-back: warm, round, less low-end tightness
    Fender1x12,
    /// Vox 2x12 open-back: chimey, mid-forward
    Vox2x12,
    /// Direct / bypass (flat response)
    Direct,
}

impl CabinetModel {
    pub fn new(cab_type: CabinetType, sample_rate: f32) -> Self {
        use super::filter::BiquadFilter;
        use super::filter::FilterType;

        let (hp_freq, res_freq, res_q, res_db, pres_freq, pres_q, pres_db, lp_freq) =
            match cab_type {
                CabinetType::Marshall4x12 => (
                    75.0, 120.0, 1.2, 3.0, // tight HP, subtle low resonance
                    2800.0, 2.5, 4.0,       // cone breakup presence peak
                    5200.0,                  // G12T-75 style roll-off
                ),
                CabinetType::Fender1x12 => (
                    65.0, 100.0, 0.9, 5.0,  // lower HP, more resonance (open back)
                    3200.0, 1.8, 2.5,       // smoother presence
                    4800.0,                  // Jensen C12N style, darker
                ),
                CabinetType::Vox2x12 => (
                    70.0, 110.0, 1.0, 4.0,  // mid-ground
                    3500.0, 2.2, 5.0,       // chimey presence (Celestion Blue)
                    5500.0,                  // brighter top end
                ),
                CabinetType::Direct => (
                    20.0, 80.0, 0.5, 0.0,   // minimal filtering
                    4000.0, 0.5, 0.0,       // flat
                    18000.0,                 // wide open
                ),
            };

        Self {
            baffle_hp: BiquadFilter::new(FilterType::HighPass, hp_freq, 0.707, sample_rate),
            resonance: BiquadFilter::new_peaking(res_freq, res_q, res_db, sample_rate),
            presence: BiquadFilter::new_peaking(pres_freq, pres_q, pres_db, sample_rate),
            speaker_lp: BiquadFilter::new(FilterType::LowPass, lp_freq, 0.707, sample_rate),
        }
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let x = self.baffle_hp.process(input);
        let x = self.resonance.process(x);
        let x = self.presence.process(x);
        self.speaker_lp.process(x)
    }
}

// ---------------------------------------------------------------------------
// MultiStageDistortion — cascaded tube preamp stages
// ---------------------------------------------------------------------------

/// Multi-stage tube preamp distortion.
///
/// Real guitar amps cascade 1-3 preamp stages, each with:
/// - Tube waveshaping (asymmetric clipping)
/// - Interstage coupling capacitor (highpass, removes DC offset buildup)
/// - Stage-specific gain
///
/// More stages = more harmonic content + compression.
/// Clean amps use 1 stage at low gain; high-gain uses 3 stages.
#[derive(Debug, Clone)]
pub struct MultiStageDistortion {
    pub num_stages: usize,
    pub stage_gains: [f32; 3],
    pub asymmetry: f32,
    /// Interstage coupling HP filters (remove DC offset between stages)
    coupling_filters: [super::filter::BiquadFilter; 2],
    /// Post-distortion tone filter
    tone_filter: OnePole,
    pub tone: f32,
}

/// Maximum number of cascaded preamp stages
const MAX_PREAMP_STAGES: usize = 3;

/// Interstage coupling capacitor cutoff frequency.
/// Typically 10-30Hz — removes DC buildup between stages.
const COUPLING_CUTOFF_HZ: f32 = 20.0;

impl MultiStageDistortion {
    pub fn new(num_stages: usize, drive: f32, tone: f32, sample_rate: f32) -> Self {
        use super::filter::BiquadFilter;
        use super::filter::FilterType;

        let stages = num_stages.clamp(1, MAX_PREAMP_STAGES);

        // Distribute gain across stages. Each stage gets progressively less
        // gain to prevent excessive signal levels.
        let stage_gains = match stages {
            1 => [drive, 0.0, 0.0],
            2 => [drive * 0.6, drive * 0.5, 0.0],
            _ => [drive * 0.5, drive * 0.4, drive * 0.35],
        };

        let coupling_filters = std::array::from_fn(|_| {
            BiquadFilter::new(FilterType::HighPass, COUPLING_CUTOFF_HZ, 0.707, sample_rate)
        });

        let coeff = 1.0 - tone.clamp(0.0, 1.0);

        Self {
            num_stages: stages,
            stage_gains,
            asymmetry: 0.6,
            coupling_filters,
            tone_filter: OnePole::new(coeff * 0.8),
            tone,
        }
    }

    /// Asymmetric tube waveshaper (same model as Distortion).
    #[inline]
    fn tube_waveshape(&self, x: f32) -> f32 {
        if x >= 0.0 {
            x.tanh()
        } else {
            let hardness = 1.0 + self.asymmetry * 2.0;
            -(-x * hardness).tanh() / hardness
        }
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let mut x = input;

        for stage in 0..self.num_stages {
            x *= self.stage_gains[stage];
            x = self.tube_waveshape(x);
            // Interstage coupling (HP) between stages — not after the last one
            if stage < self.num_stages - 1 {
                x = self.coupling_filters[stage].process(x);
            }
        }

        self.tone_filter.process(x)
    }
}

// ---------------------------------------------------------------------------
// AmpPreset — complete amplifier signal chain configurations
// ---------------------------------------------------------------------------

/// Complete amp signal chain preset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AmpPreset {
    /// Clean: 1 stage low gain, Fender cab, bright tone stack
    Clean,
    /// Crunch: 2 stages moderate gain, Marshall cab, mid-forward
    Crunch,
    /// Overdrive: 2 stages higher gain, Marshall cab, scooped mids
    Overdrive,
    /// High Gain: 3 stages max gain, Marshall cab, tight and aggressive
    HighGain,
}

impl AmpPreset {
    /// Build a complete amp configuration: (distortion, tone_stack, cabinet).
    pub fn build(
        self,
        sample_rate: f32,
    ) -> (MultiStageDistortion, ToneStack, CabinetModel) {
        match self {
            AmpPreset::Clean => (
                MultiStageDistortion::new(1, 2.0, 0.6, sample_rate),
                ToneStack::fender(sample_rate),
                CabinetModel::new(CabinetType::Fender1x12, sample_rate),
            ),
            AmpPreset::Crunch => (
                MultiStageDistortion::new(2, 5.0, 0.5, sample_rate),
                ToneStack::marshall(sample_rate),
                CabinetModel::new(CabinetType::Marshall4x12, sample_rate),
            ),
            AmpPreset::Overdrive => (
                MultiStageDistortion::new(2, 8.0, 0.55, sample_rate),
                ToneStack::new(0.5, 0.3, 0.6, sample_rate),
                CabinetModel::new(CabinetType::Marshall4x12, sample_rate),
            ),
            AmpPreset::HighGain => (
                MultiStageDistortion::new(3, 12.0, 0.5, sample_rate),
                ToneStack::new(0.6, 0.4, 0.55, sample_rate),
                CabinetModel::new(CabinetType::Marshall4x12, sample_rate),
            ),
        }
    }
}

/// A chain of effects applied in series: Distortion → ToneStack → Chorus → Delay → Reverb.
///
/// Each effect is optional; `None` means bypassed.
/// Distortion and ToneStack are mono (applied identically to L/R).
/// Chorus, Delay, and Reverb have native stereo processing.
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

    /// Process a stereo frame through the effect chain.
    /// Distortion/ToneStack are applied per-channel (mono).
    /// Chorus/Delay/Reverb use native stereo processing.
    #[inline]
    pub fn process_stereo(&mut self, mut frame: [f32; 2]) -> [f32; 2] {
        // Distortion: mono per-channel
        if let Some(ref mut dist) = self.distortion {
            frame[0] = dist.process(frame[0]);
            // Distortion uses stateful filter — for stereo we'd need two instances.
            // Since distortion is typically pre-stereo, process mid signal:
            frame[1] = dist.process(frame[1]);
        }
        if let Some(ref mut ts) = self.tone_stack {
            frame[0] = ts.process(frame[0]);
            frame[1] = ts.process(frame[1]);
        }
        // Stereo effects
        if let Some(ref mut chorus) = self.chorus {
            frame = chorus.process_stereo(frame);
        }
        if let Some(ref mut delay) = self.delay {
            frame = delay.process_stereo(frame);
        }
        if let Some(ref mut reverb) = self.reverb {
            frame = reverb.process_stereo(frame);
        }
        frame
    }
}
