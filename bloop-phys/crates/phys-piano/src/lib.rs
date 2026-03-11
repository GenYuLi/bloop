//! phys-piano: Piano physical model.
//!
//! Complete piano model assembling phys-core primitives:
//! - Hammer ODE (Hertzian contact) → string excitation
//! - Stiff string waveguide (DWGS) with dispersion + loss
//! - Coupled strings (scattering matrix) → dual-decay
//! - Soundboard (modal synthesis) → acoustic radiation
//!
//! Architecture based on research reports 01-05.

pub mod hammer;
pub mod string_model;
pub mod coupled_strings;
pub mod soundboard;
pub mod action_noise;
pub mod sympathetic;
pub mod piano;
