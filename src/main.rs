use std::io;

use bloop::analysis::{calculus, compare, convolution, spectrum};
use bloop::audio::engine::{AudioEngine, DEFAULT_SAMPLE_RATE};
use bloop::audio::import;
use bloop::audio::wav;
use bloop::audio::mp3;
use bloop::dsl::config;
use bloop::dsl::parser;
use bloop::sequencer::event::NoteEvent;
use bloop::sequencer::note::note_name_to_midi;
use bloop::sequencer::player::Player;
use bloop::sequencer::song::Song;
use bloop::sequencer::track::{InstrumentType, Track};
use bloop::synth::drums;
use bloop::tui::app::App;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 2 {
        // No arguments: launch TUI
        return run_tui(None);
    }

    match args[1].as_str() {
        "play" => {
            if args.len() < 3 {
                // Play a built-in demo
                play_demo()?;
            } else {
                let filename = &args[2];
                // Check for instrument test mode: "play guitar C4"
                if let Some(instrument) = InstrumentType::from_str(filename) {
                    let note_str = args.get(3).map(|s| s.as_str()).unwrap_or("C4");
                    play_instrument_test(instrument, note_str)?;
                } else {
                    play_file(filename)?;
                }
            }
        }
        "export" => {
            if args.len() < 3 {
                eprintln!("Usage: bloop export <file.bloop|file.toml> [-o output.wav|output.mp3]");
                std::process::exit(1);
            }
            let input_file = &args[2];
            let output_file = if args.len() >= 5 && args[3] == "-o" {
                args[4].clone()
            } else {
                "output.wav".to_string()
            };
            export_file(input_file, &output_file)?;
        }
        "import" => {
            if args.len() < 3 {
                eprintln!("Usage: bloop import <file.wav|file.mp3|file.flac>");
                std::process::exit(1);
            }
            import_audio(&args[2])?;
        }
        "analyze" => {
            if args.len() < 4 {
                eprintln!("Usage: bloop analyze <file.wav|mp3|flac> <fft|pitch|rms|diff|integrate|convolve>");
                std::process::exit(1);
            }
            analyze_audio(&args[2], &args[3], args.get(4).map(|s| s.as_str()))?;
        }
        "demo" => {
            play_demo()?;
        }
        "help" | "--help" | "-h" => {
            print_help();
        }
        _ => {
            // Try to load as a file
            if std::path::Path::new(&args[1]).exists() {
                play_file(&args[1])?;
            } else {
                eprintln!("Unknown command: '{}'", args[1]);
                print_help();
                std::process::exit(1);
            }
        }
    }

    Ok(())
}

fn print_help() {
    println!("Bloop Music Synthesizer");
    println!();
    println!("USAGE:");
    println!("  bloop                              Launch TUI editor");
    println!("  bloop play <file.bloop|file.toml>  Play a song file");
    println!("  bloop play guitar C4               Test an instrument");
    println!("  bloop play drums                   Test drums");
    println!("  bloop export <file> [-o out.wav]    Export to WAV/MP3");
    println!("  bloop import <file.wav|mp3|flac>   Import & preview audio");
    println!("  bloop analyze <file> <mode>        Analyze audio file");
    println!("  bloop demo                         Play built-in demo");
    println!();
    println!("INSTRUMENTS:");
    println!("  guitar, piano, drums, water, rain");
    println!("  wind, leaf, grass, leaves, tree, banyan");
    println!("  synth/lead, bass, pad, chiptune");
    println!("  eguitar, violin/strings");
    println!();
    println!("ANALYSIS MODES:");
    println!("  fft         Frequency spectrum (exports CSV)");
    println!("  pitch       Estimate fundamental frequency");
    println!("  rms         RMS loudness envelope");
    println!("  diff        Differentiate signal (exports WAV)");
    println!("  integrate   Integrate signal (exports WAV)");
    println!("  convolve    Apply reverb IR convolution (exports WAV)");
    println!();
    println!("TUI KEYS:");
    println!("  1-4       Switch views (Timeline/PianoRoll/Mixer/Instrument)");
    println!("  hjkl      Navigate (vim-style)");
    println!("  Space     Play/Pause");
    println!("  n/Enter   Add note (piano roll)");
    println!("  x/Del     Delete note");
    println!("  q         Quit");
}

