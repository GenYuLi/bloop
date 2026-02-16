use std::fs::File;
use std::io::{BufWriter, Write};

/// Write mono f32 samples to a WAV file.
///
/// Samples should be in the range -1.0..1.0.
pub fn write_wav_mono(filename: &str, samples: &[f32], sample_rate: u32) -> std::io::Result<()> {
    let file = File::create(filename)?;
    let mut w = BufWriter::new(file);

    let data_len = (samples.len() * 2) as u32;
    let chunk_size = 36 + data_len;

    // RIFF header
    w.write_all(b"RIFF")?;
    w.write_all(&chunk_size.to_le_bytes())?;
    w.write_all(b"WAVEfmt ")?;
    w.write_all(&16u32.to_le_bytes())?;    // fmt chunk size
    w.write_all(&1u16.to_le_bytes())?;     // PCM
    w.write_all(&1u16.to_le_bytes())?;     // mono
    w.write_all(&sample_rate.to_le_bytes())?;
    w.write_all(&(sample_rate * 2).to_le_bytes())?; // byte rate
    w.write_all(&2u16.to_le_bytes())?;     // block align
    w.write_all(&16u16.to_le_bytes())?;    // bits per sample
    w.write_all(b"data")?;
    w.write_all(&data_len.to_le_bytes())?;

    for &s in samples {
        let val = (s.clamp(-1.0, 1.0) * 32760.0) as i16;
        w.write_all(&val.to_le_bytes())?;
    }

    w.flush()?;
    Ok(())
}

/// Write stereo f32 samples to a WAV file.
///
/// `samples` is interleaved: [L, R, L, R, ...].
pub fn write_wav_stereo(
    filename: &str,
    samples: &[f32],
    sample_rate: u32,
) -> std::io::Result<()> {
    let file = File::create(filename)?;
    let mut w = BufWriter::new(file);

    let data_len = (samples.len() * 2) as u32;
    let chunk_size = 36 + data_len;

    w.write_all(b"RIFF")?;
    w.write_all(&chunk_size.to_le_bytes())?;
    w.write_all(b"WAVEfmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?;     // PCM
    w.write_all(&2u16.to_le_bytes())?;     // stereo
    w.write_all(&sample_rate.to_le_bytes())?;
    w.write_all(&(sample_rate * 4).to_le_bytes())?; // byte rate
    w.write_all(&4u16.to_le_bytes())?;     // block align
    w.write_all(&16u16.to_le_bytes())?;    // bits per sample
    w.write_all(b"data")?;
    w.write_all(&data_len.to_le_bytes())?;

    for &s in samples {
        let val = (s.clamp(-1.0, 1.0) * 32760.0) as i16;
        w.write_all(&val.to_le_bytes())?;
    }

    w.flush()?;
    Ok(())
}
