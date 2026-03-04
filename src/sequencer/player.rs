use crate::audio::import;
use crate::dsp::eq::GraphicEq;
use crate::dsp::graph::instrument::GraphInstrument;
use crate::sequencer::event::TrackEvent;
use crate::sequencer::song::Song;
use crate::sequencer::track::InstrumentType;
use crate::synth::drums::DrumKit;
use crate::synth::acoustic_guitar::AcousticGuitar;
use crate::synth::instrument::Instrument;
use crate::synth::piano::Piano;
use crate::synth::nature::leaf_drop::LeafDrop;
use crate::synth::nature::vegetation::Vegetation;
use crate::synth::nature::wind::Wind;
use crate::synth::rain::Rain;
use crate::synth::sampler::Sampler;
use crate::synth::bowed_string::BowedStringEnsemble;
use crate::synth::electric_guitar::ElectricGuitar;
use crate::synth::synth_lead::SynthLead;
use crate::synth::water_drop::WaterDrop;

/// Create an instrument instance for the given type. Returns (instrument, optional audio buffer).
/// Used by Player::new() and by TUI preview.
pub fn create_instrument(
    inst_type: &InstrumentType,
    sample_rate: f32,
) -> (Box<dyn Instrument>, Option<Vec<f32>>) {
    let mut audio_buffer = None;
    let inst: Box<dyn Instrument> = match inst_type {
        InstrumentType::Guitar => Box::new(AcousticGuitar::new(sample_rate)),
        InstrumentType::AcousticGuitar => Box::new(AcousticGuitar::new(sample_rate)),
        InstrumentType::Piano => Box::new(Piano::new(sample_rate)),
        InstrumentType::Drums => Box::new(DrumKit::new(sample_rate)),
        InstrumentType::WaterDrop => Box::new(WaterDrop::new(sample_rate)),
        InstrumentType::Rain => Box::new(Rain::new(sample_rate)),
        InstrumentType::Sampler(path) => {
            match import::load_audio_file(path) {
                Ok(audio_data) => {
                    let resampled = audio_data.resample(sample_rate as u32);
                    let mut sampler = Sampler::new(
                        resampled.samples,
                        sample_rate,
                        60,
                    );
                    sampler.set_name(format!("Sampler: {}", path));
                    Box::new(sampler)
                }
                Err(e) => {
                    eprintln!("Warning: Failed to load sample '{}': {}", path, e);
                    Box::new(WaterDrop::new(sample_rate))
                }
            }
        }
        InstrumentType::Wind => Box::new(Wind::new(sample_rate)),
        InstrumentType::LeafDrop => Box::new(LeafDrop::new(sample_rate)),
        InstrumentType::Grass => Box::new(Vegetation::grass(sample_rate)),
        InstrumentType::Leaves => Box::new(Vegetation::leaves(sample_rate)),
        InstrumentType::BigTree => Box::new(Vegetation::big_tree(sample_rate)),
        InstrumentType::Banyan => Box::new(Vegetation::banyan(sample_rate)),
        InstrumentType::SynthLead => Box::new(SynthLead::lead(sample_rate)),
        InstrumentType::SynthBass => Box::new(SynthLead::bass(sample_rate)),
        InstrumentType::SynthPad => Box::new(SynthLead::pad(sample_rate)),
        InstrumentType::SynthChip => Box::new(SynthLead::chiptune(sample_rate)),
        InstrumentType::ElectricGuitar => Box::new(ElectricGuitar::new(sample_rate)),
        InstrumentType::Violin => Box::new(BowedStringEnsemble::new(sample_rate)),
        InstrumentType::AudioFile(path) => {
            match import::load_audio_file(path) {
                Ok(audio_data) => {
                    let resampled = audio_data.resample(sample_rate as u32);
                    audio_buffer = Some(resampled.samples);
                }
                Err(e) => {
                    eprintln!("Warning: Failed to load audio '{}': {}", path, e);
                }
            }
            Box::new(WaterDrop::new(sample_rate))
        }
        InstrumentType::Graph(def) => {
            match GraphInstrument::from_definition(def, sample_rate) {
                Ok(gi) => Box::new(gi),
                Err(e) => {
                    eprintln!("Warning: Failed to build graph instrument '{}': {}", def.name, e);
                    Box::new(WaterDrop::new(sample_rate))
                }
            }
        }
    };
    (inst, audio_buffer)
}

