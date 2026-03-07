use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};

pub const DEFAULT_SAMPLE_RATE: u32 = 44100;

/// A callback-based real-time audio engine using cpal.
pub struct AudioEngine {
    _stream: cpal::Stream,
}

impl AudioEngine {
    /// Start the audio engine with a callback that fills mono samples.
    pub fn start<F>(callback: F) -> Result<Self, String>
    where
        F: FnMut(&mut [f32]) + Send + 'static,
    {
        Self::start_with_channels(1, callback)
    }

    /// Start the audio engine with a callback that fills stereo interleaved samples.
    pub fn start_stereo<F>(callback: F) -> Result<Self, String>
    where
        F: FnMut(&mut [f32]) + Send + 'static,
    {
        Self::start_with_channels(2, callback)
    }

    fn start_with_channels<F>(channels: u16, mut callback: F) -> Result<Self, String>
    where
        F: FnMut(&mut [f32]) + Send + 'static,
    {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "No audio output device found".to_string())?;

        let config = cpal::StreamConfig {
            channels,
            sample_rate: cpal::SampleRate(DEFAULT_SAMPLE_RATE),
            buffer_size: cpal::BufferSize::Default,
        };

        let stream = device
            .build_output_stream(
                &config,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    callback(data);
                },
                |err| {
                    eprintln!("Audio stream error: {}", err);
                },
                None,
            )
            .map_err(|e| format!("Failed to build audio stream: {}", e))?;

        stream
            .play()
            .map_err(|e| format!("Failed to start audio stream: {}", e))?;

        Ok(Self { _stream: stream })
    }

    /// Start the audio engine with a sample generator behind a mutex.
    pub fn start_with_generator<F>(generator: Arc<Mutex<F>>) -> Result<Self, String>
    where
        F: FnMut() -> f32 + Send + 'static,
    {
        Self::start(move |data: &mut [f32]| {
            if let Ok(mut func) = generator.lock() {
                for sample in data.iter_mut() {
                    *sample = func();
                }
            } else {
                data.fill(0.0);
            }
        })
    }
}

/// Render audio offline into a buffer using a sample generator.
pub fn render_offline<F>(mut generator: F, num_samples: usize) -> Vec<f32>
where
    F: FnMut() -> f32,
{
    let mut buffer = Vec::with_capacity(num_samples);
    for _ in 0..num_samples {
        buffer.push(generator());
    }
    buffer
}
