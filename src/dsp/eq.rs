use crate::dsp::filter::BiquadFilter;

/// Number of bands in the graphic EQ.
pub const NUM_BANDS: usize = 10;

/// ISO standard center frequencies for a 10-band graphic EQ.
pub const BAND_FREQUENCIES: [f32; NUM_BANDS] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Human-readable band labels.
pub const BAND_LABELS: [&str; NUM_BANDS] = [
    "31", "62", "125", "250", "500", "1K", "2K", "4K", "8K", "16K",
];

/// Q factor for 1-octave bandwidth (adjacent bands are ~1 octave apart).
const EQ_Q: f32 = 1.414;

/// 10-band Graphic Equalizer with stereo support.
///
/// Each band is a peaking/bell biquad filter at an ISO standard frequency.
/// Gains range from -12dB to +12dB. At 0dB, the filter is transparent.
///
/// L/R channels use independent filter state but shared gain settings,
/// so each channel's history doesn't bleed into the other.
pub struct GraphicEq {
    bands_l: [BiquadFilter; NUM_BANDS],
    bands_r: [BiquadFilter; NUM_BANDS],
    gains_db: [f32; NUM_BANDS],
    sample_rate: f32,
    enabled: bool,
}

impl GraphicEq {
    pub fn new(sample_rate: f32) -> Self {
        let bands_l = std::array::from_fn(|i| {
            BiquadFilter::new_peaking(BAND_FREQUENCIES[i], EQ_Q, 0.0, sample_rate)
        });
        let bands_r = std::array::from_fn(|i| {
            BiquadFilter::new_peaking(BAND_FREQUENCIES[i], EQ_Q, 0.0, sample_rate)
        });

        Self {
            bands_l,
            bands_r,
            gains_db: [0.0; NUM_BANDS],
            sample_rate,
            enabled: true,
        }
    }

    /// Set the gain for a specific band (0-9) in dB (-12 to +12).
    pub fn set_band(&mut self, band: usize, gain_db: f32) {
        if band >= NUM_BANDS {
            return;
        }
        let gain_db = gain_db.clamp(-12.0, 12.0);
        self.gains_db[band] = gain_db;
        self.bands_l[band].set_gain_db(
            gain_db,
            BAND_FREQUENCIES[band],
            EQ_Q,
            self.sample_rate,
        );
        self.bands_r[band].set_gain_db(
            gain_db,
            BAND_FREQUENCIES[band],
            EQ_Q,
            self.sample_rate,
        );
    }

    /// Get the current gain for a band in dB.
    pub fn get_band(&self, band: usize) -> f32 {
        if band >= NUM_BANDS {
            return 0.0;
        }
        self.gains_db[band]
    }

    /// Get all band gains.
    pub fn gains(&self) -> &[f32; NUM_BANDS] {
        &self.gains_db
    }

    /// Enable or disable the EQ (bypass).
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Reset all bands to 0dB (flat).
    pub fn reset(&mut self) {
        for i in 0..NUM_BANDS {
            self.set_band(i, 0.0);
        }
    }

    pub fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        for i in 0..NUM_BANDS {
            self.bands_l[i].set_gain_db(
                self.gains_db[i],
                BAND_FREQUENCIES[i],
                EQ_Q,
                rate,
            );
            self.bands_r[i].set_gain_db(
                self.gains_db[i],
                BAND_FREQUENCIES[i],
                EQ_Q,
                rate,
            );
        }
    }

    /// Process one mono sample through all 10 bands (left channel state).
    pub fn process(&mut self, input: f32) -> f32 {
        if !self.enabled {
            return input;
        }

        let mut sample = input;
        for band in &mut self.bands_l {
            sample = band.process(sample);
        }
        sample
    }

    /// Process one stereo frame [L, R] through independent L/R filter chains.
    #[inline]
    pub fn process_stereo(&mut self, input: [f32; 2]) -> [f32; 2] {
        if !self.enabled {
            return input;
        }

        let mut l = input[0];
        let mut r = input[1];
        for i in 0..NUM_BANDS {
            l = self.bands_l[i].process(l);
            r = self.bands_r[i].process(r);
        }
        [l, r]
    }
}
