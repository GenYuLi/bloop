//! Piano hammer model: Hertzian contact ODE.
//!
//! The hammer-string interaction is modeled as a nonlinear spring:
//!   F(t) = K * max(0, η_H(t) - y(x₀, t))^p
//!
//! where η_H is the hammer position, y is the string displacement at the
//! strike point, K is the felt stiffness, and p is the nonlinear exponent.
//!
//! Integration uses Velocity Verlet (symplectic, 2nd order, energy-conserving).
//!
//! References:
//! - Chaigne & Askenfelt 1994: "Numerical simulations of piano strings"
//! - Boutillon 1988: "Model for piano hammers"
//! - Stulov 1995: "Hysteretic model of the grand piano hammer felt"

/// MIDI velocity to hammer speed mapping.
/// Physical range: pp (~0.5 m/s) to ff (~6.0 m/s).
/// MIDI velocity 1-127 maps linearly with a power curve for feel.
const HAMMER_SPEED_MIN: f64 = 0.5;
const HAMMER_SPEED_MAX: f64 = 6.0;
/// Velocity curve exponent: >1 makes soft playing easier.
const VELOCITY_CURVE_EXP: f64 = 1.5;

/// Maximum contact duration in samples before forced release.
/// Safety limit: 20ms at 44.1kHz = 882 samples.
const MAX_CONTACT_SAMPLES: u32 = 882;

/// Hammer parameters for one piano key.
#[derive(Debug, Clone, Copy)]
pub struct HammerParams {
    /// Hammer mass in kg.
    pub mass: f64,
    /// Felt stiffness coefficient in N/m^p.
    pub stiffness: f64,
    /// Nonlinear exponent (typically 2.0–4.0).
    pub exponent: f64,
    /// Strike position as fraction of string length (0.0–1.0).
    pub strike_ratio: f64,
}

impl HammerParams {
    /// Create hammer parameters for a given MIDI note.
    ///
    /// Key number n: 1 = A0 (MIDI 21), 49 = A4 (MIDI 69), 88 = C8 (MIDI 108).
    ///
    /// Stiffness and exponent from Chaigne & Askenfelt 1994 Table I,
    /// mass from Conklin 1996, strike ratio from Conklin 1996.
    pub fn for_midi_note(midi: u8) -> Self {
        let n = (midi as f64 - 20.0).clamp(1.0, 88.0);

        // Mass: m_H(n) = 11.074 - 0.074*n + 0.0001*n² [grams]
        // Conklin 1996: ~11g bass, ~8g mid, ~5g treble
        let mass_g = 11.074 - 0.074 * n + 0.0001 * n * n;
        let mass = mass_g.max(2.0) * 1e-3; // grams to kg

        // Exponent p: 2.3 (bass) → 3.3 (treble)
        // Chaigne 1994: softer bass felts have lower p
        let exponent = 2.3 + (n - 1.0) / 87.0;

        // Stiffness K in N/m^p: log-linear from A0 to C8
        // Reference: Chaigne & Askenfelt 1994
        //   A0 (n=1):  K ≈ 1×10⁸, contact ~6ms
        //   C4 (n=40): K ≈ 5×10⁸, contact ~4ms
        //   C8 (n=88): K ≈ 4×10⁹, contact ~2ms
        let stiffness = 9.6e7 * (0.0424 * n).exp();

        // Strike ratio: from Conklin 1996
        // ~1/8 for bass, decreasing to ~1/12 for treble
        let strike_ratio = if n < 40.0 {
            0.125
        } else if n < 65.0 {
            0.125 - (n - 40.0) * 0.0016 // 0.125 to ~0.085
        } else {
            0.085 - (n - 65.0) * 0.001 // 0.085 to ~0.062
        };

        Self {
            mass,
            stiffness,
            exponent,
            strike_ratio: strike_ratio.clamp(0.05, 0.2),
        }
    }

    /// Create from explicit parameter values (e.g. loaded from JSON).
    pub fn new(mass_kg: f64, stiffness: f64, exponent: f64, strike_ratio: f64) -> Self {
        Self {
            mass: mass_kg,
            stiffness,
            exponent,
            strike_ratio,
        }
    }
}

