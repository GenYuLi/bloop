//! Ring-buffer delay line with allpass fractional delay interpolation.
//!
//! Core building block for digital waveguide string models.
//! Uses Thiran first-order allpass for sub-sample accuracy,
//! which is critical for pitch precision at high frequencies.
//!
//! Reference: Smith 1992, "Physical modeling using digital waveguides"

/// Maximum supported delay line length in samples.
const MAX_DELAY_SAMPLES: usize = 8192;

/// Minimum total delay (integer + fractional) to avoid instability.
const MIN_DELAY_SAMPLES: f64 = 1.0;

/// Ring-buffer delay line with allpass fractional delay.
///
/// Unlike simple linear interpolation, allpass interpolation preserves
/// the magnitude spectrum while achieving sub-sample delay, making it
/// ideal for waveguide string models where spectral accuracy matters.
#[derive(Debug, Clone)]
pub struct DelayLine {
    buffer: Vec<f64>,
    write_pos: usize,
    length: usize,
    /// Allpass coefficient for fractional delay interpolation.
    /// Computed from the fractional part of the desired delay.
    frac_coeff: f64,
    /// Allpass interpolator state.
    frac_state: f64,
}

impl DelayLine {
    /// Create a delay line with the given integer length in samples.
    pub fn new(length: usize) -> Self {
        let len = length.clamp(1, MAX_DELAY_SAMPLES);
        Self {
            buffer: vec![0.0; len],
            write_pos: 0,
            length: len,
            frac_coeff: 0.0,
            frac_state: 0.0,
        }
    }

    /// Create a delay line with an exact total delay in samples (integer + fractional).
    ///
    /// The fractional part is handled by a Thiran first-order allpass filter,
    /// giving sub-sample pitch precision without magnitude distortion.
    ///
    /// This is the recommended constructor when the target delay is already
    /// known in samples (e.g. from a computed net delay with filter compensation).
    ///
    /// Thiran allpass coefficient for fractional delay `d`:
    ///   a = (1 - d) / (1 + d)
    /// Valid for d ∈ [0.5, 1.5]; for d < 0.5 we extend the integer length by 1
    /// and shift the fractional part into the stable range.
    pub fn with_total_delay(total_samples: f64) -> Self {
        let exact_len = total_samples.max(MIN_DELAY_SAMPLES);
        let int_len = exact_len.floor() as usize;
        let frac = exact_len - int_len as f64;
        let len = int_len.clamp(1, MAX_DELAY_SAMPLES);

        let (adj_len, adj_frac) = if frac < 0.5 && len > 1 {
            (len - 1, frac + 1.0)
        } else {
            (len, frac)
        };
        let coeff = if adj_frac.abs() < 1e-10 {
            0.0
        } else {
            (1.0 - adj_frac) / (1.0 + adj_frac)
        };

        let final_len = adj_len.clamp(1, MAX_DELAY_SAMPLES);
        Self {
            buffer: vec![0.0; final_len],
            write_pos: 0,
            length: final_len,
            frac_coeff: coeff,
            frac_state: 0.0,
        }
    }

    /// Create a delay line sized for a given frequency at the sample rate.
    ///
    /// Equivalent to `with_total_delay(sample_rate / frequency)`.
    /// The integer part sets the buffer length; the fractional part is
    /// handled by a Thiran allpass for sub-sample pitch accuracy.
    pub fn for_frequency(frequency: f64, sample_rate: f64) -> Self {
        Self::with_total_delay(sample_rate / frequency)
    }

    /// Read the oldest sample (full delay output) with allpass interpolation.
    #[inline]
    pub fn read(&mut self) -> f64 {
        let raw = self.buffer[self.write_pos];
        if self.frac_coeff.abs() < 1e-10 {
            return raw;
        }
        // Allpass: y[n] = a * x[n] + x[n-1] - a * y[n-1]
        // Here simplified for one-sample memory:
        //   y = coeff * (raw - state) + state_prev
        // But for fractional delay, the canonical form is:
        //   y = coeff * raw + state
        //   state = raw - coeff * y
        let output = self.frac_coeff * raw + self.frac_state;
        self.frac_state = raw - self.frac_coeff * output;
        output
    }

    /// Read without allpass interpolation (for diagnostic use).
    #[inline]
    pub fn read_raw(&self) -> f64 {
        self.buffer[self.write_pos]
    }

    /// Read at a relative tap position (0 = oldest, length-1 = newest).
    #[inline]
    pub fn read_at(&self, offset: usize) -> f64 {
        let idx = (self.write_pos + offset) % self.length;
        self.buffer[idx]
    }

