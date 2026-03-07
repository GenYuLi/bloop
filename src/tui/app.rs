use crate::sequencer::event::{NoteEvent, TrackEvent};
use crate::sequencer::song::Song;
use crate::sequencer::track::{InstrumentType, Track};

/// Application mode / view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AppMode {
    PianoRoll,
    Timeline,
    Mixer,
    InstrumentPanel,
    GraphView,
    Help,
}

/// Transport state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransportState {
    Stopped,
    Playing,
    Paused,
}

/// Main application state.
pub struct App {
    pub song: Song,
    pub mode: AppMode,
    /// Previous mode before entering Help (for returning with Esc).
    pub prev_mode: AppMode,
    pub transport: TransportState,
    pub cursor_beat: f32,
    pub selected_track: usize,
    pub selected_note_idx: Option<usize>,
    pub cursor_note: u8, // MIDI note under cursor in piano roll
    pub should_quit: bool,
    pub status_message: String,
    /// Selected parameter index in InstrumentPanel.
    pub selected_param: usize,
    /// GraphView: selected node index.
    pub graph_selected_node: usize,
    /// GraphView: selected param index within expanded node.
    pub graph_param_idx: usize,
    /// GraphView: whether the selected node's params are expanded.
    pub graph_expanded: bool,
    /// Channel for sending preview audio to the audio thread.
    pub preview_tx: Option<std::sync::mpsc::Sender<Vec<f32>>>,
}

impl App {
    pub fn new() -> Self {
        let mut song = Song::new(120.0);
        // Start with a default empty track
        song.add_track(Track::new("Track 1".to_string(), InstrumentType::Guitar));

        Self {
            song,
            mode: AppMode::Timeline,
            prev_mode: AppMode::Timeline,
            transport: TransportState::Stopped,
            cursor_beat: 0.0,
            selected_track: 0,
            selected_note_idx: None,
            cursor_note: 60, // C4
            should_quit: false,
            status_message: "Welcome to Bloop! Press '?' for help.".to_string(),
            selected_param: 0,
            graph_selected_node: 0,
            graph_param_idx: 0,
            graph_expanded: false,
            preview_tx: None,
        }
    }

    pub fn with_song(song: Song) -> Self {
        Self {
            song,
            mode: AppMode::Timeline,
            prev_mode: AppMode::Timeline,
            transport: TransportState::Stopped,
            cursor_beat: 0.0,
            selected_track: 0,
            selected_note_idx: None,
            cursor_note: 60,
            should_quit: false,
            status_message: String::new(),
            selected_param: 0,
            graph_selected_node: 0,
            graph_param_idx: 0,
            graph_expanded: false,
            preview_tx: None,
        }
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.song.tracks.get(self.selected_track)
    }

    pub fn current_track_mut(&mut self) -> Option<&mut Track> {
        self.song.tracks.get_mut(self.selected_track)
    }

    pub fn toggle_play(&mut self) {
        self.transport = match self.transport {
            TransportState::Stopped => TransportState::Playing,
            TransportState::Playing => TransportState::Paused,
            TransportState::Paused => TransportState::Playing,
        };
    }

    pub fn stop(&mut self) {
        self.transport = TransportState::Stopped;
        self.cursor_beat = 0.0;
    }

    pub fn add_note(&mut self) {
        if let Some(track) = self.song.tracks.get_mut(self.selected_track) {
            track.events.push(TrackEvent::Note(NoteEvent::new(
                self.cursor_beat,
                1.0,
                self.cursor_note,
                0.8,
            )));
            track.sort_events();
            self.status_message = format!("Added note at beat {:.1}", self.cursor_beat);
        }
    }

    pub fn delete_selected_note(&mut self) {
        if let Some(note_idx) = self.selected_note_idx {
            if let Some(track) = self.song.tracks.get_mut(self.selected_track) {
                // Find the nth Note event in the events Vec
                let mut counter = 0usize;
                let mut events_idx = None;
                for (i, event) in track.events.iter().enumerate() {
                    if event.as_note().is_some() {
                        if counter == note_idx {
                            events_idx = Some(i);
                            break;
                        }
                        counter += 1;
                    }
                }
                if let Some(i) = events_idx {
                    track.events.remove(i);
                    self.selected_note_idx = None;
                    self.status_message = "Note deleted".to_string();
                }
            }
        }
    }

    pub fn add_track(&mut self, name: String, instrument: InstrumentType) {
        self.song
            .tracks
            .push(Track::new(name, instrument));
        self.selected_track = self.song.tracks.len() - 1;
    }

    pub fn next_track(&mut self) {
        if !self.song.tracks.is_empty() {
            self.selected_track = (self.selected_track + 1) % self.song.tracks.len();
        }
    }

    pub fn prev_track(&mut self) {
        if !self.song.tracks.is_empty() {
            self.selected_track = if self.selected_track == 0 {
                self.song.tracks.len() - 1
            } else {
                self.selected_track - 1
            };
        }
    }
}
