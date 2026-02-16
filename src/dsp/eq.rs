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

/// 10-band Graphic Equalizer.
///
/// Each band is a peaking/bell biquad filter at an ISO standard frequency.
/// Gains range from -12dB to +12dB. At 0dB, the filter is transparent.
///
/// The Q value is set so adjacent bands overlap at their -3dB points,
/// giving smooth frequency response when multiple bands are adjusted.
pub struct GraphicEq {
    bands: [BiquadFilter; NUM_BANDS],
    gains_db: [f32; NUM_BANDS],
    sample_rate: f32,
    enabled: bool,
}

impl GraphicEq {
    pub fn new(sample_rate: f32) -> Self {
        // Q for 1-octave bandwidth (adjacent bands are ~1 octave apart)
        let q = 1.414;
        let bands = std::array::from_fn(|i| {
            BiquadFilter::new_peaking(BAND_FREQUENCIES[i], q, 0.0, sample_rate)
        });

        Self {
            bands,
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
        let q = 1.414;
        self.bands[band].set_gain_db(
            gain_db,
            BAND_FREQUENCIES[band],
            q,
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
        let q = 1.414;
        for i in 0..NUM_BANDS {
            self.bands[i].set_gain_db(
                self.gains_db[i],
                BAND_FREQUENCIES[i],
                q,
                rate,
            );
        }
    }

    /// Process one sample through all 10 bands in series.
    pub fn process(&mut self, input: f32) -> f32 {
        if !self.enabled {
            return input;
        }

        let mut sample = input;
        for band in &mut self.bands {
            sample = band.process(sample);
        }
        sample
    }
}