/// Play an instrument test sound and export to WAV.
fn play_instrument_test(
    instrument_type: InstrumentType,
    note_str: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let sr = DEFAULT_SAMPLE_RATE as f32;
    if matches!(instrument_type, InstrumentType::Sampler(_) | InstrumentType::AudioFile(_)) {
        eprintln!("Use 'bloop play <file>' for audio files");
        return Ok(());
    }
    let (mut inst, _) = bloop::sequencer::player::create_instrument(&instrument_type, sr);

    let note = note_name_to_midi(note_str).unwrap_or(60);
    println!("Playing {} note {} (MIDI {})...", inst.name(), note_str, note);

    inst.note_on(note, 0.8);

    let duration_sec = 3.0;
    let num_samples = (duration_sec * sr) as usize;
    let mut buffer = Vec::with_capacity(num_samples);

    // For drums, trigger a pattern instead of a single note
    if matches!(instrument_type, InstrumentType::Drums) {
        let beat_samples = (sr * 60.0 / 120.0) as usize; // 120 BPM
        for i in 0..num_samples {
            if i % beat_samples == 0 {
                inst.note_on(drums::KICK_NOTE, 0.9);
            }
            if i % beat_samples == beat_samples / 2 {
                inst.note_on(drums::SNARE_NOTE, 0.8);
            }
            if i % (beat_samples / 2) == 0 {
                inst.note_on(drums::HIHAT_CLOSED_NOTE, 0.7);
            }
            buffer.push(inst.process());
        }
    } else {
        for i in 0..num_samples {
            // Release after 1 second
            if i == sr as usize {
                inst.note_off(note);
            }
            buffer.push(inst.process());
        }
    }

    let filename = format!("test_{}.wav", inst.name().to_lowercase().replace(' ', "_"));
    wav::write_wav_mono(&filename, &buffer, DEFAULT_SAMPLE_RATE)?;
    println!("Exported to {}", filename);

    // Try real-time playback
    match try_realtime_playback(&buffer) {
        Ok(()) => {}
        Err(e) => println!("(No real-time playback: {})", e),
    }

    Ok(())
}

/// Import an audio file (WAV/MP3/FLAC) and preview it.
fn import_audio(filename: &str) -> Result<(), Box<dyn std::error::Error>> {
    println!("Importing '{}'...", filename);
    let audio_data = import::load_audio_file(filename)
        .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;

    println!(
        "  Format: {}ch, {}Hz, {:.1}s ({} samples)",
        audio_data.channels,
        audio_data.sample_rate,
        audio_data.duration_seconds(),
        audio_data.samples.len()
    );

    // Resample to engine rate if needed
    let resampled = audio_data.resample(DEFAULT_SAMPLE_RATE);
    println!(
        "  Resampled to {}Hz ({} samples)",
        DEFAULT_SAMPLE_RATE,
        resampled.samples.len()
    );

    // Try playback
    match try_realtime_playback(&resampled.samples) {
        Ok(()) => {}
        Err(e) => println!("(No real-time playback: {})", e),
    }

    println!("Import complete. Use in .bloop files:");
    println!("  track imported audiofile {{");
    println!("    file \"{}\"", filename);
    println!("  }}");

    Ok(())
}

