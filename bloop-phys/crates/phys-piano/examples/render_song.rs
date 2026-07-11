//! Render a short piano piece using the phys-piano model.
//!
//! Usage: cargo run --example render_song --release

use phys_piano::piano::PianoModel;

fn main() {
    let sr = 44100.0;
    let output_dir = "test_output/phase_c_v2";
    std::fs::create_dir_all(output_dir).unwrap();

    let mut piano = PianoModel::new(sr);

    // Clair de Lune opening phrase (simplified) — Debussy
    // Tempo ~72 BPM, quarter = 0.833s
    let q = 0.75; // quarter note duration
    let h = q * 2.0; // half
    let w = q * 4.0; // whole
    let e = q / 2.0; // eighth

    // (time_sec, midi_note, velocity, duration_sec)
    let notes: Vec<(f64, u8, u8, f64)> = vec![
        // Bar 1-2: Db major arpeggiated chords (gentle)
        // Left hand bass
        (0.0, 49, 50, w * 2.0), // Db2
        (0.0, 56, 45, w * 2.0), // Ab2
        // Right hand melody — pp, flowing
        (0.0, 73, 55, q),         // Db5
        (q, 72, 50, q),           // C5
        (q * 2.0, 68, 55, h),     // Ab4
        (w, 73, 55, q),           // Db5
        (w + q, 72, 50, q),       // C5
        (w + q * 2.0, 68, 55, h), // Ab4
        // Bar 3-4
        (w * 2.0, 44, 50, w * 2.0),     // Ab1 bass
        (w * 2.0, 51, 45, w * 2.0),     // Eb2
        (w * 2.0, 75, 60, q),           // Eb5
        (w * 2.0 + q, 73, 55, q),       // Db5
        (w * 2.0 + q * 2.0, 72, 55, q), // C5
        (w * 2.0 + q * 3.0, 68, 55, q), // Ab4
        (w * 3.0, 73, 58, q),           // Db5
        (w * 3.0 + q, 72, 52, q),       // C5
        (w * 3.0 + q * 2.0, 68, 52, h), // Ab4
        // Bar 5-6: rising phrase
        (w * 4.0, 49, 50, w * 2.0),   // Db2
        (w * 4.0, 56, 45, w * 2.0),   // Ab2
        (w * 4.0, 68, 60, e),         // Ab4
        (w * 4.0 + e, 70, 58, e),     // Bb4
        (w * 4.0 + q, 72, 62, q),     // C5
        (w * 4.0 + h, 73, 65, q),     // Db5
        (w * 4.0 + h + q, 75, 60, q), // Eb5
        (w * 5.0, 76, 65, h),         // E5
        (w * 5.0 + h, 75, 58, h),     // Eb5
        // Bar 7-8: gentle descent to rest
        (w * 6.0, 46, 48, w * 2.0), // Bb1
        (w * 6.0, 53, 45, w * 2.0), // F2
        (w * 6.0, 73, 55, q),       // Db5
        (w * 6.0 + q, 72, 50, q),   // C5
        (w * 6.0 + h, 68, 55, h),   // Ab4
        (w * 7.0, 65, 50, q),       // F4
        (w * 7.0 + q, 64, 45, q),   // E4
        (w * 7.0 + h, 61, 40, w),   // Db4 — ending, pp
    ];

    let tail = 3.0; // seconds of reverb tail after last note
    let last_end = notes
        .iter()
        .map(|(t, _, _, d)| t + d)
        .fold(0.0_f64, f64::max);
    let total_samples = ((last_end + tail) * sr) as usize;

    println!(
        "Rendering Clair de Lune excerpt ({:.1}s)...",
        total_samples as f64 / sr
    );

    let mut buffer = vec![0.0f64; total_samples];
    let mut note_offs: Vec<(usize, u8)> = Vec::new();

    // Schedule all note-ons and note-offs
    for &(time, midi, vel, dur) in &notes {
        let on_sample = (time * sr) as usize;
        let off_sample = ((time + dur) * sr) as usize;
        note_offs.push((off_sample, midi));

        // We'll process sample by sample, triggering events as we go
        let _ = (on_sample, midi, vel);
    }

    // Sort events
    let mut events: Vec<(usize, bool, u8, u8)> = Vec::new(); // (sample, is_on, midi, vel)
    for &(time, midi, vel, dur) in &notes {
        let on = (time * sr) as usize;
        let off = ((time + dur) * sr) as usize;
        events.push((on, true, midi, vel));
        events.push((off, false, midi, 0));
    }
    events.sort_by_key(|e| (e.0, !e.1)); // note-offs before note-ons at same time

    let mut event_idx = 0;
    for i in 0..total_samples {
        // Fire events at this sample
        while event_idx < events.len() && events[event_idx].0 <= i {
            let (_, is_on, midi, vel) = events[event_idx];
            if is_on {
                piano.note_on(midi, vel);
            } else {
                piano.note_off(midi);
            }
            event_idx += 1;
        }
        buffer[i] = piano.process_one();
    }

    // Normalize
    let peak = buffer.iter().map(|s| s.abs()).fold(0.0_f64, f64::max);
    if peak > 1e-10 {
        let scale = 0.85 / peak;
        for s in &mut buffer {
            *s *= scale;
        }
    }

    let path = format!("{output_dir}/clair_de_lune.wav");
    write_wav(&path, &buffer, sr as u32);
    println!("Done: {path}");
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