/// Block size for batch audio processing (64 samples = ~1.45ms at 44.1kHz).
pub const BLOCK_SIZE: usize = 64;

/// Plays a Song by advancing through time, triggering instrument events,
/// and mixing all tracks together. Supports per-track and master EQ.
pub struct Player {
    sample_rate: f32,
    instruments: Vec<Box<dyn Instrument>>,
    /// For each track, playback state + optional audio file buffer.
    track_state: Vec<TrackPlayState>,
    /// Per-track graphic EQ
    track_eqs: Vec<GraphicEq>,
    /// Master bus EQ (applied after all tracks are mixed)
    pub master_eq: GraphicEq,
    current_sample: u64,
    total_samples: u64,
    tempo: f32,
    track_volumes: Vec<f32>,
}

struct TrackPlayState {
    instrument_idx: usize,
    event_cursor: usize,
    /// Active notes: (note, off_sample)
    active_notes: Vec<(u8, u64)>,
    /// For AudioFile tracks: the imported audio buffer
    audio_buffer: Option<Vec<f32>>,
    /// Playback offset in samples for audio file tracks
    audio_offset: u64,
    /// Active ParamRamp events being interpolated.
    active_ramps: Vec<TrackEvent>,
}

impl Player {
    /// Create a player for the given song.
    pub fn new(song: &Song, sample_rate: f32) -> Self {
        let mut instruments: Vec<Box<dyn Instrument>> = Vec::new();
        let mut track_state = Vec::new();
        let mut track_volumes = Vec::new();
        let mut track_eqs = Vec::new();

        for track in &song.tracks {
            let (mut inst, audio_buffer) = create_instrument(&track.instrument, sample_rate);

            // Apply per-track instrument parameter overrides (initial values only)
            for (param_id, value) in &track.instrument_params {
                if let Err(e) = inst.set_param(param_id, *value) {
                    eprintln!("Warning: track '{}': {}", track.name, e);
                }
            }

            let inst_idx = instruments.len();
            instruments.push(inst);

            track_state.push(TrackPlayState {
                instrument_idx: inst_idx,
                event_cursor: 0,
                active_notes: Vec::with_capacity(32),
                audio_buffer,
                audio_offset: 0,
                active_ramps: Vec::new(),
            });

            // Set up per-track EQ
            let mut eq = GraphicEq::new(sample_rate);
            if let Some(gains) = &track.eq_gains {
                for (i, &g) in gains.iter().enumerate() {
                    eq.set_band(i, g);
                }
            }
            track_eqs.push(eq);
            track_volumes.push(track.volume);
        }

        // Add a small tail for reverb/decay
        let total_seconds = song.duration_seconds() + 2.0;
        let total_samples = (total_seconds * sample_rate) as u64;

        Player {
            sample_rate,
            instruments,
            track_state,
            track_eqs,
            master_eq: GraphicEq::new(sample_rate),
            current_sample: 0,
            total_samples,
            tempo: song.tempo,
            track_volumes,
        }
    }

    /// Check if playback is finished.
    pub fn is_done(&self) -> bool {
        self.current_sample >= self.total_samples
    }

    /// Get the current playback position in seconds.
    pub fn position_seconds(&self) -> f32 {
        self.current_sample as f32 / self.sample_rate
    }