/// Analyze an audio file with various DSP operations.
fn analyze_audio(
    filename: &str,
    mode: &str,
    extra: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let audio_data = import::load_audio_file(filename)
        .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
    let sr = audio_data.sample_rate as f32;
    let samples = &audio_data.samples;

    println!(
        "Analyzing '{}' ({:.1}s, {}Hz, {} samples)",
        filename,
        audio_data.duration_seconds(),
        audio_data.sample_rate,
        samples.len()
    );

    match mode {
        "fft" => {
            let fft_size = extra
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(4096);
            let result = spectrum::fft(samples, sr, fft_size);
            let (peak_freq, peak_mag) = result.peak();
            // Also find peak ignoring DC bin
            let non_dc_peak = result.magnitudes.iter().enumerate()
                .skip(1)
                .max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap())
                .map(|(i, &m)| (result.frequencies[i], m))
                .unwrap_or((0.0, 0.0));
            println!("FFT ({} bins, {:.1} Hz resolution):", fft_size, sr / fft_size as f32);
            println!("  Peak (all): {:.1} Hz ({:.4})", peak_freq, peak_mag);
            println!("  Peak (>0Hz): {:.1} Hz ({:.4})", non_dc_peak.0, non_dc_peak.1);

            // Export to CSV
            let csv_name = format!(
                "{}_fft.csv",
                filename.rsplit_once('.').map(|(b, _)| b).unwrap_or(filename)
            );
            std::fs::write(&csv_name, result.to_csv())?;
            println!("  Exported spectrum to {}", csv_name);
        }
        "pitch" => {
            // Use a window of ~50ms for pitch estimation
            let window = (sr * 0.05) as usize;
            let chunk = if samples.len() > window {
                &samples[..window.min(samples.len())]
            } else {
                samples
            };
            let (freq, confidence) = spectrum::estimate_pitch(chunk, sr);
            println!("Pitch estimation:");
            println!("  Frequency: {:.1} Hz", freq);
            println!("  Confidence: {:.1}%", confidence * 100.0);
            // Convert to note name
            if freq > 20.0 && freq < 20000.0 {
                let midi = 69.0 + 12.0 * (freq / 440.0).log2();
                let note_names = [
                    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
                ];
                let note_idx = (midi.round() as usize) % 12;
                let octave = (midi.round() as i32) / 12 - 1;
                println!("  Note: ~{}{} (MIDI {:.0})", note_names[note_idx], octave, midi);
            }
        }
        "rms" => {
            let window = extra
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(4410); // ~100ms at 44100Hz
            let envelope = calculus::rms_envelope(samples, window);
            let peak_rms = envelope.iter().cloned().fold(0.0f32, f32::max);
            let avg_rms: f32 = envelope.iter().sum::<f32>() / envelope.len() as f32;
            println!("RMS analysis (window: {} samples / {:.0}ms):", window, window as f32 / sr * 1000.0);
            println!("  Peak RMS: {:.4} ({:.1} dB)", peak_rms, 20.0 * peak_rms.max(1e-10).log10());
            println!("  Average RMS: {:.4} ({:.1} dB)", avg_rms, 20.0 * avg_rms.max(1e-10).log10());

            // Export RMS envelope as WAV for visualization
            let rms_name = format!(
                "{}_rms.wav",
                filename.rsplit_once('.').map(|(b, _)| b).unwrap_or(filename)
            );
            wav::write_wav_mono(&rms_name, &envelope, audio_data.sample_rate)?;
            println!("  Exported RMS envelope to {}", rms_name);
        }
        "diff" => {
            let result = calculus::differentiate(samples, sr);
            // Normalize to prevent clipping
            let max = result.iter().map(|s| s.abs()).fold(0.0f32, f32::max).max(1e-10);
            let normalized: Vec<f32> = result.iter().map(|s| s / max).collect();

            let out_name = format!(
                "{}_diff.wav",
                filename.rsplit_once('.').map(|(b, _)| b).unwrap_or(filename)
            );
            wav::write_wav_mono(&out_name, &normalized, audio_data.sample_rate)?;
            println!("Differentiated signal exported to {}", out_name);
        }
        "integrate" => {
            let result = calculus::integrate(samples, sr);
            let max = result.iter().map(|s| s.abs()).fold(0.0f32, f32::max).max(1e-10);
            let normalized: Vec<f32> = result.iter().map(|s| s / max).collect();

            let out_name = format!(
                "{}_int.wav",
                filename.rsplit_once('.').map(|(b, _)| b).unwrap_or(filename)
            );
            wav::write_wav_mono(&out_name, &normalized, audio_data.sample_rate)?;
            println!("Integrated signal exported to {}", out_name);
        }
        "convolve" => {
            // Generate a reverb IR and apply it
            let decay = extra.and_then(|s| s.parse::<f32>().ok()).unwrap_or(3.0);
            let ir = convolution::generate_reverb_ir(decay, 50.0, 1.5, sr);
            println!("Applying reverb (decay={:.1}, IR={} samples)...", decay, ir.len());
            let result = convolution::convolve(samples, &ir);
            // Normalize
            let max = result.iter().map(|s| s.abs()).fold(0.0f32, f32::max).max(1e-10);
            let normalized: Vec<f32> = result.iter().map(|s| s / max * 0.9).collect();

            let out_name = format!(
                "{}_reverb.wav",
                filename.rsplit_once('.').map(|(b, _)| b).unwrap_or(filename)
            );
            wav::write_wav_mono(&out_name, &normalized, audio_data.sample_rate)?;
            println!("Convolved signal exported to {}", out_name);
        }
        "compare" => {
            let file_b = extra.ok_or("Usage: bloop analyze <file_a> compare <file_b>")?;
            let audio_b = import::load_audio_file(file_b)
                .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
            println!(
                "Comparing with '{}' ({:.1}s, {} samples)\n",
                file_b,
                audio_b.duration_seconds(),
                audio_b.samples.len()
            );
            let result = compare::compare(samples, &audio_b.samples, sr);
            println!("{}", result.report(filename, file_b));
        }
        _ => {
            eprintln!("Unknown analysis mode: '{}'\nAvailable: fft, pitch, rms, diff, integrate, convolve, compare", mode);
            std::process::exit(1);
        }
    }

    Ok(())
}

