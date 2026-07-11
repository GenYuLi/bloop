//! phys-measure: Audio quality measurement system.
//!
//! Provides objective metrics for comparing synthesized vs real instrument recordings.
//! Designed to run in `cargo test` for automated regression testing.
//!
//! Pipeline (from research/notes/06_audio_metrics.md):
//!   1. DTW alignment (time-warp reference and test signals)
//!   2. LSD (Log-Spectral Distance) — spectral energy difference
//!   3. MFCC cosine distance — timbral similarity
//!   4. Multi-resolution STFT loss — multi-scale spectral comparison

pub mod decay_fit;
pub mod dtw;
pub mod lsd;
pub mod mfcc;
pub mod partials;
pub mod report;
pub mod stft;
pub mod wavio;
