// SPDX-License-Identifier: AGPL-3.0-only
use crate::{Event, Result, emit, voice};
use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::{
    io,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::Duration,
};

const RATE: usize = 16000;
const LIMIT: usize = 60 * RATE;

struct Mono {
    rate: usize,
    phase: usize,
    sum: f32,
    samples: Vec<f32>,
}

impl Mono {
    // Average each frame across channels, then integrate over 16 kHz intervals.
    fn push(&mut self, value: f32) {
        let mut left = RATE;
        while left > 0 && self.samples.len() < LIMIT {
            let weight = left.min(self.rate - self.phase);
            self.sum += value * weight as f32;
            self.phase += weight;
            left -= weight;
            if self.phase == self.rate {
                self.samples.push(self.sum / self.rate as f32);
                self.phase = 0;
                self.sum = 0.;
            }
        }
    }
}

enum End {
    Finish,
    Cancel,
    Error,
}

fn open<T: SizedSample>(
    device: &Device,
    config: &StreamConfig,
    audio: Arc<Mutex<Mono>>,
    end: mpsc::Sender<End>,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    Ok(device.build_input_stream(
        config,
        move |data: &[T], _| {
            if let Ok(mut mono) = audio.lock() {
                for frame in data.chunks_exact(channels) {
                    let value =
                        frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / channels as f32;
                    mono.push(value);
                }
            }
        },
        move |_| {
            let _ = end.send(End::Error);
        },
        None,
    )?)
}

pub fn run(language: &str) -> Result<()> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("No se encontró un micrófono.")?;
    let input = device
        .default_input_config()
        .map_err(|_| "Revisa el micrófono y sus permisos.")?;
    let config = input.config();
    if config.channels == 0 || config.sample_rate.0 == 0 {
        return Err("Formato de audio inválido.".into());
    }
    let audio = Arc::new(Mutex::new(Mono {
        rate: config.sample_rate.0 as usize,
        phase: 0,
        sum: 0.,
        samples: Vec::with_capacity(LIMIT),
    }));
    let (tx, rx) = mpsc::channel();
    let stream = match input.sample_format() {
        SampleFormat::F32 => open::<f32>(&device, &config, audio.clone(), tx.clone()),
        SampleFormat::I16 => open::<i16>(&device, &config, audio.clone(), tx.clone()),
        SampleFormat::I32 => open::<i32>(&device, &config, audio.clone(), tx.clone()),
        SampleFormat::U16 => open::<u16>(&device, &config, audio.clone(), tx.clone()),
        _ => return Err("Formato de micrófono no compatible.".into()),
    }?;
    stream.play()?;
    emit(Event::Recording)?;
    thread::spawn(move || {
        let mut line = String::new();
        let finish = io::stdin().read_line(&mut line).is_ok() && line.trim() == "finish";
        let _ = tx.send(if finish { End::Finish } else { End::Cancel });
    });
    let outcome = rx.recv_timeout(Duration::from_secs(60));
    drop(stream);
    match outcome {
        Ok(End::Finish) | Err(mpsc::RecvTimeoutError::Timeout) => (),
        Ok(End::Error) => return Err("Se interrumpió la grabación.".into()),
        _ => return emit(Event::Finished),
    }
    let samples = std::mem::take(&mut audio.lock().map_err(|_| "Error de audio.")?.samples);
    if samples.len() < RATE * 3 / 10 {
        return Err("La grabación fue demasiado corta.".into());
    }
    emit(Event::Transcribing)?;
    let text = voice::transcribe(language, &samples)?;
    if text.trim().is_empty() {
        return Err("No se detectó una frase.".into());
    }
    emit(Event::Transcript { text: &text })?;
    emit(Event::Finished)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn converts_common_rates_without_drift() {
        for rate in [8000, 16000, 44100, 48000, 96000] {
            let mut mono = Mono {
                rate,
                phase: 0,
                sum: 0.,
                samples: vec![],
            };
            for _ in 0..rate {
                mono.push(0.5);
            }
            assert_eq!(mono.samples.len(), RATE);
            assert!(mono.samples.iter().all(|v| (*v - 0.5).abs() < 0.0001));
        }
    }
}
