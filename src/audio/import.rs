use std::fs::File;
use std::path::Path;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Loaded audio data: mono f32 samples normalized to -1.0..1.0
pub struct AudioData {
    /// Mono PCM samples
    pub samples: Vec<f32>,
    /// Original sample rate of the file
    pub sample_rate: u32,
    /// Original number of channels
    pub channels: u32,
}

impl AudioData {
    /// Duration in seconds.
    pub fn duration_seconds(&self) -> f32 {
        self.samples.len() as f32 / self.sample_rate as f32
    }

    /// Resample to a target sample rate using linear interpolation.
    /// Returns a new AudioData at the target rate.
    pub fn resample(&self, target_rate: u32) -> AudioData {
        if target_rate == self.sample_rate {
            return AudioData {
                samples: self.samples.clone(),
                sample_rate: target_rate,
                channels: 1,
            };
        }

        let ratio = self.sample_rate as f64 / target_rate as f64;
        let new_len = (self.samples.len() as f64 / ratio) as usize;
        let mut resampled = Vec::with_capacity(new_len);

        for i in 0..new_len {
            let src_pos = i as f64 * ratio;
            let idx = src_pos.floor() as usize;
            let frac = (src_pos - idx as f64) as f32;

            let s0 = self.samples.get(idx).copied().unwrap_or(0.0);
            let s1 = self.samples.get(idx + 1).copied().unwrap_or(s0);
            resampled.push(s0 * (1.0 - frac) + s1 * frac);
        }

        AudioData {
            samples: resampled,
            sample_rate: target_rate,
            channels: 1,
        }
    }
}

/// Load an audio file (WAV, MP3, FLAC) and decode to mono f32 PCM.
pub fn load_audio_file<P: AsRef<Path>>(path: P) -> Result<AudioData, String> {
    let path = path.as_ref();
    let file = File::open(path).map_err(|e| format!("Cannot open '{}': {}", path.display(), e))?;

    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    // Provide a hint based on file extension
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let format_opts = FormatOptions::default();
    let metadata_opts = MetadataOptions::default();
    let decoder_opts = DecoderOptions::default();

    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &format_opts, &metadata_opts)
        .map_err(|e| format!("Unsupported format '{}': {}", path.display(), e))?;

    let mut format = probed.format;

    // Find the first audio track
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
        .ok_or_else(|| format!("No audio track found in '{}'", path.display()))?;

    let track_id = track.id;
    let sample_rate = track
        .codec_params
        .sample_rate
        .ok_or("Unknown sample rate")?;
    let channels = track
        .codec_params
        .channels
        .map(|c| c.count() as u32)
        .unwrap_or(1);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &decoder_opts)
        .map_err(|e| format!("Unsupported codec: {}", e))?;

    let mut all_samples: Vec<f32> = Vec::new();

    // Decode all packets
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(symphonia::core::errors::Error::IoError(ref e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break; // End of stream
            }
            Err(e) => return Err(format!("Decode error: {}", e)),
        };

        if packet.track_id() != track_id {
            continue;
        }

        let decoded = decoder
            .decode(&packet)
            .map_err(|e| format!("Decode error: {}", e))?;

        let spec = *decoded.spec();
        let num_frames = decoded.capacity();

        let mut sample_buf = SampleBuffer::<f32>::new(num_frames as u64, spec);
        sample_buf.copy_interleaved_ref(decoded);

        let interleaved = sample_buf.samples();

        if channels == 1 {
            all_samples.extend_from_slice(interleaved);
        } else {
            // Mix down to mono: average all channels
            let ch = channels as usize;
            for frame in interleaved.chunks_exact(ch) {
                let mono: f32 = frame.iter().sum::<f32>() / ch as f32;
                all_samples.push(mono);
            }
        }
    }

    if all_samples.is_empty() {
        return Err(format!("No audio data decoded from '{}'", path.display()));
    }

    Ok(AudioData {
        samples: all_samples,
        sample_rate,
        channels,
    })
}
