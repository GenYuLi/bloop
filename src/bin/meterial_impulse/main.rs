use std::f32::consts::PI;
use std::fs::File;
use std::io::{BufWriter, Write};

// --- Config ---
const SAMPLE_RATE: u32 = 44100;

// --- Physical Modeling Structures ---

/// A single vibration mode of a material
#[derive(Clone, Copy)]
struct Mode {
    frequency: f32, // Hz
    decay: f32,     // Higher = faster decay
    gain: f32,      // 0.0 - 1.0 relative amplitude
}

/// Material definition
struct Material {
    pub modes: Vec<Mode>,
    impact_noise_mix: f32, // How much "splat" noise to add
}

impl Material {
    // 1. Concrete / Wall: High damping, low frequencies, noisy
    fn concrete() -> Self {
        Material {
            modes: vec![
                Mode {
                    frequency: 150.0,
                    decay: 60.0,
                    gain: 1.0,
                }, // Main "Thud"
                Mode {
                    frequency: 320.0,
                    decay: 80.0,
                    gain: 0.6,
                },
                Mode {
                    frequency: 600.0,
                    decay: 100.0,
                    gain: 0.3,
                },
            ],
            impact_noise_mix: 0.8, // Concrete is rough, creates more splash noise
        }
    }

    // 2. Metal Plate: Low damping, inharmonic high frequencies, ringing
    fn metal_plate() -> Self {
        Material {
            modes: vec![
                // Fundamental
                Mode {
                    frequency: 1200.0,
                    decay: 3.0,
                    gain: 1.0,
                },
                // Inharmonic partials (ratios typically ~1.5, 2.3 for plates)
                Mode {
                    frequency: 1200.0 * 1.52,
                    decay: 5.0,
                    gain: 0.7,
                },
                Mode {
                    frequency: 1200.0 * 2.89,
                    decay: 7.0,
                    gain: 0.4,
                },
                Mode {
                    frequency: 1200.0 * 4.15,
                    decay: 9.0,
                    gain: 0.2,
                },
            ],
            impact_noise_mix: 0.1, // Metal is smooth, clean "ping"
        }
    }
}

// --- Synthesis Logic ---

/// Synthesizes the sound of a drop hitting a material
/// t: time in seconds since impact
fn synthesize_impact(t: f32, material: &Material) -> f32 {
    if t < 0.0 {
        return 0.0;
    }

    // 1. The Impact "Click" / "Splat" (Transient)
    // Modeled as a very short burst of filtered noise
    let noise_env = if t < 0.005 { 1.0 - (t / 0.005) } else { 0.0 };
    // Pseudo-random noise (deterministic for reproducibility)
    let noise = ((t * 12345.678).sin() * 43758.5453).fract();
    let impact_splat = noise * noise_env * material.impact_noise_mix;

    // 2. The Material Resonance (Modal Synthesis)
    let mut resonance = 0.0;
    for mode in &material.modes {
        // Optimisation note: In a real engine, pre-calc coefficients.
        // y = A * e^(-kt) * sin(wt)
        let amp = mode.gain * (-mode.decay * t).exp();

        // If amplitude is negligible, skip sin calculation (Optimization)
        if amp < 0.0001 {
            continue;
        }

        resonance += amp * (2.0 * PI * mode.frequency * t).sin();
    }

    // Combine
    (impact_splat + resonance).clamp(-1.0, 1.0)
}

// --- WAV Helpers (Simplified from previous) ---
fn write_wav(filename: &str, samples: &[f32]) -> std::io::Result<()> {
    let file = File::create(filename)?;
    let mut writer = BufWriter::new(file);

    // Minimal Header construction for mono
    let data_len = samples.len() * 2;
    writer.write_all(b"RIFF")?;
    writer.write_all(&((36 + data_len) as u32).to_le_bytes())?;
    writer.write_all(b"WAVEfmt ")?;
    writer.write_all(&16u32.to_le_bytes())?;
    writer.write_all(&1u16.to_le_bytes())?; // PCM
    writer.write_all(&1u16.to_le_bytes())?; // Mono
    writer.write_all(&SAMPLE_RATE.to_le_bytes())?;
    writer.write_all(&(SAMPLE_RATE * 2).to_le_bytes())?;
    writer.write_all(&2u16.to_le_bytes())?;
    writer.write_all(&16u16.to_le_bytes())?;
    writer.write_all(b"data")?;
    writer.write_all(&(data_len as u32).to_le_bytes())?;

    for &s in samples {
        let val = (s.clamp(-1.0, 1.0) * 32760.0) as i16;
        writer.write_all(&val.to_le_bytes())?;
    }
    println!("Generated: {}", filename);
    Ok(())
}

fn main() -> std::io::Result<()> {
    println!("--- Material Impact Simulation ---");

    let duration = 1.0; // seconds
    let num_samples = (duration * SAMPLE_RATE as f32) as usize;

    // Generate Concrete Sound
    let concrete_mat = Material::concrete();
    let mut concrete_buf = Vec::with_capacity(num_samples);
    for i in 0..num_samples {
        concrete_buf.push(synthesize_impact(
            i as f32 / SAMPLE_RATE as f32,
            &concrete_mat,
        ));
    }
    write_wav("impact_concrete.wav", &concrete_buf)?;

    // Generate Metal Sound
    let metal_mat = Material::metal_plate();
    let mut metal_buf = Vec::with_capacity(num_samples);
    for i in 0..num_samples {
        metal_buf.push(synthesize_impact(i as f32 / SAMPLE_RATE as f32, &metal_mat));
    }
    write_wav("impact_metal.wav", &metal_buf)?;

    Ok(())
}
