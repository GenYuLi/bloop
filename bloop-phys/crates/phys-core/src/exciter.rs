//! Excitation models: hammer, pluck, bow, mallet.
//!
//! Architecture (from research/notes/01_hammer_physics.md):
//!   Per-sample ODE for nonlinear hammer-string interaction.
//!   F(t) = K * max(0, eta_H(t) - y(x0, t))^p
//!
//! Key references:
//! - Chaigne & Askenfelt 1994: piano hammer model
//! - Stulov 1995: hysteretic hammer model
//! - Boutillon 1988: hammer felt compression

// TODO: Phase B implementation
