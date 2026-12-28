// Original procedural orchestral score. The notes, phrasing and instrumentation
// below are composed for Warpbound; no samples, external tracks or music assets.
use std::f32::consts::TAU;
const TIE: u8 = 255;
const COMBAT_HOLD: f32 = 8.;
const FADE_IN: f32 = 1.8;
const FADE_OUT: f32 = 3.8;

#[derive(Clone, Copy)]
struct Measure {
    chord: [u8; 4],
    melody: [u8; 8],
    dynamics: f32,
}
const fn m(chord: [u8; 4], melody: [u8; 8], dynamics: f32) -> Measure {
    Measure {
        chord,
        melody,
        dynamics,
    }
}
// Concert movement: an opening idea, a warmer expansive middle, darker bridge,
// and a varied recapitulation. Eight subdivisions per bar, 0 is a rest, TIE
// carries the preceding note. Deliberately uneven phrases, not a looped ostinato.
const JOURNEY: [Measure; 32] = [
    m([38, 50, 57, 65], [0, 74, TIE, 77, 76, TIE, 69, TIE], 0.75),
    m([34, 46, 53, 62], [70, TIE, 74, TIE, 72, 69, TIE, 0], 0.77),
    m([43, 50, 58, 65], [67, TIE, 69, 70, 74, TIE, 72, TIE], 0.83),
    m([36, 48, 55, 64], [67, TIE, 64, 65, 69, TIE, TIE, 0], 0.74),
    m([38, 50, 57, 65], [74, TIE, 77, 79, 81, TIE, 77, 76], 0.91),
    m([41, 48, 57, 65], [72, TIE, 74, 76, 77, TIE, TIE, 70], 0.87),
    m([43, 50, 58, 62], [69, 70, 74, TIE, 72, TIE, 67, TIE], 0.81),
    m([33, 45, 52, 61], [69, TIE, 67, 64, 61, TIE, TIE, 0], 0.66),
    // Rising, more luminous answer in F.
    m([41, 53, 60, 69], [65, TIE, 69, 72, 76, TIE, 77, TIE], 0.86),
    m([36, 48, 55, 64], [79, TIE, TIE, 76, 74, TIE, 72, TIE], 0.92),
    m([38, 50, 57, 65], [74, TIE, 77, 81, 84, TIE, 81, 77], 1.0),
    m([34, 46, 53, 62], [79, TIE, 77, 74, 72, TIE, TIE, 0], 0.90),
    m([43, 50, 58, 67], [70, TIE, 67, 70, 74, TIE, 77, TIE], 0.87),
    m([36, 48, 55, 64], [76, TIE, 79, 81, 79, 76, 72, TIE], 0.96),
    m([41, 53, 60, 69], [77, TIE, TIE, 74, 72, TIE, 69, 72], 0.94),
    m([40, 52, 55, 62], [71, TIE, 67, 64, 66, TIE, TIE, 0], 0.70),
    // Crossing a distant shadow: shorter questions with woodwind answers.
    m([35, 47, 54, 62], [66, TIE, 69, 71, 74, TIE, TIE, 0], 0.70),
    m([43, 50, 55, 62], [67, TIE, 0, 69, 70, TIE, 74, TIE], 0.74),
    m([33, 45, 52, 64], [76, TIE, 72, 69, 67, TIE, TIE, 65], 0.82),
    m([34, 46, 53, 62], [65, TIE, 69, 70, 67, TIE, 65, TIE], 0.71),
    m([38, 50, 57, 65], [62, TIE, 65, 69, 74, TIE, 77, TIE], 0.84),
    m([31, 43, 50, 58], [79, TIE, 77, 74, 70, TIE, TIE, 0], 0.96),
    m([34, 46, 53, 62], [65, TIE, 70, 74, 77, TIE, 76, 72], 0.83),
    m([33, 45, 52, 61], [73, TIE, 76, 79, 81, TIE, 76, TIE], 0.89),
    // Reprise: fuller accompaniment then a measured, resolving cadence.
    m([38, 50, 57, 65], [74, TIE, 77, 76, 69, TIE, 74, TIE], 0.94),
    m([34, 46, 53, 69], [77, TIE, 81, 82, 81, TIE, 77, 74], 1.0),
    m([43, 50, 58, 65], [79, TIE, 77, 74, 70, TIE, 72, TIE], 0.88),
    m([36, 48, 55, 64], [76, TIE, 72, 69, 67, TIE, 72, TIE], 0.76),
    m([41, 53, 60, 69], [65, TIE, 69, 72, 77, TIE, 76, 74], 0.85),
    m([34, 46, 53, 62], [70, TIE, 74, 77, 79, TIE, 74, TIE], 0.91),
    m([33, 45, 52, 61], [69, TIE, 73, 76, 79, TIE, 76, 73], 0.90),
    m([38, 50, 57, 65], [74, TIE, TIE, TIE, 69, TIE, TIE, 0], 0.64),
];
// Encounter movement: the same tonal world but syncopated low strings,
// larger horn phrases, rhythmic timpani and sharper, urgent attacks.
const ENCOUNTER: [Measure; 20] = [
    m([38, 50, 57, 65], [62, 65, 69, TIE, 67, 65, 62, 0], 0.93),
    m([34, 46, 53, 62], [65, TIE, 70, 69, 65, 62, TIE, 0], 0.87),
    m([38, 50, 57, 65], [69, 74, TIE, 77, 76, 74, 69, 0], 1.0),
    m([33, 45, 52, 61], [67, TIE, 69, 73, 76, TIE, 73, 0], 0.91),
    m([43, 50, 58, 65], [67, 70, 74, 77, 79, TIE, 77, 74], 1.0),
    m([34, 46, 53, 62], [70, 74, TIE, 77, 74, 70, 65, TIE], 0.94),
    m([36, 48, 55, 64], [72, 76, 79, TIE, 77, 76, 72, 0], 0.99),
    m([33, 45, 52, 61], [73, 76, TIE, 81, 79, TIE, 76, 73], 1.0),
    m([38, 50, 57, 65], [74, TIE, 0, 69, 77, TIE, 76, 74], 0.84),
    m([31, 43, 50, 58], [67, 70, TIE, 74, 72, TIE, 70, 67], 0.89),
    m([34, 46, 53, 62], [65, TIE, 70, 74, 77, 74, 70, 65], 0.95),
    m([40, 52, 55, 62], [64, 67, 71, TIE, 74, 71, 67, 0], 0.90),
    m([33, 45, 52, 61], [69, 73, TIE, 76, 79, 81, 79, 76], 1.0),
    m([38, 50, 57, 65], [77, TIE, 74, 69, 65, 69, TIE, 0], 0.89),
    m([34, 46, 53, 62], [70, 74, 77, TIE, 82, TIE, 81, 77], 1.0),
    m([36, 48, 55, 64], [76, TIE, 79, 84, 79, 76, 72, 0], 1.0),
    m([43, 50, 58, 65], [74, 77, 79, TIE, 82, 79, 77, 74], 0.98),
    m([34, 46, 53, 62], [77, TIE, 74, 70, 72, 74, 70, 65], 0.93),
    m([33, 45, 52, 61], [73, 76, 81, 79, 76, TIE, 73, 69], 1.0),
    m([38, 50, 57, 65], [74, TIE, 69, TIE, 65, 69, 62, 0], 0.82),
];

