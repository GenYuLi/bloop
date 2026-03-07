use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};

use crate::sequencer::player::create_instrument;
use crate::sequencer::track::InstrumentType;
use crate::synth::params::default_params;
use crate::tui::app::{App, AppMode, TransportState};

/// Process a key event and update the app state.
pub fn handle_key(app: &mut App, key: KeyEvent) {
    // Global keys
    match key.code {
        KeyCode::Char('q') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.should_quit = true;
            return;
        }
        KeyCode::Char('q') => {
            app.should_quit = true;
            return;
        }
        _ => {}
    }

    // Help toggle
    if key.code == KeyCode::Char('?') {
        if app.mode == AppMode::Help {
            app.mode = app.prev_mode;
            app.status_message = String::new();
        } else {
            app.prev_mode = app.mode;
            app.mode = AppMode::Help;
            app.status_message = "Help — press Esc or ? to close".to_string();
        }
        return;
    }

    // Esc in Help mode returns to previous
    if app.mode == AppMode::Help {
        if key.code == KeyCode::Esc {
            app.mode = app.prev_mode;
            app.status_message = String::new();
        }
        return;
    }

    // Mode switching
    match key.code {
        KeyCode::Char('1') => {
            app.mode = AppMode::Timeline;
            app.status_message = "Timeline view".to_string();
            return;
        }
        KeyCode::Char('2') => {
            app.mode = AppMode::PianoRoll;
            app.status_message = "Piano Roll view".to_string();
            return;
        }
        KeyCode::Char('3') => {
            app.mode = AppMode::Mixer;
            app.status_message = "Mixer view".to_string();
            return;
        }
        KeyCode::Char('4') => {
            app.mode = AppMode::InstrumentPanel;
            app.selected_param = 0;
            app.status_message = "Instrument Panel — j/k:select h/l:adjust p:preview".to_string();
            return;
        }
        KeyCode::Char('5') => {
            app.mode = AppMode::GraphView;
            app.status_message = "Graph View — shows DSP graph for current track".to_string();
            return;
        }
        _ => {}
    }

    // Transport controls
    match key.code {
        KeyCode::Char(' ') => {
            app.toggle_play();
            let state = match app.transport {
                TransportState::Playing => "Playing",
                TransportState::Paused => "Paused",
                TransportState::Stopped => "Stopped",
            };
            app.status_message = format!("Transport: {}", state);
            return;
        }
        KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            // In InstrumentPanel mode, Ctrl+S saves preset instead of stopping
            if app.mode == AppMode::InstrumentPanel {
                // Fall through to mode-specific handler
            } else {
                app.stop();
                app.status_message = "Stopped".to_string();
                return;
            }
        }
        _ => {}
    }

    // Mode-specific keys
    match app.mode {
        AppMode::Timeline => handle_timeline_keys(app, key),
        AppMode::PianoRoll => handle_piano_roll_keys(app, key),
        AppMode::Mixer => handle_mixer_keys(app, key),
        AppMode::InstrumentPanel => handle_instrument_panel_keys(app, key),
        AppMode::GraphView => handle_graph_view_keys(app, key),
        AppMode::Help => {} // handled above
    }
}

fn handle_graph_view_keys(app: &mut App, key: KeyEvent) {
    let node_count = graph_node_count(app);

    if app.graph_expanded {
        // Expanded mode: navigate params within selected node
        let param_count = graph_param_count(app);
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                if param_count > 0 {
                    app.graph_param_idx = (app.graph_param_idx + 1) % param_count;
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if param_count > 0 {
                    app.graph_param_idx = if app.graph_param_idx == 0 {
                        param_count - 1
                    } else {
                        app.graph_param_idx - 1
                    };
                }
            }
            KeyCode::Enter | KeyCode::Esc => {
                app.graph_expanded = false;
                app.graph_param_idx = 0;
            }
            KeyCode::Tab => {
                app.graph_expanded = false;
                app.next_track();
                app.graph_selected_node = 0;
            }
            KeyCode::BackTab => {
                app.graph_expanded = false;
                app.prev_track();
                app.graph_selected_node = 0;
            }
            _ => {}
        }
    } else {
        // Normal mode: navigate nodes
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                if node_count > 0 {
                    app.graph_selected_node = (app.graph_selected_node + 1) % node_count;
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if node_count > 0 {
                    app.graph_selected_node = if app.graph_selected_node == 0 {
                        node_count - 1
                    } else {
                        app.graph_selected_node - 1
                    };
                }
            }
            KeyCode::Enter => {
                // Only expand for Graph instruments with params
                if graph_param_count(app) > 0 {
                    app.graph_expanded = true;
                    app.graph_param_idx = 0;
                }
            }
            KeyCode::Tab => {
                app.next_track();
                app.graph_selected_node = 0;
            }
            KeyCode::BackTab => {
                app.prev_track();
                app.graph_selected_node = 0;
            }
            _ => {}
        }
    }
}

