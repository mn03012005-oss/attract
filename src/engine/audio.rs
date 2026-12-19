use crate::data::models::AudioSettings;
use rodio::{OutputStream, OutputStreamHandle, Sink, Source};
use std::f32::consts::TAU;
use std::time::Duration;

struct Tone {
    freq_start: f32,
    freq_end: f32,
    duration_sec: f32,
    sample_rate: u32,
    volume: f32,
    pos: usize,
    total: usize,
    phase: f32,
}

impl Tone {
    fn new(freq_start: f32, freq_end: f32, duration_sec: f32, volume: f32) -> Self {
        let sample_rate = 48_000;
        let total = (duration_sec * sample_rate as f32) as usize;
        Self {
            freq_start,
            freq_end,
            duration_sec,
            sample_rate,
            volume,
            pos: 0,
            total: total.max(1),
            phase: 0.0,
        }
    }
}

impl Iterator for Tone {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.total {
            return None;
        }
        let u = self.pos as f32 / self.total as f32;
        let freq = self.freq_start + (self.freq_end - self.freq_start) * u;
        self.phase += TAU * freq / self.sample_rate as f32;
        let attack = (u * 25.0).min(1.0);
        let decay = (1.0 - u).powf(1.8);
        let sample = self.phase.sin() * attack * decay * self.volume;
        self.pos += 1;
        Some(sample)
    }
}

impl Source for Tone {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        1
    }
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f32(self.duration_sec))
    }
}

pub struct AudioEngine {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
}

impl AudioEngine {
    pub fn new() -> Self {
        match OutputStream::try_default() {
            Ok((stream, handle)) => Self {
                _stream: Some(stream),
                handle: Some(handle),
            },
            Err(_) => Self {
                _stream: None,
                handle: None,
            },
        }
    }

    pub fn is_available(&self) -> bool {
        self.handle.is_some()
    }

    fn play_tone(&self, f0: f32, f1: f32, dur: f32, vol: f32) {
        if vol <= 0.001 {
            return;
        }
        if let Some(handle) = &self.handle {
            if let Ok(sink) = Sink::try_new(handle) {
                sink.append(Tone::new(f0, f1, dur, vol.clamp(0.0, 1.0)));
                sink.detach();
            }
        }
    }

    pub fn play_hit(&self, cfg: &AudioSettings) {
        if cfg.enabled {
            self.play_tone(
                cfg.hit_pitch_hz,
                cfg.hit_pitch_hz * 1.12,
                0.055,
                cfg.master_volume * cfg.hit_volume * 0.45,
            );
        }
    }

    pub fn play_kill(&self, cfg: &AudioSettings) {
        if cfg.enabled {
            self.play_tone(
                cfg.kill_pitch_hz,
                cfg.kill_pitch_hz * 1.45,
                0.11,
                cfg.master_volume * cfg.kill_volume * 0.55,
            );
        }
    }

    pub fn play_miss(&self, cfg: &AudioSettings) {
        if cfg.enabled {
            self.play_tone(
                210.0,
                140.0,
                0.05,
                cfg.master_volume * cfg.miss_volume * 0.35,
            );
        }
    }

    pub fn play_metronome(&self, cfg: &AudioSettings) {
        if cfg.enabled {
            self.play_tone(
                980.0,
                640.0,
                0.032,
                cfg.master_volume * cfg.metronome_volume * 0.45,
            );
        }
    }

    pub fn play_round_end(&self, cfg: &AudioSettings) {
        if cfg.enabled {
            self.play_tone(520.0, 880.0, 0.22, cfg.master_volume * 0.32);
        }
    }
}
