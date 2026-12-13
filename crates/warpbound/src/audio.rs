// Shared native/WebAudio mixer. Only a packed control word crosses the audio thread.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{
    atomic::{AtomicU32, Ordering},
    Arc,
};
use yorunge_core::Simulation;

#[derive(Default)]
pub struct Audio {
    stream: Option<cpal::Stream>,
    controls: Arc<AtomicU32>,
    attempted: bool,
}
impl Audio {
    pub fn start(&mut self) {
        if self.attempted {
            return;
        }
        self.attempted = true;
        let Some(device) = cpal::default_host().default_output_device() else {
            return;
        };
        let Ok(config) = device.default_output_config() else {
            return;
        };
        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => self.open::<f32>(&device, &config.into()),
            cpal::SampleFormat::I16 => self.open::<i16>(&device, &config.into()),
            cpal::SampleFormat::U16 => self.open::<u16>(&device, &config.into()),
            _ => None,
        };
        self.stream = stream.filter(|s| s.play().is_ok());
    }
    fn open<T: cpal::SizedSample + cpal::FromSample<f32>>(
        &self,
        device: &cpal::Device,
        cfg: &cpal::StreamConfig,
    ) -> Option<cpal::Stream> {
        let channels = cfg.channels as usize;
        let dt = 1. / cfg.sample_rate.0 as f32;
        let controls = self.controls.clone();
        let mut synth = Synth::new(cfg.sample_rate.0);
        device
            .build_output_stream(
                cfg,
                move |buffer: &mut [T], _| {
                    let word = controls.load(Ordering::Relaxed);
                    for frame in buffer.chunks_exact_mut(channels) {
                        let [l, r] = synth.sample(word, dt);
                        if channels == 1 {
                            frame[0] = T::from_sample((l + r) * 0.5);
                        } else {
                            for (i, x) in frame.iter_mut().enumerate() {
                                *x = T::from_sample(if i % 2 == 0 { l } else { r });
                            }
                        }
                    }
                },
                |err| eprintln!("Audio output: {err}"),
                None,
            )
            .ok()
    }
    pub fn silence(&self) {
        self.controls.store(0, Ordering::Relaxed);
    }
    pub fn update(&self, s: &Simulation, muted: bool, music: bool, entry: u8) {
        if muted {
            return self.silence();
        }
        let a = &s.pilot;
        let engine = if a.docked_station_id.is_some() {
            0.
        } else if s.input.boost && s.input.thrust_fwd > 0.
            || a.autopilot.as_ref().is_some_and(|ap| ap.turbo)
        {
            1.
        } else {
            0.55 * s.input.thrust_fwd.abs().max((a.vel.len() / 500.).min(1.))
        };
        let word = 1
            | ((entry as u32) << 24)
            | ((music as u32) << 3)
            | ((a.docked_station_id.is_some() as u32) << 4)
            | ((engine > 0.95) as u32) << 5
            | ((a.damage_flash > 0.1) as u32) << 6
            | ((engine * 255.) as u32) << 8
            | ((a.warp_intensity.clamp(0., 1.) * 255.) as u32) << 16
            | (a.scan_active as u32) << 1
            | (a.mining_active as u32) << 2;
        self.controls.store(word, Ordering::Relaxed);
    }
}
mod score;
use std::f32::consts::TAU;
struct Synth {
    score: score::Score,
    phases: [f32; 9],
    levels: [f32; 8],
    seed: u32,
    low: f32,
    mid: f32,
    last: u32,
    impact: f32,
    latch: f32,
    servo: f32,
}
impl Synth {
    fn new(rate: u32) -> Self {
        Self {
            score: score::Score::new(rate),
            phases: [0.; 9],
            levels: [0.; 8],
            seed: 17,
            low: 0.,
            mid: 0.,
            last: 0,
            impact: 0.,
            latch: 0.,
            servo: 0.,
        }
    }
    fn sample(&mut self, word: u32, dt: f32) -> [f32; 2] {
        if word != 0 && self.last != 0 {
            if (word ^ self.last) & 16 != 0 || (word >> 24 >= 202 && self.last >> 24 < 202) {
                self.latch = 1.;
            }
            if word & !self.last & 64 != 0 {
                self.impact = 1.;
            }
        }
        self.last = word;
        let bit = |i: u32| ((word >> i) & 1) as f32;
        let targets = [
            bit(0),
            bit(3),
            ((word >> 8) & 255) as f32 / 255.,
            ((word >> 16) & 255) as f32 / 255.,
            bit(1),
            bit(2),
            bit(5),
            bit(4),
        ];
        for ((level, target), speed) in self
            .levels
            .iter_mut()
            .zip(targets)
            .zip([40., 6., 7., 10., 32., 20., 9., 3.])
        {
            *level += (target - *level) * dt * speed;
        }
        let [master, music, engine, warp, scan, mine, boost, dock] = self.levels;
        if master < 0.00001 && word == 0 {
            return [0.; 2];
        }
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = self.seed as i32 as f32 / i32::MAX as f32;
        self.low += (noise - self.low) * dt * 720.;
        self.mid += (noise - self.mid) * dt * 5100.;
        self.impact *= 1. - dt * 8.;
        self.latch *= 1. - dt * 4.;
        let approach = (word >> 24) as f32 / 255.;
        let motor = (((approach - 0.12) / 0.35).clamp(0., 1.) * std::f32::consts::PI).sin();
        self.servo += (motor - self.servo) * dt * 22.;
        let pitch = 42. + engine * 44.;
        for (p, hz) in self.phases.iter_mut().zip([
            pitch,
            pitch * 2.013,
            33. + warp * 48.,
            118. + warp * 612.,
            1.32,
            170. + self.mid * 35.,
            27.,
            76. + 112. * self.impact,
            325. + dock * 162. + self.servo * 117.,
        ]) {
            *p = (*p + hz * dt).fract();
        }
        let [a, b, c, d, _e, f, g, h, j] = self.phases.map(|p| p * TAU);
        let turbine = (a.sin() + 0.43 * (b + 0.4 * a.sin()).sin()) * (0.007 + 0.038 * engine);
        let thrust = self.low * (0.12 * engine + 0.28 * boost) + self.mid * boost * 0.036;
        let tunnel = warp * (0.06 * c.sin() + 0.022 * (d + 1.7 * c.sin()).sin() + 0.35 * self.low);
        let drill =
            mine * (0.036 * (f + 2.2 * g.sin()).sin() + 0.048 * self.mid) * (0.8 + 0.2 * g.cos());
        let t = self.phases[4];
        let ping = scan
            * 0.075
            * (t * TAU * (447. + t * 290.)).sin()
            * (-t * 12.).exp()
            * (t * 220.).min(1.);
        let transient = self.impact * (0.15 * h.sin() + 0.19 * self.mid)
            + self.latch * (0.05 * j.sin() + 0.14 * self.low);
        let hydraulics = self.servo * (0.017 * j.sin() + 0.12 * self.mid + 0.04 * g.sin());
        let fx = turbine + thrust + tunnel + drill + ping + transient + hydraulics;
        let bed = self.score.next(dt, dock, warp);
        bed.map(|v| ((fx + music * v * (1. - 0.46 * warp)) * master).clamp(-0.94, 0.94))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixer_fades_to_silence() {
        let mut synth = Synth::new(48000);
        let mut peak = 0f32;
        for _ in 0..48000 {
            for x in synth.sample(0xffff6f, 1. / 48000.) {
                assert!(x.abs() < 0.94);
                peak = peak.max(x.abs());
            }
        }
        assert!(peak > 0.05);
        for _ in 0..24000 {
            synth.sample(0, 1. / 48000.);
        }
        assert_eq!(synth.sample(0, 1. / 48000.), [0.; 2]);
    }
}
