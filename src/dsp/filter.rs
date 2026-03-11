use std::f32::consts::PI;

/// Biquad filter type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FilterType {
    LowPass,
    HighPass,
    BandPass,
    /// Peaking/Bell EQ filter. Used in graphic and parametric EQs.
    /// The `q` parameter controls bandwidth; gain is set separately.
    Peaking,
    /// High-shelf filter. Boosts/cuts all frequencies above the shelf
    /// frequency. `gain_db` sets the shelf gain; `q` = 1/sqrt(2) gives a
    /// maximally-flat (Butterworth) shelf transition.
    HighShelf,
}

/// Second-order biquad filter (Direct Form I).
///
/// Implements low-pass, high-pass, band-pass, and peaking EQ filters
/// using the Audio EQ Cookbook formulas.
#[derive(Debug, Clone)]
pub struct BiquadFilter {
    filter_type: FilterType,
    /// Gain in dB for Peaking filter type (ignored for others)
    gain_db: f32,
    // Coefficients
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    // State
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl BiquadFilter {
    /// Create a new biquad filter.
    ///
    /// - `filter_type`: LowPass, HighPass, BandPass, or Peaking
    /// - `cutoff`: cutoff/center frequency in Hz
    /// - `q`: quality factor (resonance). Typical: 0.707 for Butterworth
    /// - `sample_rate`: in Hz
    pub fn new(filter_type: FilterType, cutoff: f32, q: f32, sample_rate: f32) -> Self {
        let mut f = Self {
            filter_type,
            gain_db: 0.0,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        };
        f.set_params(cutoff, q, sample_rate);
        f
    }

    /// Create a high-shelf filter.
    ///
    /// - `shelf_freq`: shelf midpoint frequency in Hz
    /// - `gain_db`: shelf gain in dB (positive = boost, negative = cut)
    /// - `sample_rate`: in Hz
    pub fn new_highshelf(shelf_freq: f32, gain_db: f32, sample_rate: f32) -> Self {
        let mut f = Self {
            filter_type: FilterType::HighShelf,
            gain_db,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        };
        // Q = 1/sqrt(2) gives maximally flat (Butterworth) shelf
        f.set_params(shelf_freq, 1.0 / 2.0f32.sqrt(), sample_rate);
        f
    }

    /// Create a peaking EQ filter with a specific gain.
    ///
    /// - `center_freq`: center frequency in Hz
    /// - `q`: bandwidth (higher = narrower)
    /// - `gain_db`: boost/cut in dB (positive = boost, negative = cut)
    /// - `sample_rate`: in Hz
    pub fn new_peaking(center_freq: f32, q: f32, gain_db: f32, sample_rate: f32) -> Self {
        let mut f = Self {
            filter_type: FilterType::Peaking,
            gain_db,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        };
        f.set_params(center_freq, q, sample_rate);
        f
    }

    /// Set the gain for Peaking filter type and recalculate coefficients.
    pub fn set_gain_db(&mut self, gain_db: f32, cutoff: f32, q: f32, sample_rate: f32) {
        self.gain_db = gain_db;
        self.set_params(cutoff, q, sample_rate);
    }

    /// Recalculate coefficients for new parameters.
    pub fn set_params(&mut self, cutoff: f32, q: f32, sample_rate: f32) {
        let w0 = 2.0 * PI * cutoff / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);

        let (b0, b1, b2, a0, a1, a2) = match self.filter_type {
            FilterType::LowPass => {
                let b1 = 1.0 - cos_w0;
                let b0 = b1 / 2.0;
                let b2 = b0;
                let a0 = 1.0 + alpha;
                let a1 = -2.0 * cos_w0;
                let a2 = 1.0 - alpha;
                (b0, b1, b2, a0, a1, a2)
            }
            FilterType::HighPass => {
                let b1c = 1.0 + cos_w0;
                let b0 = b1c / 2.0;
                let b1 = -(1.0 + cos_w0);
                let b2 = b0;
                let a0 = 1.0 + alpha;
                let a1 = -2.0 * cos_w0;
                let a2 = 1.0 - alpha;
                (b0, b1, b2, a0, a1, a2)
            }
            FilterType::BandPass => {
                let b0 = alpha;
                let b1 = 0.0;
                let b2 = -alpha;
                let a0 = 1.0 + alpha;
                let a1 = -2.0 * cos_w0;
                let a2 = 1.0 - alpha;
                (b0, b1, b2, a0, a1, a2)
            }
            FilterType::Peaking => {
                // Audio EQ Cookbook peaking EQ formula
                let a = 10.0f32.powf(self.gain_db / 40.0); // sqrt of linear gain
                let b0 = 1.0 + alpha * a;
                let b1 = -2.0 * cos_w0;
                let b2 = 1.0 - alpha * a;
                let a0 = 1.0 + alpha / a;
                let a1 = -2.0 * cos_w0;
                let a2 = 1.0 - alpha / a;
                (b0, b1, b2, a0, a1, a2)
            }
            FilterType::HighShelf => {
                // Audio EQ Cookbook high-shelf formula (Robert Bristow-Johnson)
                // S = shelf slope = 1 (maximally flat transition)
                let a = 10.0f32.powf(self.gain_db / 40.0); // sqrt of linear gain
                let a_sqrt = a.sqrt();
                // alpha for shelf: sin(w0)/2 * sqrt((A+1/A)*(1/S-1)+2) with S=1 → sqrt(2)
                let alpha_s = sin_w0 / 2.0 * 2.0f32.sqrt();
                let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + 2.0 * a_sqrt * alpha_s);
                let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
                let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - 2.0 * a_sqrt * alpha_s);
                let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + 2.0 * a_sqrt * alpha_s;
                let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
                let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - 2.0 * a_sqrt * alpha_s;
                (b0, b1, b2, a0, a1, a2)
            }
        };

        // Normalize by a0
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    /// Process one sample through the filter.
    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let output =
            self.b0 * input + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1 - self.a2 * self.y2;

        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = output;

        output
    }
}