/// Get the number of navigable nodes for the current track's graph view.
fn graph_node_count(app: &App) -> usize {
    let track = match app.current_track() {
        Some(t) => t,
        None => return 0,
    };
    match &track.instrument {
        InstrumentType::Graph(def) => def.node_defs.len(),
        other => {
            // Count stages in built-in signal chain
            builtin_node_count(other)
        }
    }
}

/// Get the param count for the selected node (Graph instruments only).
fn graph_param_count(app: &App) -> usize {
    let track = match app.current_track() {
        Some(t) => t,
        None => return 0,
    };
    match &track.instrument {
        InstrumentType::Graph(def) => def
            .node_defs
            .get(app.graph_selected_node)
            .map(|n| n.params.len())
            .unwrap_or(0),
        _ => 0,
    }
}

/// Count stages in a built-in signal chain (mirrors graph_view.rs definitions).
fn builtin_node_count(inst: &InstrumentType) -> usize {
    match inst {
        InstrumentType::AcousticGuitar => 6,
        InstrumentType::ElectricGuitar => 7,
        InstrumentType::Piano => 5,
        InstrumentType::BassGuitar => 5,
        InstrumentType::SynthPad => 7,
        InstrumentType::SynthLead => 6,
        InstrumentType::SynthBass => 5,
        InstrumentType::SynthChip => 4,
        InstrumentType::Drums => 5,
        InstrumentType::Violin => 4,
        InstrumentType::WaterDrop => 4,
        InstrumentType::Guitar => 3,
        _ => 0,
    }
}

fn handle_timeline_keys(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('j') | KeyCode::Down => app.next_track(),
        KeyCode::Char('k') | KeyCode::Up => app.prev_track(),
        KeyCode::Char('l') | KeyCode::Right => {
            app.cursor_beat += 0.5;
        }
        KeyCode::Char('h') | KeyCode::Left => {
            app.cursor_beat = (app.cursor_beat - 0.5).max(0.0);
        }
        KeyCode::Home => app.cursor_beat = 0.0,
        _ => {}
    }
}

fn handle_piano_roll_keys(app: &mut App, key: KeyEvent) {
    match key.code {
        // Navigation
        KeyCode::Char('j') | KeyCode::Down => {
            app.cursor_note = app.cursor_note.saturating_sub(1);
        }
        KeyCode::Char('k') | KeyCode::Up => {
            app.cursor_note = (app.cursor_note + 1).min(127);
        }
        KeyCode::Char('l') | KeyCode::Right => {
            app.cursor_beat += 0.5;
        }
        KeyCode::Char('h') | KeyCode::Left => {
            app.cursor_beat = (app.cursor_beat - 0.5).max(0.0);
        }
        // Add note at cursor
        KeyCode::Char('n') | KeyCode::Enter => {
            app.add_note();
        }
        // Delete selected note
        KeyCode::Char('x') | KeyCode::Delete => {
            app.delete_selected_note();
        }
        _ => {}
    }
}

fn handle_mixer_keys(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('l') | KeyCode::Right => app.next_track(),
        KeyCode::Char('h') | KeyCode::Left => app.prev_track(),
        // Volume up/down
        KeyCode::Char('k') | KeyCode::Up => {
            if let Some(track) = app.current_track_mut() {
                track.volume = (track.volume + 0.05).min(1.0);
            }
        }
        KeyCode::Char('j') | KeyCode::Down => {
            if let Some(track) = app.current_track_mut() {
                track.volume = (track.volume - 0.05).max(0.0);
            }
        }
        _ => {}
    }
}

fn handle_instrument_panel_keys(app: &mut App, key: KeyEvent) {
    let param_count = app
        .current_track()
        .map(|t| {
            let descs = default_params(&t.instrument);
            descs.len()
        })
        .unwrap_or(0);

    match key.code {
        // Navigate parameters
        KeyCode::Char('j') | KeyCode::Down => {
            if param_count > 0 {
                app.selected_param = (app.selected_param + 1) % param_count;
            }
        }
        KeyCode::Char('k') | KeyCode::Up => {
            if param_count > 0 {
                app.selected_param = if app.selected_param == 0 {
                    param_count - 1
                } else {
                    app.selected_param - 1
                };
            }
        }
        // Adjust value (small step)
        KeyCode::Char('l') | KeyCode::Right => {
            adjust_selected_param(app, 1.0);
        }
        KeyCode::Char('h') | KeyCode::Left => {
            adjust_selected_param(app, -1.0);
        }
        // Adjust value (large step = 10x)
        KeyCode::Char('L') => {
            adjust_selected_param(app, 10.0);
        }
        KeyCode::Char('H') => {
            adjust_selected_param(app, -10.0);
        }
        // Reset to default
        KeyCode::Char('r') => {
            reset_selected_param(app);
        }
        // Preview sound
        KeyCode::Char('p') => {
            trigger_preview(app);
        }
        // Switch track
        KeyCode::Tab => {
            app.next_track();
            app.selected_param = 0;
        }
        KeyCode::BackTab => {
            app.prev_track();
            app.selected_param = 0;
        }
        // Save preset
        KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            save_preset(app);
        }
        _ => {}
    }
}