fn hz(note: u8) -> f32 {
    440. * 2f32.powf((note as f32 - 69.) / 12.)
}
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

#[derive(Clone, Copy)]
enum Color {
    String,
    Wind,
    Horn,
    Harp,
}
#[derive(Default, Clone, Copy)]
struct Osc {
    phase: f32,
    spread: f32,
    freq: f32,
}
impl Osc {
    fn sample(&mut self, dt: f32, color: Color, motion: f32) -> f32 {
        let vibrato = match color {
            Color::String => 0.0018,
            Color::Wind => 0.0032,
            Color::Horn => 0.0011,
            Color::Harp => 0.,
        };
        let f = self.freq * (1. + vibrato * motion);
        self.phase = (self.phase + f * dt).fract();
        self.spread = (self.spread + f * dt * 1.0027).fract();
        let (s, c) = (self.phase * TAU).sin_cos();
        let two = 2. * s * c;
        let three = s * (3. - 4. * s * s);
        let four = 4. * s * c * (c * c - s * s);
        let five = s * (5. - 20. * s * s + 16. * s * s * s * s);
        // Bow and brass harmonic ramps. Reduce high partials at low sample rates.
        let high = ((0.44 / dt / self.freq - 3.) / 2.).clamp(0., 1.);
        let chorus = (self.spread * TAU).sin();
        match color {
            Color::String => {
                0.47 * s
                    + 0.23 * two
                    + 0.13 * three
                    + high * (0.08 * four + 0.035 * five)
                    + 0.22 * chorus
            }
            Color::Wind => 0.76 * s + 0.12 * two + 0.09 * three + 0.04 * chorus,
            Color::Horn => {
                0.55 * s
                    + 0.29 * two
                    + 0.16 * three
                    + high * (0.11 * four + 0.06 * five)
                    + 0.08 * chorus
            }
            Color::Harp => 0.80 * s + 0.19 * two + 0.07 * three + high * 0.05 * five,
        }
    }
}

