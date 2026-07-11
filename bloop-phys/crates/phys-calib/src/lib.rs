//! phys-calib: automatic parameter calibration for phys-piano.
//!
//! The realism strategy's core deliverable (master plan Phase C): a
//! render → measure → optimize loop that fits per-note physical parameters
//! to reference recordings, replacing tuning by ear.
//!
//! Offline tool — no realtime constraints anywhere in this crate.

pub mod loss;
pub mod optimize;
pub mod param_space;