/// Adjust the currently selected parameter by `direction * step`.
fn adjust_selected_param(app: &mut App, multiplier: f32) {
    let (param_id, step, min, max) = {
        let track = match app.current_track() {
            Some(t) => t,
            None => return,
        };
        let descs = default_params(&track.instrument);
        if app.selected_param >= descs.len() {
            return;
        }
        let d = &descs[app.selected_param];
        (d.id.to_string(), d.step, d.min, d.max)
    };

    let track = match app.current_track_mut() {
        Some(t) => t,
        None => return,
    };

    let current = track
        .instrument_params
        .get(&param_id)
        .copied()
        .unwrap_or_else(|| {
            let descs = default_params(&track.instrument);
            descs
                .iter()
                .find(|d| d.id == param_id)
                .map(|d| d.default)
                .unwrap_or(0.0)
        });

    let new_val = (current + step * multiplier).clamp(min, max);
    track
        .instrument_params
        .insert(param_id.clone(), new_val);
    app.status_message = format!("{}: {:.4}", param_id, new_val);
}

/// Reset the selected parameter to its default value.
fn reset_selected_param(app: &mut App) {
    let (param_id, default) = {
        let track = match app.current_track() {
            Some(t) => t,
            None => return,
        };
        let descs = default_params(&track.instrument);
        if app.selected_param >= descs.len() {
            return;
        }
        let d = &descs[app.selected_param];
        (d.id.to_string(), d.default)
    };

    if let Some(track) = app.current_track_mut() {
        track.instrument_params.remove(&param_id);
        app.status_message = format!("{}: reset to {:.4}", param_id, default);
    }
}

/// Trigger a preview note using the current track's instrument + params.
fn trigger_preview(app: &mut App) {
    let track = match app.current_track() {
        Some(t) => t,
        None => return,
    };

    let sample_rate = 44100.0;
    let (mut inst, _) = create_instrument(&track.instrument, sample_rate);

    // Apply current params
    for (id, val) in &track.instrument_params {
        let _ = inst.set_param(id, *val);
    }

    // Render 3 seconds of C4
    let note = 60u8;
    inst.note_on(note, 0.8);
    let num_samples = (3.0 * sample_rate) as usize;
    let mut buffer = Vec::with_capacity(num_samples);
    for i in 0..num_samples {
        if i == sample_rate as usize {
            inst.note_off(note);
        }
        buffer.push(inst.process());
    }

    // Send to audio thread if channel available
    if let Some(ref tx) = app.preview_tx {
        let _ = tx.send(buffer);
        app.status_message = "Playing preview...".to_string();
    } else {
        app.status_message = "Preview: no audio output available".to_string();
    }
}

/// Save current instrument params as a preset TOML file.
fn save_preset(app: &mut App) {
    let track = match app.current_track() {
        Some(t) => t,
        None => return,
    };

    if track.instrument_params.is_empty() {
        app.status_message = "No params to save".to_string();
        return;
    }

    let sanitize = |s: &str| -> String {
        s.chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect()
    };
    let inst_name = sanitize(&format!("{:?}", track.instrument).to_lowercase());
    let track_name = sanitize(&track.name);
    let filename = format!("preset_{}_{}.toml", track_name, inst_name);
    let content = crate::dsl::preset::generate_preset_toml(
        &track.name,
        &inst_name,
        &track.instrument_params,
    );

    match std::fs::write(&filename, &content) {
        Ok(()) => app.status_message = format!("Saved preset: {}", filename),
        Err(e) => app.status_message = format!("Save failed: {}", e),
    }
}

/// Poll for keyboard events with a timeout.
pub fn poll_event(timeout_ms: u64) -> Option<KeyEvent> {
    if event::poll(std::time::Duration::from_millis(timeout_ms)).ok()? {
        if let Event::Key(key) = event::read().ok()? {
            return Some(key);
        }
    }
    None
}