/// Hammer state for Velocity Verlet integration.
#[derive(Debug, Clone)]
pub struct Hammer {
    /// Current hammer position (m). Positive = toward string.
    position: f64,
    /// Current hammer velocity (m/s). Positive = toward string.
    velocity: f64,
    /// Previous acceleration for Verlet (m/s²).
    accel_prev: f64,
    /// Whether the hammer is still actively interacting.
    active: bool,
    /// Contact sample counter.
    contact_count: u32,
    /// Whether the hammer has ever made contact (for release detection).
    has_contacted: bool,
    /// Hammer parameters.
    params: HammerParams,
    /// Time step (1/sample_rate).
    dt: f64,
}

impl Hammer {
    /// Create a new hammer in idle state.
    pub fn new(params: HammerParams, sample_rate: f64) -> Self {
        Self {
            position: 0.0,
            velocity: 0.0,
            accel_prev: 0.0,
            active: false,
            contact_count: 0,
            has_contacted: false,
            params,
            dt: 1.0 / sample_rate,
        }
    }

    /// Trigger the hammer with a MIDI velocity (1–127).
    ///
    /// Sets the initial hammer velocity. The hammer starts just
    /// below the string surface and moves upward.
    pub fn strike(&mut self, midi_velocity: u8) {
        let v_norm = (midi_velocity as f64 / 127.0).clamp(0.01, 1.0);
        let v_curved = v_norm.powf(VELOCITY_CURVE_EXP);
        let hammer_speed = HAMMER_SPEED_MIN + v_curved * (HAMMER_SPEED_MAX - HAMMER_SPEED_MIN);

        // Initial position: slightly below string (negative = below surface)
        self.position = -0.001;
        self.velocity = hammer_speed;
        self.accel_prev = 0.0;
        self.active = true;
        self.contact_count = 0;
        self.has_contacted = false;
    }

    /// Process one sample of the hammer ODE.
    ///
    /// `y_string`: String displacement at the strike point (m).
    ///
    /// Returns: Contact force F(t) in Newtons. Zero if not in contact.
    ///
    /// Uses Velocity Verlet integration:
    /// 1. Half-step velocity: v += 0.5 * a_prev * dt
    /// 2. Full-step position: x += v * dt
    /// 3. Compute new force and acceleration
    /// 4. Complete velocity: v += 0.5 * a_new * dt
    #[inline]
    pub fn process_one(&mut self, y_string: f64) -> f64 {
        if !self.active {
            return 0.0;
        }

        let dt = self.dt;

        // 1. Half-step velocity
        let v_half = self.velocity + 0.5 * self.accel_prev * dt;

        // 2. Full-step position
        self.position += v_half * dt;

        // 3. Compute compression and force
        let compression = (self.position - y_string).max(0.0);
        let force = if compression > 0.0 {
            self.has_contacted = true;
            self.contact_count += 1;
            self.params.stiffness * compression.powf(self.params.exponent)
        } else {
            0.0
        };

        // 4. New acceleration (hammer decelerated by contact force)
        let accel_new = -force / self.params.mass;

        // 5. Complete velocity update
        self.velocity = v_half + 0.5 * accel_new * dt;

        // 6. Save acceleration for next step
        self.accel_prev = accel_new;

        // 7. Check release condition
        if self.has_contacted && compression == 0.0 && self.velocity < 0.0 {
            // Hammer has left the string
            self.active = false;
        }

        // Safety: force release after max contact time
        if self.contact_count > MAX_CONTACT_SAMPLES {
            self.active = false;
        }

        force
    }

    /// Whether the hammer is still active (hasn't released yet).
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Current hammer position.
    pub fn position(&self) -> f64 {
        self.position
    }

    /// Current hammer velocity.
    pub fn velocity(&self) -> f64 {
        self.velocity
    }

    /// Number of samples the hammer has been in contact.
    pub fn contact_samples(&self) -> u32 {
        self.contact_count
    }

    /// Reset hammer to idle state.
    pub fn reset(&mut self) {
        self.position = 0.0;
        self.velocity = 0.0;
        self.accel_prev = 0.0;
        self.active = false;
        self.contact_count = 0;
        self.has_contacted = false;
    }

    /// Get the strike position as a sample index for a given delay line length.
    pub fn strike_index(&self, delay_length: usize) -> usize {
        ((self.params.strike_ratio * delay_length as f64).round() as usize)
            .clamp(1, delay_length - 1)
    }

    /// Get a reference to the hammer parameters.
    pub fn params(&self) -> &HammerParams {
        &self.params
    }
}

