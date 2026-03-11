//! Chopin Minute Waltz (小狗圓舞曲), Op. 64 No. 1, D-flat major — simplified.
//!
//! Usage: cargo run --example render_waltz --release

use phys_piano::piano::PianoModel;

/// 2×q = half note
#[inline(always)]
fn h(q: f64) -> f64 { q * 2.0 }

fn main() {
    let sr = 44100.0;
    let output_dir = "test_output/phase_c_v2";
    std::fs::create_dir_all(output_dir).unwrap();

    let mut piano = PianoModel::new(sr);

    // Tempo ~200 BPM, 3/4 waltz time
    let bpm = 200.0;
    let q  = 60.0 / bpm;   // 0.30s quarter note
    let e  = q / 2.0;      // eighth
    let s  = q / 4.0;      // sixteenth
    let dh = q * 3.0;      // dotted half = one full 3/4 bar

    // Db major MIDI reference:
    // Db2=37 Ab2=44
    // Db3=49 Eb3=51 F3=53 Gb3=54 Ab3=56 Bb3=58 C4=60
    // Db4=61 Eb4=63 F4=65 Gb4=66 Ab4=68 Bb4=70 C5=72
    // Db5=73 Eb5=75 F5=77 Gb5=78 Ab5=80 Bb5=82 C6=84 Db6=85

    // (time_sec, midi_note, velocity, duration_sec)
    let mut n: Vec<(f64, u8, u8, f64)> = Vec::new();
    let mut t = 0.0_f64;

    // Left-hand waltz bass helper: bass beat1, chord beats 2-3
    macro_rules! lh {
        ($t:expr, $bass:expr, $ch1:expr, $ch2:expr, $vel:expr) => {{
            let v = $vel as u8;
            n.push(($t,       $bass, v,            q));
            n.push(($t + q,   $ch1,  v.saturating_sub(12), dh - q));
            n.push(($t + q,   $ch2,  v.saturating_sub(12), dh - q));
        }};
    }

    // Ascending run from Db4 to Ab5 (12 sixteenths = 3 beats)
    let run_up = [61u8, 63, 65, 66, 68, 70, 72, 73, 75, 77, 78, 80]; // Db4→Ab5

    // ═══════════════════════════════════════════════
    // A SECTION — bars 1-13
    // ═══════════════════════════════════════════════

    // Bar 1: ascending 16th-note run
    for (i, &m) in run_up.iter().enumerate() { n.push((t + i as f64 * s, m, 68, s * 1.5)); }
    lh!(t, 37u8, 53u8, 56u8, 52u8); t += dh;

    // Bar 2: Bb5 Ab5 Gb5 (descending melody head)
    n.push((t,         82, 72, q * 0.9));
    n.push((t + q,     80, 70, q * 0.9));
    n.push((t + h(q),  78, 68, q * 0.9));
    lh!(t, 37u8, 53u8, 56u8, 50u8); t += dh;

    // Bar 3: F5 Eb5 Db5 – Eb5 F5 (running passage)
    n.push((t,              77, 65, e));
    n.push((t + e,          75, 63, e));
    n.push((t + q,          73, 60, q));
    n.push((t + h(q),       75, 62, e));
    n.push((t + h(q) + e,   77, 64, e));
    lh!(t, 37u8, 53u8, 56u8, 50u8); t += dh;

    // Bar 4: Gb5 Ab5 Bb5 (rising again)
    n.push((t,        78, 68, q));
    n.push((t + q,    80, 70, q));
    n.push((t + h(q), 82, 72, q));
    lh!(t, 37u8, 53u8, 56u8, 50u8); t += dh;

    // Bar 5: C6 + Db6 flourish
    n.push((t,        84, 75, h(q)));
    n.push((t + h(q), 85, 72, q));
    lh!(t, 37u8, 53u8, 56u8, 52u8); t += dh;

    // Bar 6: Bb5 Ab5 Gb5 (echo, softer)
    n.push((t,        82, 68, q * 0.9));
    n.push((t + q,    80, 65, q * 0.9));
    n.push((t + h(q), 78, 62, q * 0.9));
    lh!(t, 37u8, 53u8, 56u8, 48u8); t += dh;

    // Bar 7: F5 Eb5 Db5 Eb5 Db5 Bb4 (trailing descent)
    n.push((t,              77, 62, e));
    n.push((t + e,          75, 60, e));
    n.push((t + q,          73, 58, e));
    n.push((t + q + e,      75, 60, e));
    n.push((t + h(q),       73, 58, e));
    n.push((t + h(q) + e,   70, 55, e));
    lh!(t, 37u8, 53u8, 56u8, 48u8); t += dh;

    // Bar 8: Ab4 hold (breath)
    n.push((t, 68, 58, dh));
    lh!(t, 44u8, 56u8, 60u8, 50u8); t += dh;

    // Bars 9-12: repeat A theme, slightly louder
    for (i, &m) in run_up.iter().enumerate() { n.push((t + i as f64 * s, m, 75, s * 1.5)); }
    lh!(t, 37u8, 53u8, 56u8, 55u8); t += dh;

    n.push((t,        82, 78, q * 0.9));
    n.push((t + q,    80, 75, q * 0.9));
    n.push((t + h(q), 78, 72, q * 0.9));
    lh!(t, 37u8, 53u8, 56u8, 53u8); t += dh;

    n.push((t,              77, 70, e));
    n.push((t + e,          75, 68, e));
    n.push((t + q,          73, 65, q));
    n.push((t + h(q),       75, 68, e));
    n.push((t + h(q) + e,   77, 70, e));
    lh!(t, 37u8, 53u8, 56u8, 53u8); t += dh;

    n.push((t,        78, 72, q));
    n.push((t + q,    80, 75, q));
    n.push((t + h(q), 82, 78, q));
    lh!(t, 37u8, 53u8, 56u8, 53u8); t += dh;

    // Bar 13: Db5 climax chord
    n.push((t, 73, 80, h(q)));
    n.push((t, 77, 75, h(q)));
    n.push((t, 80, 72, h(q)));
    n.push((t + h(q), 73, 60, q));
    lh!(t, 37u8, 53u8, 56u8, 58u8); t += dh;

    // ═══════════════════════════════════════════════
    // B SECTION — bars 14-21 (lyrical, cantabile)
    // ═══════════════════════════════════════════════

    // Bar 14: Gb5 → F5
    n.push((t,        78, 68, h(q)));
    n.push((t + h(q), 77, 65, q));
    lh!(t, 44u8, 56u8, 60u8, 50u8); t += dh;

    // Bar 15: Eb5 → Db5
    n.push((t,        75, 65, h(q)));
    n.push((t + h(q), 73, 62, q));
    lh!(t, 37u8, 53u8, 56u8, 48u8); t += dh;

    // Bar 16: C5 Bb4 Ab4 stepwise
    n.push((t,        72, 62, q));
    n.push((t + q,    70, 60, q));
    n.push((t + h(q), 68, 58, q));
    lh!(t, 44u8, 56u8, 60u8, 48u8); t += dh;

    // Bar 17: Ab4 hold
    n.push((t, 68, 60, dh));
    lh!(t, 44u8, 56u8, 60u8, 50u8); t += dh;

    // Bar 18: Ab5 → Gb5 (upper register answer)
    n.push((t,        80, 68, h(q)));
    n.push((t + h(q), 78, 65, q));
    lh!(t, 44u8, 56u8, 60u8, 50u8); t += dh;

    // Bar 19: Eb5 Db5 C5
    n.push((t,        75, 65, q));
    n.push((t + q,    73, 62, q));
    n.push((t + h(q), 72, 60, q));
    lh!(t, 37u8, 53u8, 56u8, 48u8); t += dh;

    // Bar 20: Bb4 → Ab4
    n.push((t,        70, 62, h(q)));
    n.push((t + h(q), 68, 58, q));
    lh!(t, 44u8, 56u8, 60u8, 48u8); t += dh;

    // Bar 21: Db5 resolve
    n.push((t, 73, 65, dh));
    lh!(t, 37u8, 53u8, 56u8, 52u8); t += dh;

    // ═══════════════════════════════════════════════
    // A SECTION REPRISE — bars 22-33 (forte, bravura)
    // ═══════════════════════════════════════════════

    for (i, &m) in run_up.iter().enumerate() { n.push((t + i as f64 * s, m, 80, s * 1.5)); }
    lh!(t, 37u8, 53u8, 56u8, 58u8); t += dh;

    n.push((t,        82, 80, q * 0.9));
    n.push((t + q,    80, 78, q * 0.9));
    n.push((t + h(q), 78, 75, q * 0.9));
    lh!(t, 37u8, 53u8, 56u8, 55u8); t += dh;

    n.push((t,              77, 72, e));
    n.push((t + e,          75, 70, e));
    n.push((t + q,          73, 68, q));
    n.push((t + h(q),       75, 70, e));
    n.push((t + h(q) + e,   77, 72, e));
    lh!(t, 37u8, 53u8, 56u8, 55u8); t += dh;

    n.push((t,        78, 75, q));
    n.push((t + q,    80, 78, q));
    n.push((t + h(q), 82, 80, q));
    lh!(t, 37u8, 53u8, 56u8, 55u8); t += dh;

    n.push((t,        84, 82, h(q)));
    n.push((t + h(q), 85, 80, q));
    lh!(t, 37u8, 53u8, 56u8, 58u8); t += dh;

    n.push((t,        82, 75, q * 0.9));
    n.push((t + q,    80, 72, q * 0.9));
    n.push((t + h(q), 78, 70, q * 0.9));
    lh!(t, 37u8, 53u8, 56u8, 55u8); t += dh;

    n.push((t,              77, 68, e));
    n.push((t + e,          75, 65, e));
    n.push((t + q,          73, 62, e));
    n.push((t + q + e,      75, 65, e));
    n.push((t + h(q),       73, 62, e));
    n.push((t + h(q) + e,   70, 58, e));
    lh!(t, 37u8, 53u8, 56u8, 55u8); t += dh;

    n.push((t, 68, 62, dh));
    lh!(t, 44u8, 56u8, 60u8, 52u8); t += dh;

    // Final run — bravura!
    for (i, &m) in run_up.iter().enumerate() { n.push((t + i as f64 * s, m, 88, s * 1.5)); }
    lh!(t, 37u8, 53u8, 56u8, 65u8); t += dh;

    n.push((t,        82, 88, q * 0.9));
    n.push((t + q,    80, 85, q * 0.9));
    n.push((t + h(q), 78, 82, q * 0.9));
    lh!(t, 37u8, 53u8, 56u8, 62u8); t += dh;

    // Descending cascade to final chord
    n.push((t,        73, 82, q));
    n.push((t + q,    61, 75, q));
    n.push((t + h(q), 49, 68, q));
    lh!(t, 37u8, 53u8, 56u8, 62u8); t += dh;

    // Final Db major chord — full voicing
    for &m in &[37u8, 49, 53, 56, 61, 65, 68, 73] {
        n.push((t, m, 75, dh));
    }

    // ──────────────────────────────────────────────
    let tail = 4.0;
    let last_end = n.iter().map(|(t, _, _, d)| t + d).fold(0.0_f64, f64::max);
    let total_samples = ((last_end + tail) * sr) as usize;

    println!("Rendering 小狗圓舞曲 ({:.1}s)...", total_samples as f64 / sr);

    let mut events: Vec<(usize, bool, u8, u8)> = Vec::new();
    for &(time, midi, vel, dur) in &n {
        events.push(((time * sr) as usize, true,  midi, vel));
        events.push((((time + dur) * sr) as usize, false, midi, 0));
    }
    events.sort_by_key(|ev| (ev.0, !ev.1));

    let mut buffer = vec![0.0f64; total_samples];
    let mut ei = 0;
    for i in 0..total_samples {
        while ei < events.len() && events[ei].0 <= i {
            let (_, is_on, midi, vel) = events[ei];
            if is_on { piano.note_on(midi, vel); } else { piano.note_off(midi); }
            ei += 1;
        }
        buffer[i] = piano.process_one();
    }

    let peak = buffer.iter().map(|s| s.abs()).fold(0.0_f64, f64::max);
    if peak > 1e-10 {
        for s in &mut buffer { *s *= 0.95 / peak; }
    }

    let path = format!("{output_dir}/minute_waltz.wav");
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