/// Play a .bloop or .toml file.
fn play_file(filename: &str) -> Result<(), Box<dyn std::error::Error>> {
    let song = load_song(filename)?;
    println!(
        "Playing '{}' ({} tracks, {:.1} BPM, {:.1}s)",
        filename,
        song.tracks.len(),
        song.tempo,
        song.duration_seconds()
    );

    let sr = DEFAULT_SAMPLE_RATE as f32;
    let mut player = Player::new(&song, sr);
    let buffer = player.render_to_buffer(&song);

    let wav_name = filename
        .rsplit_once('.')
        .map(|(base, _)| format!("{}.wav", base))
        .unwrap_or_else(|| "output.wav".to_string());
    wav::write_wav_stereo(&wav_name, &buffer, DEFAULT_SAMPLE_RATE)?;
    println!("Exported to {} (stereo)", wav_name);

    match try_realtime_playback_stereo(&buffer) {
        Ok(()) => {}
        Err(e) => println!("(No real-time playback: {})", e),
    }

    Ok(())
}

/// Export a song file to WAV or MP3.
fn export_file(input: &str, output: &str) -> Result<(), Box<dyn std::error::Error>> {
    let song = load_song(input)?;
    let sr = DEFAULT_SAMPLE_RATE as f32;
    let mut player = Player::new(&song, sr);
    let buffer = player.render_to_buffer(&song);

    if output.ends_with(".mp3") {
        mp3::write_mp3_stereo(output, &buffer, DEFAULT_SAMPLE_RATE)
            .map_err(|e| format!("MP3 export error: {}", e))?;
    } else {
        wav::write_wav_stereo(output, &buffer, DEFAULT_SAMPLE_RATE)?;
    }

    println!("Exported {} ({:.1}s) to {}", input, song.duration_seconds(), output);
    Ok(())
}

/// Load a song from a .bloop or .toml file.
fn load_song(filename: &str) -> Result<Song, Box<dyn std::error::Error>> {
    let content = std::fs::read_to_string(filename)?;
    if filename.ends_with(".toml") {
        config::load_song_from_toml(&content).map_err(|e| e.into())
    } else {
        parser::parse_bloop(&content).map_err(|e| e.into())
    }
}