#[derive(Default)]
struct Voice {
    note: u8,
    osc: Osc,
    release: Osc,
    amp: f32,
    target: f32,
    release_amp: f32,
    age: f32,
}
impl Voice {
    fn cue(&mut self, note: u8, level: f32, retrigger: bool) {
        if note == TIE {
            return;
        }
        if note == 0 {
            self.target = 0.;
            return;
        }
        if note != self.note || retrigger || self.target == 0. {
            self.release = self.osc;
            self.release_amp = self.amp;
            self.osc = Osc {
                freq: hz(note),
                phase: 0.,
                spread: 0.19,
            };
            self.amp = 0.;
            self.age = 0.;
            self.note = note;
        }
        self.target = level;
    }
    fn sample(
        &mut self,
        dt: f32,
        color: Color,
        motion: f32,
        attack: f32,
        release: f32,
        pluck: bool,
    ) -> f32 {
        self.age += dt;
        let target = if pluck {
            self.target * (-self.age * 7.).exp()
        } else {
            self.target
        };
        self.amp +=
            (target - self.amp) * (dt * if target > self.amp { attack } else { release }).min(1.);
        let mut out = 0.;
        if self.osc.freq > 0. && self.amp > 0.000001 {
            out = self.osc.sample(dt, color, motion) * self.amp;
        }
        if self.release.freq > 0. && self.release_amp > 0.000001 {
            out += self.release.sample(dt, color, motion) * self.release_amp;
            self.release_amp *= 1. - (dt * release).min(1.);
        }
        out
    }
}
#[derive(Default)]
struct Timpani {
    envelope: f32,
    phase: f32,
    partial: f32,
    noise: u32,
    low: f32,
}
impl Timpani {
    fn hit(&mut self, accent: f32) {
        self.envelope = self.envelope.max(accent);
    }
    fn sample(&mut self, dt: f32) -> f32 {
        if self.envelope < 0.00001 {
            return 0.;
        }
        self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
        let n = self.noise as i32 as f32 / (i32::MAX as f32);
        self.low += (n - self.low) * (dt * 1800.).min(1.);
        let env = self.envelope;
        self.phase = (self.phase + dt * (69. + 21. * env)).fract();
        self.partial = (self.partial + dt * (121. + 12. * env)).fract();
        self.envelope *= 1. - (dt * 7.5).min(1.);
        env * (0.58 * (self.phase * TAU).sin()
            + 0.24 * (self.partial * TAU).sin()
            + 0.28 * env * self.low)
    }
}
struct Orchestra {
    bar: usize,
    beat: f32,
    step: usize,
    strings: [Voice; 4],
    lead: Voice,
    answer: Voice,
    harp: Voice,
    pulse: Voice,
    timpani: Timpani,
    motion: [f32; 2],
}
impl Orchestra {
    fn new() -> Self {
        Self {
            bar: 0,
            beat: 0.,
            step: usize::MAX,
            strings: std::array::from_fn(|_| Voice::default()),
            lead: Voice::default(),
            answer: Voice::default(),
            harp: Voice::default(),
            pulse: Voice::default(),
            timpani: Timpani::default(),
            motion: [0.13, 0.27],
        }
    }
    fn next(&mut self, dt: f32, combat: bool, dock: f32) -> [f32; 2] {
        let bars: &[Measure] = if combat { &ENCOUNTER } else { &JOURNEY };
        let m = &bars[self.bar];
        let phrase = self.bar % 8;
        let bpm = if combat {
            if self.bar >= 12 {
                122.
            } else {
                114.
            }
        } else if (8..16).contains(&self.bar) {
            84.
        } else if (16..24).contains(&self.bar) {
            72.
        } else {
            78.
        };
        let step = (self.beat * 2.).min(7.) as usize;
        let d = m.dynamics;
        if self.step != step {
            self.step = step;
            if step == 0 {
                for (i, v) in self.strings.iter_mut().enumerate() {
                    let gain = if combat {
                        [0.023, 0.019, 0.017, 0.013][i]
                    } else {
                        [0.030, 0.022, 0.018, 0.016][i]
                    };
                    v.cue(m.chord[i], gain * d, false);
                }
            }
            let lead_gain = if combat {
                0.043
            } else {
                0.043
                    + if (8..16).contains(&self.bar) {
                        0.008
                    } else {
                        0.
                    }
            };
            self.lead.cue(m.melody[step], lead_gain * d, true);
            if !combat {
                // Uneven harp/pizzicato accompaniment: deliberately leave space
                // around the melody and create variation at phrase cadences.
                let pattern = match phrase {
                    0 | 4 => [0, 1, 2, 4, 3, 0, 2, 4],
                    1 | 5 => [0, 4, 2, 3, 4, 1, 4, 2],
                    2 | 6 => [0, 2, 4, 1, 0, 3, 4, 2],
                    _ => [0, 4, 1, 4, 2, 4, 3, 4],
                };
                let which = pattern[step];
                let note = if which < 4 {
                    m.chord[which] + if which < 2 { 12 } else { 0 }
                } else {
                    0
                };
                self.harp.cue(note, 0.019 * d, true);
                // Horn answers the woodwind in alternate measures; quieter
                // cadences let the string quartet carry the harmony.
                let answer = match (phrase, step) {
                    (1 | 5, 2) => m.chord[2],
                    (1 | 5, 6) => m.chord[3],
                    (3 | 7, 0) => m.chord[1] + 12,
                    (3 | 7, 4) => m.chord[2],
                    (_, 0) => 0,
                    (_, 7) => 0,
                    _ => TIE,
                };
                self.answer.cue(answer, 0.021 * d, true);
            } else {
                let pulse_pattern = match phrase {
                    1 | 5 => [0, 2, 0, 1, 0, 4, 2, 1],
                    3 | 7 => [0, 0, 2, 1, 0, 2, 4, 3],
                    _ => [0, 2, 1, 0, 0, 2, 1, 3],
                };
                let which = pulse_pattern[step];
                self.pulse.cue(
                    if which < 4 {
                        m.chord[which] + if which == 0 { 12 } else { 0 }
                    } else {
                        0
                    },
                    0.036 * d,
                    true,
                );
                let answer = match step {
                    0 => m.chord[2],
                    3 if phrase % 2 == 0 => m.chord[3],
                    4 => m.chord[1] + 12,
                    6 if phrase == 7 => m.chord[2] + 12,
                    7 => 0,
                    _ => TIE,
                };
                self.answer.cue(answer, 0.027 * d, true);
                let accent = match (phrase, step) {
                    (_, 0) => 1.,
                    (3 | 7, 3) => 0.72,
                    (_, 4) => 0.67,
                    (1 | 5, 6) => 0.52,
                    (7, 7) => 0.61,
                    _ => 0.,
                };
                if accent > 0. {
                    self.timpani.hit(accent * d);
                }
            }
        }
        self.motion[0] = (self.motion[0] + dt * 5.1).fract();
        self.motion[1] = (self.motion[1] + dt * 0.31).fract();
        let vibrato = (self.motion[0] * TAU).sin();
        let expression = 0.87 + 0.13 * (self.motion[1] * TAU).sin();
        let mut out = [0.; 2];
        let mut add = |x: f32, pan: f32| {
            out[0] += x * (0.82 - 0.24 * pan);
            out[1] += x * (0.82 + 0.24 * pan);
        };
        for (i, v) in self.strings.iter_mut().enumerate() {
            let s = v.sample(
                dt,
                Color::String,
                vibrato * (if i % 2 == 0 { 1. } else { -0.72 }),
                9.,
                5.,
                false,
            );
            add(s * expression, [-0.44, -0.68, 0.48, 0.70][i]);
        }
        // Expressive string/woodwind solo during exploration, horn lead in combat.
        let lead = self.lead.sample(
            dt,
            if combat { Color::Horn } else { Color::Wind },
            vibrato,
            if combat { 30. } else { 17. },
            if combat { 27. } else { 15. },
            false,
        );
        add(lead * expression * (1. - 0.12 * dock), 0.12);
        let horn = self
            .answer
            .sample(dt, Color::Horn, vibrato * 0.36, 12., 9., false);
        add(horn * expression, -0.36);
        add(self.harp.sample(dt, Color::Harp, 0., 140., 25., true), 0.56);
        add(
            self.pulse
                .sample(dt, Color::String, vibrato * 0.24, 85., 25., true),
            -0.16,
        );
        add(self.timpani.sample(dt) * 0.030, 0.05);
        self.beat += dt * bpm / 60.;
        if self.beat >= 4. {
            self.beat -= 4.;
            self.bar = (self.bar + 1) % bars.len();
            self.step = usize::MAX;
        }
        out
    }
}