/// First-order allpass filter for piano string dispersion (inharmonicity).
///
/// Transfer function: H(z) = (a + z⁻¹) / (1 + a·z⁻¹)
///
/// Does not change amplitude — only shifts phase, causing higher partials
/// to be delayed differently. This produces the inharmonic "metallic" quality
/// characteristic of piano strings with finite stiffness.
#[derive(Debug, Clone)]
pub struct AllpassFilter {
    coeff: f32,
    x1: f32,
    y1: f32,
}

impl AllpassFilter {
    /// `coeff` controls the amount of dispersion.
    /// Negative values (e.g. -0.5) produce typical piano-like inharmonicity.
    /// Magnitude closer to 1.0 = more dispersion.
    pub fn new(coeff: f32) -> Self {
        Self {
            coeff,
            x1: 0.0,
            y1: 0.0,
        }
    }

    pub fn set_coeff(&mut self, coeff: f32) {
        self.coeff = coeff;
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        // y[n] = a * x[n] + x[n-1] - a * y[n-1]
        let output = self.coeff * input + self.x1 - self.coeff * self.y1;
        self.x1 = input;
        self.y1 = output;
        output
    }
}

/// Simple one-pole low-pass filter for smoothing.
/// Good for Karplus-Strong string damping.
#[derive(Debug, Clone)]
pub struct OnePole {
    prev: f32,
    coeff: f32,
}

impl OnePole {
    /// `coeff` in 0.0..1.0 — higher = more smoothing (lower cutoff).
    pub fn new(coeff: f32) -> Self {
        Self {
            prev: 0.0,
            coeff: coeff.clamp(0.0, 1.0),
        }
    }

    pub fn set_coeff(&mut self, coeff: f32) {
        self.coeff = coeff.clamp(0.0, 1.0);
    }

    pub fn reset(&mut self) {
        self.prev = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let output = (1.0 - self.coeff) * input + self.coeff * self.prev;
        self.prev = output;
        output
    }
}
