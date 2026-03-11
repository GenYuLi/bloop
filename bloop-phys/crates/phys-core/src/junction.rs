//! Coupling junctions: bridge, nut, and scattering matrices.
//!
//! Architecture (from research/notes/02_coupled_strings.md):
//!   Scattering matrix S couples N strings through bridge impedance Z_bridge.
//!   S = I - 2/(sum(Z_i) + Z_bridge) * Z * [1 1 ... 1]
//!
//! Key references:
//! - Weinreich 1977: "Coupled piano strings"
//! - Smith (CCRMA): scattering junction theory

// TODO: Phase B implementation