pub(super) struct Score {
    journey: Orchestra,
    encounter: Orchestra,
    combat_hold: f32,
    blend: f32,
    opening: f32,
    delay: Vec<[f32; 2]>,
    taps: [usize; 3],
    idx: usize,
    filtered: [f32; 2],
}
impl Score {
    pub fn new(rate: u32) -> Self {
        let n = |ms: usize| (rate as usize * ms / 1000).max(1);
        Self {
            journey: Orchestra::new(),
            encounter: Orchestra::new(),
            combat_hold: 0.,
            blend: 0.,
            opening: 0.,
            delay: vec![[0.; 2]; n(419) + 1],
            taps: [n(127), n(263), n(419)],
            idx: 0,
            filtered: [0.; 2],
        }
    }
    pub fn combat_contact(&mut self) {
        self.combat_hold = COMBAT_HOLD;
    }
    pub fn next(&mut self, dt: f32, dock: f32, warp: f32, engaged: bool) -> [f32; 2] {
        // Direct attacks refresh the hold. An approaching enemy that has
        // actually entered aggro also keeps combat active, but a mere lock does not.
        if dock > 0.5 || warp > 0.8 {
            self.combat_hold = 0.;
        } else if engaged {
            self.combat_hold = COMBAT_HOLD;
        } else {
            self.combat_hold = (self.combat_hold - dt).max(0.);
        }
        let target = self.combat_hold > 0.;
        if target && self.blend == 0. {
            self.encounter = Orchestra::new();
        }
        self.blend = if target {
            (self.blend + dt / FADE_IN).min(1.)
        } else {
            (self.blend - dt / FADE_OUT).max(0.)
        };
        let mix = smooth(self.blend);
        self.opening = (self.opening + dt).min(1.2);
        let a = if mix < 1. {
            self.journey.next(dt, false, dock)
        } else {
            [0.; 2]
        };
        let b = if mix > 0. {
            self.encounter.next(dt, true, dock)
        } else {
            [0.; 2]
        };
        let intro = smooth(self.opening / 1.2);
        let dry = [
            (a[0] * (1. - mix) + b[0] * mix) * intro,
            (a[1] * (1. - mix) + b[1] * mix) * intro,
        ];
        let tap = |d| self.delay[(self.idx + self.delay.len() - d) % self.delay.len()];
        let [a_l, a_r] = tap(self.taps[0]);
        let [b_l, b_r] = tap(self.taps[1]);
        let [c_l, c_r] = tap(self.taps[2]);
        let tail = [
            0.42 * a_r + 0.20 * b_l + 0.14 * b_r + 0.24 * c_r,
            0.42 * b_l + 0.20 * a_r + 0.14 * a_l + 0.24 * c_l,
        ];
        for i in 0..2 {
            self.filtered[i] += (tail[i] - self.filtered[i]) * (dt * 2400.).min(1.);
        }
        // Warm hall tail, slightly tighter during faster combat passages.
        let feedback = 0.40 - 0.09 * mix;
        self.delay[self.idx] = [
            dry[0] + self.filtered[0] * feedback,
            dry[1] + self.filtered[1] * feedback,
        ];
        self.idx = (self.idx + 1) % self.delay.len();
        let wet = 0.47 - 0.09 * mix;
        [
            dry[0] + self.filtered[0] * wet,
            dry[1] + self.filtered[1] * wet,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_movements_are_stereo_finite_and_leave_fx_headroom() {
        let rate = 8000;
        for battle in [false, true] {
            let mut s = Score::new(rate);
            let mut peak = 0f32;
            let mut energy = 0.;
            let mut stereo = 0.;
            let mut seen = [false; 32];
            for _ in 0..rate * 115 {
                let [l, r] = s.next(1. / rate as f32, 0., 0., battle);
                assert!(l.is_finite() && r.is_finite());
                peak = peak.max(l.abs()).max(r.abs());
                energy += l * l + r * r;
                stereo += (l - r).abs();
                let bar = if battle {
                    s.encounter.bar
                } else {
                    s.journey.bar
                };
                seen[bar] = true;
            }
            assert!(seen[..if battle {
                ENCOUNTER.len()
            } else {
                JOURNEY.len()
            }]
                .iter()
                .all(|x| *x));
            assert!(peak < 0.35 && peak > 0.04, "{peak}");
            assert!(energy > 20. && stereo > 500.);
        }
    }
    #[test]
    fn battle_reacts_holds_and_returns_without_restarting_or_pops() {
        let rate = 8000;
        let dt = 1. / rate as f32;
        let mut s = Score::new(rate);
        let mut last = [0.; 2];
        let mut max_step = 0f32;
        for i in 0..rate * 34 {
            let sec = i / rate;
            if i == rate * 5 {
                s.combat_contact();
            }
            let out = s.next(
                dt,
                if sec >= 30 { 1. } else { 0. },
                0.,
                (8..14).contains(&sec) || (24..30).contains(&sec),
            );
            for j in 0..2 {
                max_step = max_step.max((out[j] - last[j]).abs());
            }
            last = out;
            if i == rate * 7 {
                assert!(s.blend > 0.9);
            }
            if i == rate * 18 {
                assert!(s.blend > 0.99, "combat hold missing");
            }
            if i == rate * 23 {
                assert!(s.blend < 1. && s.blend > 0., "return must fade");
            }
        }
        assert!(s.blend < 0.02 && s.combat_hold == 0.);
        assert!(max_step < 0.22, "{max_step}");
        assert!(
            s.journey.bar > 1,
            "journey should resume rather than restart"
        );
    }
}