/// Play the built-in demo song.
fn play_demo() -> Result<(), Box<dyn std::error::Error>> {
    println!("Playing built-in demo...");

    let mut song = Song::new(120.0);

    // Melody track (guitar)
    let mut melody = Track::new("Melody".to_string(), InstrumentType::Guitar);
    let notes = [
        ("C4", 1.0),
        ("E4", 1.0),
        ("G4", 1.0),
        ("C5", 1.0),
        ("B4", 0.5),
        ("G4", 0.5),
        ("E4", 1.0),
        ("C4", 2.0),
    ];
    let mut beat = 0.0;
    for (name, dur) in &notes {
        if let Some(midi) = note_name_to_midi(name) {
            melody.add_note_event(NoteEvent::new(beat, *dur, midi, 0.8));
        }
        beat += dur;
    }
    song.add_track(melody);

    // Drum track
    let mut beat_track = Track::new("Beat".to_string(), InstrumentType::Drums);
    for bar in 0..2 {
        let offset = bar as f32 * 4.0;
        // Kick on 1 and 3
        beat_track.add_note_event(NoteEvent::new(offset, 0.5, drums::KICK_NOTE, 0.9));
        beat_track.add_note_event(NoteEvent::new(offset + 2.0, 0.5, drums::KICK_NOTE, 0.9));
        // Snare on 2 and 4
        beat_track.add_note_event(NoteEvent::new(offset + 1.0, 0.5, drums::SNARE_NOTE, 0.85));
        beat_track.add_note_event(NoteEvent::new(offset + 3.0, 0.5, drums::SNARE_NOTE, 0.85));
        // Hi-hat on every eighth note
        for i in 0..8 {
            beat_track.add_note_event(NoteEvent::new(
                offset + i as f32 * 0.5,
                0.25,
                drums::HIHAT_CLOSED_NOTE,
                0.6,
            ));
        }
    }
    song.add_track(beat_track);

    let sr = DEFAULT_SAMPLE_RATE as f32;
    let mut player = Player::new(&song, sr);
    let buffer = player.render_to_buffer(&song);

    wav::write_wav_stereo("demo.wav", &buffer, DEFAULT_SAMPLE_RATE)?;
    println!("Exported demo.wav ({:.1}s, stereo)", song.duration_seconds());

    match try_realtime_playback_stereo(&buffer) {
        Ok(()) => {}
        Err(e) => println!("(No real-time playback: {})", e),
    }

    Ok(())
}