    /// Read at a fractional tap position with linear interpolation.
    #[inline]
    pub fn read_at_linear(&self, offset: f64) -> f64 {
        let int_offset = offset.floor() as usize;
        let frac = offset - int_offset as f64;
        let idx0 = (self.write_pos + int_offset) % self.length;
        let idx1 = (idx0 + 1) % self.length;
        self.buffer[idx0] * (1.0 - frac) + self.buffer[idx1] * frac
    }

    /// Add a value to the sample at the given relative tap position.
    /// Used for force injection (e.g. hammer striking a string).
    #[inline]
    pub fn add_at(&mut self, offset: usize, value: f64) {
        let idx = (self.write_pos + offset) % self.length;
        self.buffer[idx] += value;
    }

    /// Read at an absolute buffer index (spatially fixed point).
    #[inline]
    pub fn read_absolute(&self, index: usize) -> f64 {
        self.buffer[index % self.length]
    }

    /// Add a value at an absolute buffer index (spatially fixed point).
    /// Used for force injection at a fixed contact point on the string.
    #[inline]
    pub fn add_absolute(&mut self, index: usize, value: f64) {
        let idx = index % self.length;
        self.buffer[idx] += value;
    }

    /// Write a new sample and advance the write position.
    #[inline]
    pub fn write(&mut self, sample: f64) {
        self.buffer[self.write_pos] = sample;
        self.write_pos = (self.write_pos + 1) % self.length;
    }

    /// Fill the delay line with given samples.
    pub fn fill(&mut self, samples: &[f64]) {
        for (i, &s) in samples.iter().enumerate() {
            if i >= self.length {
                break;
            }
            self.buffer[i] = s;
        }
    }

    /// Fill with a closure `f(index) -> sample`.
    pub fn fill_with<F: FnMut(usize) -> f64>(&mut self, mut f: F) {
        for i in 0..self.length {
            self.buffer[i] = f(i);
        }
    }

    /// Get the integer delay length.
    pub fn length(&self) -> usize {
        self.length
    }

    /// Get the allpass fractional delay coefficient.
    pub fn frac_coeff(&self) -> f64 {
        self.frac_coeff
    }

    /// Total delay in samples (integer + fractional component).
    pub fn total_delay(&self) -> f64 {
        if self.frac_coeff.abs() < 1e-10 {
            return self.length as f64;
        }
        // From coeff = (1-d)/(1+d), solve: d = (1-coeff)/(1+coeff)
        let d = (1.0 - self.frac_coeff) / (1.0 + self.frac_coeff);
        self.length as f64 + d
    }

    /// Clear buffer and reset state.
    pub fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
        self.frac_state = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_delay() {
        let mut dl = DelayLine::new(4);
        dl.write(1.0);
        dl.write(2.0);
        dl.write(3.0);
        dl.write(4.0);
        // Now write_pos wraps to 0, oldest sample is at position 0 = 1.0
        assert_eq!(dl.read_raw(), 1.0);
    }

    #[test]
    fn test_for_frequency() {
        let dl = DelayLine::for_frequency(440.0, 44100.0);
        // 44100/440 = 100.227... → int 100, frac ~0.227
        // frac < 0.5 → adj to int 99, frac 1.227
        let total = dl.total_delay();
        assert!((total - 100.227).abs() < 0.01, "total_delay = {total}");
    }

    #[test]
    fn test_add_at() {
        let mut dl = DelayLine::new(8);
        dl.add_at(3, 5.0);
        assert_eq!(dl.read_at(3), 5.0);
        assert_eq!(dl.read_at(0), 0.0);
    }

    #[test]
    fn test_clear() {
        let mut dl = DelayLine::new(4);
        dl.write(1.0);
        dl.write(2.0);
        dl.clear();
        assert_eq!(dl.read_raw(), 0.0);
    }

    #[test]
    fn test_allpass_interpolation_preserves_dc() {
        // DC signal through allpass should pass unchanged after settling
        let mut dl = DelayLine::for_frequency(440.0, 44100.0);
        // Fill with constant 1.0
        dl.fill_with(|_| 1.0);
        // Run enough cycles for allpass transient to settle
        // (need at least 2x delay length for settling)
        let settle = dl.length() * 3;
        for _ in 0..settle {
            let _out = dl.read();
            dl.write(1.0);
        }
        // After settling, output should be ~1.0
        for _ in 0..100 {
            let out = dl.read();
            dl.write(1.0);
            assert!(
                (out - 1.0).abs() < 0.001,
                "DC not preserved after settling: {out}"
            );
        }
    }

    #[test]
    fn test_energy_conservation() {
        // A pulse through a delay line should not gain or lose energy
        let mut dl = DelayLine::new(16);
        dl.write(1.0);
        let mut energy = 0.0;
        for _ in 0..16 {
            let out = dl.read_raw();
            energy += out * out;
            dl.write(0.0);
        }
        assert!((energy - 1.0).abs() < 1e-10, "energy = {energy}");
    }
}
