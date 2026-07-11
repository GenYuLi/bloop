//! Analyze a single-note WAV into a NoteAnalysis JSON (M2.2).
//!
//! Usage: analyze_wav <in.wav> <midi> <velocity> <out.json>

use std::path::Path;
use std::process::ExitCode;

use phys_measure::partials::analyze_note;
use phys_measure::wavio::read_wav_mono_f64;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let [_, wav, midi, velocity, out] = &args[..] else {
        eprintln!("usage: analyze_wav <in.wav> <midi> <velocity> <out.json>");
        return ExitCode::FAILURE;
    };

    let run = || -> Result<(), Box<dyn std::error::Error>> {
        let (signal, sample_rate) = read_wav_mono_f64(Path::new(wav))?;
        let analysis = analyze_note(&signal, sample_rate, midi.parse()?, velocity.parse()?)?;
        std::fs::write(out, serde_json::to_string_pretty(&analysis)?)?;
        println!(
            "{out}: f0={:.2} Hz, B={:.6}, {} partials",
            analysis.f0_hz,
            analysis.b_coefficient,
            analysis.partials.len()
        );
        Ok(())
    };

    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("analyze_wav {wav}: {e}");
            ExitCode::FAILURE
        }
    }
}