/// Try to play mono audio through speakers. Fails gracefully if no audio device.
fn try_realtime_playback(buffer: &[f32]) -> Result<(), String> {
    let buf = buffer.to_vec();
    let pos = std::sync::Arc::new(std::sync::Mutex::new(0usize));
    let pos_clone = pos.clone();
    let buf_len = buf.len();

    let _engine = AudioEngine::start(move |data: &mut [f32]| {
        let mut p = pos_clone.lock().unwrap();
        for sample in data.iter_mut() {
            if *p < buf_len {
                *sample = buf[*p];
                *p += 1;
            } else {
                *sample = 0.0;
            }
        }
    })?;

    println!("Playing through speakers...");
    loop {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let p = *pos.lock().unwrap();
        if p >= buf_len {
            break;
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(200));

    Ok(())
}

/// Try to play stereo interleaved audio through speakers.
fn try_realtime_playback_stereo(buffer: &[f32]) -> Result<(), String> {
    let buf = buffer.to_vec();
    let pos = std::sync::Arc::new(std::sync::Mutex::new(0usize));
    let pos_clone = pos.clone();
    let buf_len = buf.len();

    let _engine = AudioEngine::start_stereo(move |data: &mut [f32]| {
        let mut p = pos_clone.lock().unwrap();
        for sample in data.iter_mut() {
            if *p < buf_len {
                *sample = buf[*p];
                *p += 1;
            } else {
                *sample = 0.0;
            }
        }
    })?;

    println!("Playing through speakers (stereo)...");
    loop {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let p = *pos.lock().unwrap();
        if p >= buf_len {
            break;
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(200));

    Ok(())
}

/// Run the TUI editor.
fn run_tui(song: Option<Song>) -> Result<(), Box<dyn std::error::Error>> {
    use crossterm::{
        execute,
        terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    };
    use ratatui::backend::CrosstermBackend;
    use ratatui::layout::{Constraint, Direction, Layout};
    use ratatui::style::{Color, Modifier, Style};
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Block, Borders, Paragraph};
    use ratatui::Terminal;

    use bloop::tui::app::{AppMode, TransportState};
    use bloop::tui::input;
    use bloop::tui::views::graph_view::GraphView;
    use bloop::tui::views::help::HelpView;
    use bloop::tui::views::instrument_panel::InstrumentPanelView;
    use bloop::tui::views::mixer::MixerView;
    use bloop::tui::views::piano_roll::PianoRollView;
    use bloop::tui::views::timeline::TimelineView;

    let mut app = match song {
        Some(s) => App::with_song(s),
        None => App::new(),
    };

    // Set up preview audio channel
    let (preview_tx, preview_rx) = std::sync::mpsc::channel::<Vec<f32>>();
    app.preview_tx = Some(preview_tx);

    // Spawn audio preview thread
    let _preview_engine: Option<bloop::audio::engine::AudioEngine> = {
        let pos = std::sync::Arc::new(std::sync::Mutex::new((Vec::<f32>::new(), 0usize)));
        let pos_clone = pos.clone();

        // Start audio engine for preview playback
        let engine = bloop::audio::engine::AudioEngine::start(move |data: &mut [f32]| {
            let Ok(mut state) = pos_clone.try_lock() else {
                data.fill(0.0);
                return;
            };
            for sample in data.iter_mut() {
                if state.1 < state.0.len() {
                    *sample = state.0[state.1];
                    state.1 += 1;
                } else {
                    *sample = 0.0;
                }
            }
        });

        match engine {
            Ok(eng) => {
                // Spawn thread to receive new preview buffers
                std::thread::spawn(move || {
                    while let Ok(buffer) = preview_rx.recv() {
                        let mut state = pos.lock().unwrap();
                        state.0 = buffer;
                        state.1 = 0;
                    }
                });
                Some(eng)
            }
            Err(_) => {
                // No audio device available — preview will show message
                None
            }
        }
    };

    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    loop {
        terminal.draw(|f| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(1),  // Header
                    Constraint::Min(10),    // Main content
                    Constraint::Length(3),  // Status bar
                ])
                .split(f.area());

            // Header bar
            let mode_str = match app.mode {
                AppMode::Timeline => "[1]Timeline",
                AppMode::PianoRoll => "[2]PianoRoll",
                AppMode::Mixer => "[3]Mixer",
                AppMode::InstrumentPanel => "[4]Instrument",
                AppMode::GraphView => "[5]Graph",
                AppMode::Help => "[?]Help",
            };
            let transport_str = match app.transport {
                TransportState::Playing => "▶ Playing",
                TransportState::Paused => "⏸ Paused",
                TransportState::Stopped => "⏹ Stopped",
            };
            let header = Line::from(vec![
                Span::styled(" BLOOP ", Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw(" "),
                Span::styled(mode_str, Style::default().fg(Color::Yellow)),
                Span::raw("  "),
                Span::styled(transport_str, Style::default().fg(Color::Green)),
                Span::raw(format!("  BPM:{:.0}  Beat:{:.1}", app.song.tempo, app.cursor_beat)),
            ]);
            f.render_widget(Paragraph::new(header), chunks[0]);

            // Main content
            match app.mode {
                AppMode::Timeline => {
                    let main_chunks = Layout::default()
                        .direction(Direction::Vertical)
                        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
                        .split(chunks[1]);
                    f.render_widget(TimelineView::new(&app), main_chunks[0]);
                    f.render_widget(InstrumentPanelView::new(&app), main_chunks[1]);
                }
                AppMode::PianoRoll => {
                    f.render_widget(PianoRollView::new(&app), chunks[1]);
                }
                AppMode::Mixer => {
                    f.render_widget(MixerView::new(&app), chunks[1]);
                }
                AppMode::InstrumentPanel => {
                    f.render_widget(InstrumentPanelView::new(&app), chunks[1]);
                }
                AppMode::GraphView => {
                    f.render_widget(GraphView::new(&app), chunks[1]);
                }
                AppMode::Help => {
                    f.render_widget(HelpView::new(), chunks[1]);
                }
            }

            // Status bar
            let status = Paragraph::new(Line::from(vec![
                Span::styled(&app.status_message, Style::default().fg(Color::White)),
            ]))
            .block(
                Block::default()
                    .borders(Borders::TOP)
                    .border_style(Style::default().fg(Color::DarkGray)),
            );
            f.render_widget(status, chunks[2]);
        })?;

        // Handle input
        if let Some(key) = input::poll_event(50) {
            input::handle_key(&mut app, key);
            if app.should_quit {
                break;
            }
        }
    }

    // Restore terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    Ok(())
}
