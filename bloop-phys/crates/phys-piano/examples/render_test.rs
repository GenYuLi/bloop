//! Render test WAVs from the phys-piano model.
//!
//! Usage: cargo run --example render_test --release

use phys_piano::piano::render_note;
use phys_piano::coupled_strings::CoupledStrings;
use phys_piano::piano::params_for_note;

fn main() {
    let sample_rate = 44100.0;
    let output_dir = "test_output/phase_c_v2";

    // Ensure output directory exists
    std::fs::create_dir_all(output_dir).unwrap();

    println!("Rendering phys-piano test notes...\n");

    // Test notes: various registers and velocities
    let notes = [
        (60, 80, "phys_C4_mf", 2.0, 1.0),    // C4 mezzo-forte
        (60, 30, "phys_C4_pp", 2.0, 1.0),     // C4 pianissimo
        (60, 120, "phys_C4_ff", 2.0, 1.0),    // C4 fortissimo
        (21, 80, "phys_A0_mf", 3.0, 1.0),     // A0 bass
        (44, 80, "phys_Gs2_mf", 2.0, 1.0),    // G#2 (ref comparison)
        (69, 80, "phys_A4_mf", 2.0, 1.0),     // A4
        (96, 80, "phys_C7_mf", 1.5, 1.5),     // C7 treble (no damper)
    ];

    for (midi, velocity, name, hold, tail) in &notes {
        print!("  {name} (MIDI {midi}, vel {velocity})...");
        let buffer = render_note(*midi, *velocity, *hold, *tail, sample_rate);

        let path = format!("{output_dir}/{name}.wav");
        write_wav(&path, &buffer, sample_rate as u32);
        println!(" done ({:.1}s)", buffer.len() as f64 / sample_rate);
    }

    // Diagnostic: render C4 and A0 without soundboard (raw string output)
    println!("\nRendering diagnostic (no soundboard) versions...\n");
    let diag_notes: [(u8, u8, &str, f64, f64); 2] = [
        (60, 80, "phys_C4_mf_raw", 2.0, 1.0),
        (21, 80, "phys_A0_mf_raw", 3.0, 1.0),
    ];

    for (midi, velocity, name, hold, tail) in &diag_notes {
        print!("  {name} (MIDI {midi}, vel {velocity}, no soundboard)...");
        let buffer = render_raw(*midi, *velocity, *hold, *tail, sample_rate);
        let path = format!("{output_dir}/{name}.wav");
        write_wav(&path, &buffer, sample_rate as u32);
        println!(" done ({:.1}s)", buffer.len() as f64 / sample_rate);
    }

    println!("\nAll test WAVs written to {output_dir}/");
}

/// Render a note without the soundboard (raw coupled strings output).
fn render_raw(
    midi: u8,
    velocity: u8,
    duration_secs: f64,
    tail_secs: f64,
    sample_rate: f64,
) -> Vec<f64> {
    let params = params_for_note(midi);
    let mut key = CoupledStrings::new(&params, sample_rate);
    key.note_on(velocity);

    let on_samples = (duration_secs * sample_rate) as usize;
    let tail_samples = (tail_secs * sample_rate) as usize;
    let total = on_samples + tail_samples;

    let mut buffer = Vec::with_capacity(total);
    for i in 0..total {
        if i == on_samples {
            key.note_off();
        }
        buffer.push(key.process_one());
    }

    // Normalize
    let peak = buffer.iter().map(|s| s.abs()).fold(0.0_f64, f64::max);
    if peak > 1e-10 {
        let scale = 0.9 / peak;
        for s in &mut buffer {
            *s *= scale;
        }
    }
    buffer
}

fn write_wav(path: &str, buffer: &[f64], sample_rate: u32) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).unwrap();
    for &sample in buffer {
        let s16 = (sample * 32767.0).clamp(-32768.0, 32767.0) as i16;
        writer.write_sample(s16).unwrap();
    }
    writer.finalize().unwrap();
}
