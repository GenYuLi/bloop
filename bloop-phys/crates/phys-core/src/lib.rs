//! phys-core: Common physical modeling primitives.
//!
//! Provides reusable DSP building blocks for physical modeling synthesis:
//!
//! ## Phase A — Low-level primitives (implemented)
//! - [`delay_line`]: Ring-buffer with allpass fractional delay interpolation
//! - [`allpass`]: First-order allpass filter and cascaded dispersion chain
//! - [`biquad`]: Second-order biquad filter with loss filter design
//!
//! ## Phase B — Waveguide components (stubs)
//! - [`waveguide`]: DWGS stiff string (delay + dispersion + loss)
//! - [`junction`]: Scattering matrix for multi-string coupling
//! - [`exciter`]: Hammer/pluck/bow ODE solvers
//!
//! ## Phase C — Body modeling (stubs)
//! - [`modal`]: Parallel resonator bank for soundboard/body

// Phase A: primitives
pub mod allpass;
pub mod biquad;
pub mod delay_line;

// Phase B: waveguide components
pub mod exciter;
pub mod junction;
pub mod waveguide;

// Phase C: body modeling
pub mod modal;