    /// Generate the next audio sample (mono).
    pub fn next_sample(&mut self, song: &Song) -> f32 {
        if self.is_done() {
            return 0.0;
        }

        let current_beat =
            self.current_sample as f32 / self.sample_rate * self.tempo / 60.0;

        let mut mix = 0.0;

        // Process each track
        for (track_idx, track) in song.tracks.iter().enumerate() {
            let state = &mut self.track_state[track_idx];

            let track_sample = if let Some(ref buf) = state.audio_buffer {
                // AudioFile track: direct playback from buffer
                let idx = state.audio_offset as usize;
                state.audio_offset += 1;
                if idx < buf.len() {
                    buf[idx]
                } else {
                    0.0
                }
            } else {
                // Instrument track: trigger events and process
                while state.event_cursor < track.events.len() {
                    let event = &track.events[state.event_cursor];
                    if event.beat() <= current_beat {
                        dispatch_event(
                            event,
                            &mut self.instruments[state.instrument_idx],
                            self.sample_rate,
                            self.tempo,
                            self.current_sample,
                            &mut state.active_notes,
                            &mut state.active_ramps,
                        );
                        state.event_cursor += 1;
                    } else {
                        break;
                    }
                }

                // Release finished notes
                let current_sample = self.current_sample;
                let inst = &mut self.instruments[state.instrument_idx];
                state.active_notes.retain(|&(note, off_sample)| {
                    if current_sample >= off_sample {
                        inst.note_off(note);
                        false
                    } else {
                        true
                    }
                });

                // Apply active ramps (control-rate parameter interpolation)
                apply_ramps(
                    &state.active_ramps,
                    current_beat,
                    &mut self.instruments[state.instrument_idx],
                );
                state.active_ramps.retain(|r| {
                    if let TrackEvent::ParamRamp { end_beat, .. } = r {
                        current_beat < *end_beat
                    } else {
                        false
                    }
                });

                self.instruments[state.instrument_idx].process()
            };

            // Apply per-track EQ
            let eq_sample = self.track_eqs[track_idx].process(track_sample);

            // Apply track volume
            let volume = self.track_volumes.get(track_idx).copied().unwrap_or(0.8);
            mix += eq_sample * volume;
        }

        self.current_sample += 1;

        // Apply master EQ
        let mastered = self.master_eq.process(mix);

        // Soft clip to prevent harsh distortion
        soft_clip(mastered)
    }

    /// Render a block of audio samples. Events are triggered at block boundaries.
    /// `output` length should be <= BLOCK_SIZE.
    pub fn render_block(&mut self, song: &Song, output: &mut [f32]) {
        let block_len = output.len();
        output.fill(0.0);

        if self.is_done() {
            return;
        }

        let block_end_sample = (self.current_sample + block_len as u64).min(self.total_samples);
        let block_end_beat = block_end_sample as f32 / self.sample_rate * self.tempo / 60.0;
        let block_start_beat = self.current_sample as f32 / self.sample_rate * self.tempo / 60.0;

        let mut track_buf = [0.0f32; BLOCK_SIZE];

        for (track_idx, track) in song.tracks.iter().enumerate() {
            let state = &mut self.track_state[track_idx];

            if let Some(ref buf) = state.audio_buffer {
                // AudioFile track: copy from buffer
                let volume = self.track_volumes.get(track_idx).copied().unwrap_or(0.8);
                for i in 0..block_len {
                    let idx = state.audio_offset as usize + i;
                    if idx < buf.len() {
                        let eq_sample = self.track_eqs[track_idx].process(buf[idx]);
                        output[i] += eq_sample * volume;
                    }
                }
                state.audio_offset += block_len as u64;
            } else {
                // Trigger events in this block window
                while state.event_cursor < track.events.len() {
                    let event = &track.events[state.event_cursor];
                    if event.beat() <= block_end_beat {
                        dispatch_event(
                            event,
                            &mut self.instruments[state.instrument_idx],
                            self.sample_rate,
                            self.tempo,
                            self.current_sample,
                            &mut state.active_notes,
                            &mut state.active_ramps,
                        );
                        state.event_cursor += 1;
                    } else {
                        break;
                    }
                }

                // Release finished notes
                let inst = &mut self.instruments[state.instrument_idx];
                state.active_notes.retain(|&(note, off_sample)| {
                    if block_end_sample >= off_sample {
                        inst.note_off(note);
                        false
                    } else {
                        true
                    }
                });

                // Apply active ramps at control rate (once per block, using block midpoint)
                let mid_beat = (block_start_beat + block_end_beat) * 0.5;
                apply_ramps(
                    &state.active_ramps,
                    mid_beat,
                    &mut self.instruments[state.instrument_idx],
                );
                state.active_ramps.retain(|r| {
                    if let TrackEvent::ParamRamp { end_beat, .. } = r {
                        block_end_beat < *end_beat
                    } else {
                        false
                    }
                });

                // Process block of audio from instrument
                let track_block = &mut track_buf[..block_len];
                self.instruments[state.instrument_idx].process_block(track_block);

                // Apply per-track EQ and volume, mix into output
                let volume = self.track_volumes.get(track_idx).copied().unwrap_or(0.8);
                for i in 0..block_len {
                    let eq_sample = self.track_eqs[track_idx].process(track_block[i]);
                    output[i] += eq_sample * volume;
                }
            }
        }

        // Apply master EQ + soft clip
        for sample in output.iter_mut() {
            *sample = soft_clip(self.master_eq.process(*sample));
        }

        self.current_sample += block_len as u64;
    }

