use rayon::prelude::*;
use std::f32::consts::PI;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

// --- Config & Constants ---
const SAMPLE_RATE: u32 = 44100;
const SOUND_SPEED: f32 = 343.0; // m/s
const IMAGE_WIDTH: usize = 800;
const IMAGE_HEIGHT: usize = 800;

// --- Math & Physics Models ---

#[derive(Clone, Copy)]
struct Vec3 {
    x: f32,
    y: f32,
    z: f32,
}

impl Vec3 {
    fn dist(&self, other: Vec3) -> f32 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2) + (self.z - other.z).powi(2))
            .sqrt()
    }
}

// 1. Audio Source Model: The "Bloop" (Minnaert Resonance approximation)
fn generate_bloop_sample(t: f32) -> f32 {
    let duration = 0.15; // seconds
    if t < 0.0 || t > duration {
        return 0.0;
    }

    // Frequency Sweep (Chirp): 600Hz -> 1000Hz approx
    // Using a quadratic sweep gives a "wetter" sound than linear
    let start_freq = 600.0;
    let end_freq = 1000.0;
    let freq = start_freq + (end_freq - start_freq) * (t / duration).powi(2);

    // Amplitude Envelope: Sharp attack, exponential decay
    let attack = 0.01;
    let amplitude = if t < attack {
        t / attack
    } else {
        (-15.0 * (t - attack)).exp()
    };

    // Signal
    amplitude * (2.0 * PI * freq * t).sin()
}

// --- IO Helpers ---

// WAV uses Little Endian. Rust handles this explicitly.
fn write_u32_le<W: Write>(w: &mut W, val: u32) -> std::io::Result<()> {
    w.write_all(&val.to_le_bytes())
}

fn write_u16_le<W: Write>(w: &mut W, val: u16) -> std::io::Result<()> {
    w.write_all(&val.to_le_bytes())
}

fn generate_audio(filename: &str, drop_pos: Vec3, listener_pos: Vec3) -> std::io::Result<()> {
    let duration_sec = 1.0;
    let total_frames = (duration_sec * SAMPLE_RATE as f32) as usize;

    // Ear positions (approximate head width 20cm)
    let left_ear = Vec3 {
        x: listener_pos.x - 0.1,
        ..listener_pos
    };
    let right_ear = Vec3 {
        x: listener_pos.x + 0.1,
        ..listener_pos
    };

    // Pre-calculate delays and attenuation
    let dist_l = drop_pos.dist(left_ear);
    let dist_r = drop_pos.dist(right_ear);

    let delay_l = dist_l / SOUND_SPEED;
    let delay_r = dist_r / SOUND_SPEED;

    // Attenuation: 1/r (clamped to avoid infinity)
    let attn_l = 1.0 / dist_l.max(0.5);
    let attn_r = 1.0 / dist_r.max(0.5);

    // Buffer for 16-bit PCM stereo (L, R, L, R...)
    // Pre-allocate to avoid re-allocation during loop
    let mut buffer = Vec::with_capacity(total_frames * 2);

    for i in 0..total_frames {
        let t_now = i as f32 / SAMPLE_RATE as f32;

        // Sample the source "back in time"
        let sample_l = generate_bloop_sample(t_now - delay_l) * attn_l;
        let sample_r = generate_bloop_sample(t_now - delay_r) * attn_r;

        // Convert f32 (-1.0..1.0) to i16 using clamping
        // Note: clamp is essential to prevent wrapping artifacts (crackling)
        let pcm_l = (sample_l.clamp(-1.0, 1.0) * 32760.0) as i16;
        let pcm_r = (sample_r.clamp(-1.0, 1.0) * 32760.0) as i16;

        buffer.push(pcm_l);
        buffer.push(pcm_r);
    }

    // Write WAV file
    let file = File::create(filename)?;
    let mut writer = BufWriter::new(file);

    // RIFF Header construction
    let data_size = (buffer.len() * 2) as u32; // bytes
    let chunk_size = 36 + data_size;

    writer.write_all(b"RIFF")?;
    write_u32_le(&mut writer, chunk_size)?;
    writer.write_all(b"WAVE")?;
    writer.write_all(b"fmt ")?;
    write_u32_le(&mut writer, 16)?; // PCM chunk size
    write_u16_le(&mut writer, 1)?; // AudioFormat (1=PCM)
    write_u16_le(&mut writer, 2)?; // NumChannels (Stereo)
    write_u32_le(&mut writer, SAMPLE_RATE)?;
    write_u32_le(&mut writer, SAMPLE_RATE * 4)?; // ByteRate
    write_u16_le(&mut writer, 4)?; // BlockAlign
    write_u16_le(&mut writer, 16)?; // BitsPerSample
    writer.write_all(b"data")?;
    write_u32_le(&mut writer, data_size)?;

    // Write payload
    for sample in buffer {
        write_u16_le(&mut writer, sample as u16)?;
    }

    writer.flush()?;
    println!("Generated Audio: {} (Stereo Spatial)", filename);
    Ok(())
}

fn generate_image(filename: &str, time: f32) -> std::io::Result<()> {
    // PPM Header
    let header = format!("P6\n{} {}\n255\n", IMAGE_WIDTH, IMAGE_HEIGHT);

    // Pixel Buffer: Flattened RGB vector
    // Using Rayon for parallel iteration - this is where Rust shines.
    // par_chunks_mut splits the work across all CPU cores automatically.
    let mut pixels = vec![0u8; IMAGE_WIDTH * IMAGE_HEIGHT * 3];

    pixels.par_chunks_mut(3).enumerate().for_each(|(i, pixel)| {
        let x = (i % IMAGE_WIDTH) as f32;
        let y = (i / IMAGE_WIDTH) as f32;

        let cx = IMAGE_WIDTH as f32 / 2.0;
        let cy = IMAGE_HEIGHT as f32 / 2.0;

        let dx = x - cx;
        let dy = y - cy;
        let r = (dx * dx + dy * dy).sqrt();

        // Ripple Math: Damped Sine Wave
        // z = A * e^(-damping * r) * cos(k*r - w*t)
        let amplitude = 127.0;
        let damping = (-0.02 * r).exp();
        let phase = 0.3 * r - 15.0 * time;
        let wave = phase.cos();

        let z = amplitude * damping * wave;

        // Color mapping (Grayscale + Blue tint)
        let val = (128.0 + z).clamp(0.0, 255.0) as u8;

        pixel[0] = (val as f32 * 0.8) as u8; // R
        pixel[1] = (val as f32 * 0.9) as u8; // G
        pixel[2] = val; // B
    });

    // Write to file
    let file = File::create(filename)?;
    let mut writer = BufWriter::new(file);
    writer.write_all(header.as_bytes())?;
    writer.write_all(&pixels)?;

    println!("Generated Image: {} (Snapshot at t={:.2}s)", filename, time);
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("--- Starting Rust Simulation (Jeff Dean Mode) ---");
    let start = std::time::Instant::now();

    // Setup positions
    let drop_pos = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    // Listener is 5m to the right, 2m up
    let listener_pos = Vec3 {
        x: 5.0,
        y: 2.0,
        z: 0.0,
    };

    // 1. Generate Spatial Audio
    generate_audio("output_sound.wav", drop_pos, listener_pos)?;

    // 2. Generate Visual Snapshot
    generate_image("output_ripple.ppm", 1.5)?;

    let duration = start.elapsed();
    println!("Simulation complete in {:.2?}", duration);

    Ok(())
}
