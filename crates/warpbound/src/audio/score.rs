// Original eight-bar themes. Each plays twice, with a higher answering phrase.
use std::f32::consts::TAU;
struct Theme {
    bpm: f32,
    roots: [i32; 8],
    tune: [i32; 16],
}
const THEMES: [Theme; 3] = [
    // Sessiz Liman
    Theme {
        bpm: 62.,
        roots: [38, 34, 41, 36, 38, 31, 34, 36],
        tune: [0, 7, 14, 19, 12, 7, 14, 7, 0, 12, 19, 14, 7, 12, 7, 0],
    },
    // Mavi Yörünge
    Theme {
        bpm: 78.,
        roots: [33, 36, 31, 38, 33, 29, 36, 31],
        tune: [12, 19, 7, 14, 19, 24, 19, 7, 14, 12, 7, 0, 7, 14, 19, 12],
    },
    // Kızıl Ufuk
    Theme {
        bpm: 88.,
        roots: [40, 36, 33, 38, 31, 36, 38, 35],
        tune: [7, 0, 12, 7, 19, 14, 7, 12, 24, 19, 14, 7, 0, 7, 12, 14],
    },
];
pub(super) struct Score {
    bar: usize,
    beat: f32,
    step: usize,
    phase: [f32; 7],
    hz: [f32; 7],
    delay: Vec<[f32; 2]>,
    idx: usize,
}
impl Score {
    pub fn new(rate: u32) -> Self {
        Self {
            bar: 0,
            beat: 0.,
            step: usize::MAX,
            phase: [0.; 7],
            hz: [0.; 7],
            delay: vec![[0.; 2]; (rate as usize * 37 / 100).max(1)],
            idx: 0,
        }
    }
    pub fn next(&mut self, dt: f32, dock: f32, warp: f32) -> [f32; 2] {
        let theme = &THEMES[self.bar / 16];
        let step = (self.beat * 2.) as usize;
        if self.step != step {
            self.step = step;
            let root = theme.roots[self.bar % 8];
            let note = theme.tune[(step + 8 * (self.bar % 2)) % 16];
            let hz = |n: i32| 440. * 2f32.powf((n - 69) as f32 / 12.);
            let lead = hz(root
                + 12
                + note
                + if self.bar % 16 >= 8 && step % 4 == 2 {
                    12
                } else {
                    0
                });
            self.hz = [
                hz(root),
                hz(root + 12),
                hz(root + 19),
                hz(root + 26) * 1.002,
                hz(root + 19) * 0.997,
                lead,
                lead * 2.001,
            ];
        }
        for (v, f) in self.phase.iter_mut().zip(self.hz) {
            *v = (*v + f * dt).fract();
        }
        let [bass, oct, fifth, air, wide, bell, glass] = self.phase.map(|p| (p * TAU).sin());
        let swell = (self.beat * std::f32::consts::FRAC_PI_4).sin();
        let t = (self.beat * 2.).fract();
        let env = (t * 24.).min(1.) * (-t * 4.6).exp() * (1. - t);
        let accent = if step % 2 == 0 {
            1.
        } else {
            0.32 * (1. - dock)
        };
        let pluck = (bell + 0.18 * glass) * env * accent * 0.042;
        let center = (bass * 0.033 + oct * 0.021 + air * 0.012) * swell;
        let pan = if step % 3 == 0 { 0.28 } else { 0.71 };
        let [l, r] = self.delay[self.idx];
        let out = [
            center + wide * swell * 0.018 + pluck * pan + r * 0.44,
            center + fifth * swell * 0.018 + pluck * (1. - pan) + l * 0.44,
        ];
        self.delay[self.idx] = out;
        self.idx = (self.idx + 1) % self.delay.len();
        self.beat += dt * theme.bpm / 60. * (1. + 0.12 * warp - 0.09 * dock);
        if self.beat >= 4. {
            self.beat -= 4.;
            self.bar = (self.bar + 1) % 48;
        }
        out
    }
}
#[test]
fn cycles_all_themes_in_stereo() {
    let mut score = Score::new(8000);
    let mut stereo = [0.; 3];
    for _ in 0..8000 * 170 {
        let theme = score.bar / 16;
        let [l, r] = score.next(1. / 8000., 0., 0.);
        stereo[theme] += (l - r).abs();
    }
    assert!(stereo.iter().all(|x| *x > 1.));
    assert!(score.bar < 16);
}