    /// Render the entire song to a buffer using block-based processing.
    pub fn render_to_buffer(&mut self, song: &Song) -> Vec<f32> {
        let mut buffer = Vec::with_capacity(self.total_samples as usize);
        let mut block = [0.0f32; BLOCK_SIZE];

        while !self.is_done() {
            let remaining = (self.total_samples - self.current_sample) as usize;
            let n = remaining.min(BLOCK_SIZE);
            self.render_block(song, &mut block[..n]);
            buffer.extend_from_slice(&block[..n]);
        }
        buffer
    }
}

/// Dispatch a TrackEvent to the instrument, updating note/ramp state.
fn dispatch_event(
    event: &TrackEvent,
    inst: &mut Box<dyn Instrument>,
    sample_rate: f32,
    tempo: f32,
    current_sample: u64,
    active_notes: &mut Vec<(u8, u64)>,
    active_ramps: &mut Vec<TrackEvent>,
) {
    match event {
        TrackEvent::Note(note_event) => {
            inst.note_on(note_event.note, note_event.velocity);

            // Apply expressive modifiers
            if let Some(bend) = note_event.bend_semitones {
                let _ = inst.set_param("pitch_bend", bend);
            }
            if let Some(ref vib) = note_event.vibrato {
                let _ = inst.set_param("vibrato_rate", vib.rate_hz);
                let _ = inst.set_param("vibrato_depth", vib.depth_cents);
            }
            if let Some(target) = note_event.target_note {
                let _ = inst.set_param("slide_target", target as f32);
                let slide_dur = note_event.duration_beats * 60.0 / tempo;
                let _ = inst.set_param("slide_duration", slide_dur);
                // slide_type: 0 = glissando, 1 = portamento
                let slide_val = match note_event.slide_type {
                    Some(crate::sequencer::event::SlideType::Portamento) => 1.0,
                    _ => 0.0,
                };
                let _ = inst.set_param("slide_type", slide_val);
            }

            let off_beat = note_event.beat + note_event.duration_beats;
            let off_sec = off_beat * 60.0 / tempo;
            let off_sample = (off_sec * sample_rate) as u64;
            active_notes.push((note_event.note, off_sample));
        }

        TrackEvent::ParamChange { param, value, .. } => {
            let _ = inst.set_param(param, *value);
        }

        TrackEvent::PitchBend { semitones, .. } => {
            let _ = inst.set_param("pitch_bend", *semitones);
        }

        TrackEvent::ParamRamp { .. } => {
            // Store for per-block interpolation
            active_ramps.push(event.clone());
        }
    }
}

/// Apply active ParamRamp events at the given beat (control-rate, once per block).
fn apply_ramps(
    active_ramps: &[TrackEvent],
    current_beat: f32,
    inst: &mut Box<dyn Instrument>,
) {
    for ramp in active_ramps {
        if let TrackEvent::ParamRamp {
            start_beat,
            end_beat,
            param,
            start_value,
            end_value,
        } = ramp
        {
            let t = ((current_beat - start_beat) / (end_beat - start_beat)).clamp(0.0, 1.0);
            let value = start_value + (end_value - start_value) * t;
            let _ = inst.set_param(param, value);
        }
    }
}

/// Soft clipping using tanh-like function.
fn soft_clip(x: f32) -> f32 {
    if x.abs() < 0.5 {
        x
    } else {
        x.signum() * (1.0 - (-2.0 * (x.abs() - 0.5)).exp()) * 0.5 + x.signum() * 0.5
    }
}
