use mp3lame_encoder::{Builder, FlushNoGap, InterleavedPcm};
use std::fs::File;
use std::io::Write;
use std::mem::MaybeUninit;

/// Estimate the mp3 output buffer size needed for a given number of PCM samples.
fn mp3_buffer_size(num_samples: usize, channels: usize) -> usize {
    // LAME recommendation: 1.25 * num_samples + 7200
    let frames = num_samples / channels;
    (1.25 * frames as f64) as usize + 7200
}

/// Export mono f32 samples as an MP3 file.
pub fn write_mp3_mono(
    filename: &str,
    samples: &[f32],
    sample_rate: u32,
) -> Result<(), String> {
    let mut encoder = Builder::new().ok_or("Failed to create MP3 encoder")?;
    encoder
        .set_num_channels(1)
        .map_err(|e| format!("set channels: {:?}", e))?;
    encoder
        .set_sample_rate(sample_rate)
        .map_err(|e| format!("set sample rate: {:?}", e))?;
    encoder
        .set_quality(mp3lame_encoder::Quality::Best)
        .map_err(|e| format!("set quality: {:?}", e))?;

    let mut encoder = encoder.build().map_err(|e| format!("build encoder: {:?}", e))?;

    // Convert f32 to i16 PCM
    let pcm: Vec<i16> = samples
        .iter()
        .map(|&s| (s.clamp(-1.0, 1.0) * 32760.0) as i16)
        .collect();

    let input = InterleavedPcm(&pcm);

    // Allocate output buffer
    let buf_size = mp3_buffer_size(pcm.len(), 1);
    let mut mp3_out_buf = vec![MaybeUninit::uninit(); buf_size];

    let encoded_size = encoder
        .encode(input, &mut mp3_out_buf)
        .map_err(|e| format!("encode: {:?}", e))?;

    let mut mp3_data: Vec<u8> = Vec::with_capacity(encoded_size + 7200);
    // SAFETY: the encoder has initialized `encoded_size` bytes
    for i in 0..encoded_size {
        mp3_data.push(unsafe { mp3_out_buf[i].assume_init() });
    }

    // Flush remaining
    let mut flush_buf = vec![MaybeUninit::uninit(); 7200];
    let flushed_size = encoder
        .flush::<FlushNoGap>(&mut flush_buf)
        .map_err(|e| format!("flush: {:?}", e))?;
    for i in 0..flushed_size {
        mp3_data.push(unsafe { flush_buf[i].assume_init() });
    }

    let mut file = File::create(filename).map_err(|e| format!("create file: {}", e))?;
    file.write_all(&mp3_data)
        .map_err(|e| format!("write file: {}", e))?;

    Ok(())
}

/// Export stereo f32 samples as an MP3 file.
///
/// Samples are interleaved: [L, R, L, R, ...].
pub fn write_mp3_stereo(
    filename: &str,
    samples: &[f32],
    sample_rate: u32,
) -> Result<(), String> {
    let mut encoder = Builder::new().ok_or("Failed to create MP3 encoder")?;
    encoder
        .set_num_channels(2)
        .map_err(|e| format!("set channels: {:?}", e))?;
    encoder
        .set_sample_rate(sample_rate)
        .map_err(|e| format!("set sample rate: {:?}", e))?;
    encoder
        .set_quality(mp3lame_encoder::Quality::Best)
        .map_err(|e| format!("set quality: {:?}", e))?;

    let mut encoder = encoder.build().map_err(|e| format!("build encoder: {:?}", e))?;

    let pcm: Vec<i16> = samples
        .iter()
        .map(|&s| (s.clamp(-1.0, 1.0) * 32760.0) as i16)
        .collect();

    let input = InterleavedPcm(&pcm);

    let buf_size = mp3_buffer_size(pcm.len(), 2);
    let mut mp3_out_buf = vec![MaybeUninit::uninit(); buf_size];

    let encoded_size = encoder
        .encode(input, &mut mp3_out_buf)
        .map_err(|e| format!("encode: {:?}", e))?;

    let mut mp3_data: Vec<u8> = Vec::with_capacity(encoded_size + 7200);
    for i in 0..encoded_size {
        mp3_data.push(unsafe { mp3_out_buf[i].assume_init() });
    }

    let mut flush_buf = vec![MaybeUninit::uninit(); 7200];
    let flushed_size = encoder
        .flush::<FlushNoGap>(&mut flush_buf)
        .map_err(|e| format!("flush: {:?}", e))?;
    for i in 0..flushed_size {
        mp3_data.push(unsafe { flush_buf[i].assume_init() });
    }

    let mut file = File::create(filename).map_err(|e| format!("create file: {}", e))?;
    file.write_all(&mp3_data)
        .map_err(|e| format!("write file: {}", e))?;

    Ok(())
}
