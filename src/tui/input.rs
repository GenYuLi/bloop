use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};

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
            app.status_message = "Instrument Panel".to_string();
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
            app.stop();
            app.status_message = "Stopped".to_string();
            return;
        }
        _ => {}
    }

    // Mode-specific keys
    match app.mode {
        AppMode::Timeline => handle_timeline_keys(app, key),
        AppMode::PianoRoll => handle_piano_roll_keys(app, key),
        AppMode::Mixer => handle_mixer_keys(app, key),
        AppMode::InstrumentPanel => handle_instrument_panel_keys(app, key),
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
    match key.code {
        KeyCode::Char('j') | KeyCode::Down => app.next_track(),
        KeyCode::Char('k') | KeyCode::Up => app.prev_track(),
        _ => {}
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