/// Convert MIDI velocity (1–127) to hammer speed (m/s).
pub fn midi_to_hammer_speed(midi_velocity: u8) -> f64 {
    let v_norm = (midi_velocity as f64 / 127.0).clamp(0.01, 1.0);
    let v_curved = v_norm.powf(VELOCITY_CURVE_EXP);
    HAMMER_SPEED_MIN + v_curved * (HAMMER_SPEED_MAX - HAMMER_SPEED_MIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hammer_params_c4() {
        let params = HammerParams::for_midi_note(60);
        assert!(
            params.mass > 0.003 && params.mass < 0.012,
            "C4 mass = {}kg",
            params.mass
        );
        assert!(
            params.exponent > 2.0 && params.exponent < 4.0,
            "C4 exponent = {}",
            params.exponent
        );
        assert!(
            params.stiffness > 1e6,
            "C4 stiffness = {}",
            params.stiffness
        );
        assert!(
            (params.strike_ratio - 0.125).abs() < 0.01,
            "C4 strike_ratio = {}",
            params.strike_ratio
        );
    }

    #[test]
    fn test_hammer_contact_and_release() {
        let params = HammerParams::new(0.007, 4e8, 3.0, 0.125);
        let mut hammer = Hammer::new(params, 44100.0);
        hammer.strike(80); // mf velocity

        let mut peak_force = 0.0_f64;
        let mut contact_started = false;
        let mut released = false;

        // Simulate with a stationary string (y=0)
        for _ in 0..2000 {
            let force = hammer.process_one(0.0);
            if force > 0.0 {
                contact_started = true;
                peak_force = peak_force.max(force);
            }
            if contact_started && !hammer.is_active() {
                released = true;
                break;
            }
        }

        assert!(contact_started, "hammer should make contact");
        assert!(released, "hammer should release");
        assert!(
            peak_force > 1.0,
            "peak force should be significant: {peak_force}"
        );
    }

    #[test]
    fn test_ff_shorter_contact_than_pp() {
        let params = HammerParams::new(0.007, 4e8, 3.0, 0.125);

        // pp: velocity = 20
        let mut hammer_pp = Hammer::new(params, 44100.0);
        hammer_pp.strike(20);
        let mut pp_contact = 0u32;
        for _ in 0..2000 {
            let f = hammer_pp.process_one(0.0);
            if f > 0.0 {
                pp_contact += 1;
            }
            if !hammer_pp.is_active() && pp_contact > 0 {
                break;
            }
        }

        // ff: velocity = 120
        let mut hammer_ff = Hammer::new(params, 44100.0);
        hammer_ff.strike(120);
        let mut ff_contact = 0u32;
        for _ in 0..2000 {
            let f = hammer_ff.process_one(0.0);
            if f > 0.0 {
                ff_contact += 1;
            }
            if !hammer_ff.is_active() && ff_contact > 0 {
                break;
            }
        }

        assert!(
            ff_contact < pp_contact,
            "ff contact ({ff_contact}) should be shorter than pp ({pp_contact})"
        );
    }

    #[test]
    fn test_midi_velocity_mapping() {
        let v_pp = midi_to_hammer_speed(10);
        let v_ff = midi_to_hammer_speed(120);
        assert!(v_pp < 1.5, "pp speed = {v_pp}");
        assert!(v_ff > 4.0, "ff speed = {v_ff}");
        assert!(v_ff > v_pp, "ff should be faster than pp");
    }

    #[test]
    fn test_idle_hammer_no_force() {
        let params = HammerParams::new(0.007, 4e8, 3.0, 0.125);
        let mut hammer = Hammer::new(params, 44100.0);
        assert_eq!(hammer.process_one(0.0), 0.0);
        assert!(!hammer.is_active());
    }

    #[test]
    fn test_energy_roughly_conserved() {
        // With a stationary string, the hammer should bounce back
        // with approximately the same speed (energy conservation)
        let params = HammerParams::new(0.007, 4e8, 3.0, 0.125);
        let mut hammer = Hammer::new(params, 44100.0);
        hammer.strike(80);
        let initial_speed = hammer.velocity().abs();

        for _ in 0..2000 {
            hammer.process_one(0.0);
            if !hammer.is_active() {
                break;
            }
        }

        let final_speed = hammer.velocity().abs();
        // With symplectic integrator, energy should be well conserved
        let ratio = final_speed / initial_speed;
        assert!(
            ratio > 0.9 && ratio < 1.1,
            "energy not conserved: initial={initial_speed:.3}, final={final_speed:.3}, ratio={ratio:.3}"
        );
    }
}
