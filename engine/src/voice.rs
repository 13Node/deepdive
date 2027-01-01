// SPDX-License-Identifier: AGPL-3.0-only
use crate::Result;
use flate2::read::GzDecoder;
use std::{fs::File, io::Read, path::Path};
use tinyasr::{Files, Models, Transcription};

fn unpack(path: &Path) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    GzDecoder::new(File::open(path)?)
        .take(100_000_000)
        .read_to_end(&mut data)?;
    Ok(data)
}

pub fn dictate(language: &str, recording: &Path, output: &Path) -> Result<()> {
    let mut wav = hound::WavReader::open(recording)?;
    let spec = wav.spec();
    if spec.channels != 1
        || spec.sample_rate != 16000
        || spec.bits_per_sample != 16
        || wav.duration() > 16000 * 65
    {
        return Err("Expected up to 65 seconds of mono 16 kHz PCM".into());
    }
    let audio = wav
        .samples::<i16>()
        .map(|s| s.map(|v| f32::from(v) / 32768.0))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    std::fs::write(output, transcribe(language, &audio)?)?;
    Ok(())
}

pub fn transcribe(language: &str, audio: &[f32]) -> Result<String> {
    let exe = std::env::current_exe()?;
    let folder = exe.parent().ok_or("Missing engine directory")?;
    let dir = if cfg!(target_os = "macos") && folder.ends_with("Helpers") {
        folder.parent().ok_or("Missing bundle")?.join("Resources")
    } else {
        folder.join("Resources")
    };
    let asr = unpack(&dir.join("en-es-it-pt.tzf.gz"))?;
    let vad = unpack(&dir.join("silero_vad.onnx.gz"))?;
    let mut models = Models::load(Files {
        asr: &asr,
        vad: &vad,
    })?;
    if !models.langs().contains(&language) {
        return Err("Unsupported dictation language".into());
    }
    models.set_threads(4);
    let mut text = String::new();
    for word in Transcription::new(&models, audio, &[language], tinyasr::DEFAULT_BEAM).flatten() {
        if !word.join && !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
    Ok(text)
}
