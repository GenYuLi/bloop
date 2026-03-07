/// Ring-buffer based delay line with fractional delay support.
///
/// Core building block for Karplus-Strong string synthesis
/// and other delay-based effects. Supports linear interpolation
/// for fractional sample positions, which is critical for accurate
/// pitch in string synthesis at higher frequencies.
#[derive(Debug, Clone)]
pub struct DelayLine {
    buffer: Vec<f32>,
    write_pos: usize,
    length: usize,
    /// Fractional part of the delay length for interpolation.
    fractional: f32,
}

impl DelayLine {
    /// Create a delay line with the given length in samples.
    pub fn new(length: usize) -> Self {
        Self {
            buffer: vec![0.0; length.max(1)],
            write_pos: 0,
            length: length.max(1),
            fractional: 0.0,
        }
    }

    /// Create a delay line sized for a given frequency at the sample rate.
    /// Stores the fractional part for interpolated reads.
    pub fn for_frequency(frequency: f32, sample_rate: f32) -> Self {
        let exact_len = sample_rate / frequency;
        let int_len = exact_len.floor() as usize;
        let frac = exact_len - int_len as f32;
        let len = int_len.max(1);
        Self {
            buffer: vec![0.0; len],
            write_pos: 0,
            length: len,
            fractional: frac,
        }
    }

    /// Read the oldest sample (delay output), with linear interpolation
    /// for the fractional delay component.
    #[inline]
    pub fn read(&self) -> f32 {
        if self.fractional < 1e-6 {
            return self.buffer[self.write_pos];
        }
        // Linear interpolation between two adjacent samples
        let idx0 = self.write_pos;
        let idx1 = if idx0 == 0 { self.length - 1 } else { idx0 - 1 };
        self.buffer[idx0] * (1.0 - self.fractional) + self.buffer[idx1] * self.fractional
    }

    /// Read at an arbitrary tap position (0 = oldest, length-1 = newest).
    pub fn read_at(&self, offset: usize) -> f32 {
        let idx = (self.write_pos + offset) % self.length;
        self.buffer[idx]
    }

    /// Add a value to an existing sample at the given tap position.
    /// Used for force injection (e.g. hammer striking a string).
    #[inline]
    pub fn add_at(&mut self, offset: usize, value: f32) {
        let idx = (self.write_pos + offset) % self.length;
        self.buffer[idx] += value;
    }

    /// Read at a fractional tap position with linear interpolation.
    #[inline]
    pub fn read_at_fractional(&self, offset: f32) -> f32 {
        let int_offset = offset.floor() as usize;
        let frac = offset - int_offset as f32;
        let idx0 = (self.write_pos + int_offset) % self.length;
        let idx1 = (idx0 + 1) % self.length;
        self.buffer[idx0] * (1.0 - frac) + self.buffer[idx1] * frac
    }

    /// Write a new sample and advance the write position.
    #[inline]
    pub fn write(&mut self, sample: f32) {
        self.buffer[self.write_pos] = sample;
        self.write_pos = (self.write_pos + 1) % self.length;
    }

    /// Fill the delay line with the given samples (for excitation).
    pub fn fill(&mut self, samples: &[f32]) {
        for (i, &s) in samples.iter().enumerate() {
            if i >= self.length {
                break;
            }
            self.buffer[i] = s;
        }
    }

    /// Fill with a closure.
    pub fn fill_with<F: FnMut(usize) -> f32>(&mut self, mut f: F) {
        for i in 0..self.length {
            self.buffer[i] = f(i);
        }
    }

    pub fn length(&self) -> usize {
        self.length
    }

    /// Read at an absolute buffer index (not relative to write_pos).
    /// Used for force injection where the contact point is spatially fixed.
    #[inline]
    pub fn read_absolute(&self, index: usize) -> f32 {
        self.buffer[index % self.length]
    }

    /// Add a value at an absolute buffer index (not relative to write_pos).
    /// Used for force injection at a fixed contact point on the string.
    #[inline]
    pub fn add_absolute(&mut self, index: usize, value: f32) {
        let idx = index % self.length;
        self.buffer[idx] += value;
    }

    pub fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }
}
