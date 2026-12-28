// CC0 public-domain-dedicated music, streamed from independent IMA-ADPCM
// blocks. Creator credits, licensing and source hashes: assets/music/README.md.
// Native installers stay self-contained. The browser downloads the same
// immutable compressed data separately to stay below the Workers per-file cap.
#[cfg(any(not(target_arch = "wasm32"), test))]
const EXPLORATION: &[u8] = include_bytes!("../../../../web/assets/music/exploration.wbs");
#[cfg(any(not(target_arch = "wasm32"), test))]
const COMBAT: &[u8] = include_bytes!("../../../../web/assets/music/combat.wbs");
#[cfg(target_arch = "wasm32")]
static WEB_MUSIC: std::sync::OnceLock<[Vec<u8>; 2]> = std::sync::OnceLock::new();

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn install_music(exploration: Vec<u8>, combat: Vec<u8>) -> bool {
    if !valid_asset(&exploration) || !valid_asset(&combat) {
        return false;
    }
    WEB_MUSIC.get_or_init(|| [exploration, combat]);
    true
}
const HEADER: usize = 16;
const BLOCK: usize = 256;
const PACKET: usize = 8 + BLOCK - 1;
const COMBAT_HOLD: f32 = 8.;
const FADE_IN: f32 = 1.8;
const FADE_OUT: f32 = 3.8;

const STEP: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
const INDEX: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn i16_at(b: &[u8], i: usize) -> i16 {
    i16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> usize {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize
}
fn delta(code: u8, predictor: &mut i32, index: &mut i32) -> f32 {
    let step = STEP[*index as usize];
    let mut d = step >> 3;
    if code & 4 != 0 {
        d += step;
    }
    if code & 2 != 0 {
        d += step >> 1;
    }
    if code & 1 != 0 {
        d += step >> 2;
    }
    if code & 8 != 0 {
        *predictor -= d;
    } else {
        *predictor += d;
    }
    *predictor = (*predictor).clamp(-32768, 32767);
    *index = (*index + INDEX[(code & 7) as usize]).clamp(0, 88);
    (*predictor as f32) / 32768.
}
fn valid_asset(bytes: &[u8]) -> bool {
    if bytes.len() < HEADER || bytes.len() > 3_000_000 || &bytes[..4] != b"WBS3"
        || u16::from_le_bytes([bytes[12], bytes[13]]) as usize != BLOCK
    { return false; }
    let rate = u32_at(bytes, 4);
    let frames = u32_at(bytes, 8);
    (8000..=48000).contains(&rate) && frames > 1
        && frames.div_ceil(BLOCK) == (bytes.len() - HEADER) / PACKET
        && (bytes.len() - HEADER) % PACKET == 0
}
struct Track {
    bytes: &'static [u8],
    rate: usize,
    frames: usize,
    cursor: f64,
    loaded: usize,
    decoded: [[f32; 2]; BLOCK],
}
impl Track {
    fn new(bytes: &'static [u8]) -> Self {
        let (rate, frames) = if valid_asset(bytes) {
            (u32_at(bytes, 4), u32_at(bytes, 8))
        } else {
            (24000, 0)
        };
        Self {
            bytes,
            rate,
            frames,
            cursor: 0.,
            loaded: usize::MAX,
            decoded: [[0.; 2]; BLOCK],
        }
    }
    fn decode(&mut self, index: usize) {
        let start = HEADER + index * PACKET;
        let p = &self.bytes[start..start + PACKET];
        let mut predict = [i16_at(p, 0) as i32, i16_at(p, 4) as i32];
        let mut idx = [(p[2] as i32).min(88), (p[6] as i32).min(88)];
        self.decoded[0] = predict.map(|x| x as f32 / 32768.);
        for i in 1..BLOCK {
            let bits = p[7 + i];
            self.decoded[i] = [
                delta(bits & 15, &mut predict[0], &mut idx[0]),
                delta(bits >> 4, &mut predict[1], &mut idx[1]),
            ];
        }
        self.loaded = index;
    }
    fn frame(&mut self, n: usize) -> [f32; 2] {
        let index = n / BLOCK;
        if self.loaded != index {
            self.decode(index);
        }
        self.decoded[n % BLOCK]
    }
    fn reset(&mut self) {
        self.cursor = 0.;
    }
    fn sample(&mut self, dt: f32) -> [f32; 2] {
        if self.frames == 0 {
            return [0.; 2];
        }
        let i = self.cursor as usize;
        let fraction = (self.cursor - i as f64) as f32;
        let a = self.frame(i);
        let b = self.frame((i + 1) % self.frames);
        self.cursor = (self.cursor + self.rate as f64 * dt as f64) % self.frames as f64;
        [
            a[0] + (b[0] - a[0]) * fraction,
            a[1] + (b[1] - a[1]) * fraction,
        ]
    }
}
pub(super) struct Score {
    journey: Track,
    encounter: Track,
    combat_hold: f32,
    blend: f32,
    opening: f32,
}
impl Score {
    pub fn new(_rate: u32) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let (journey, encounter) = (EXPLORATION, COMBAT);
        #[cfg(target_arch = "wasm32")]
        let (journey, encounter) = WEB_MUSIC.get()
            .map(|a| (a[0].as_slice(), a[1].as_slice()))
            .unwrap_or((&[], &[]));
        Self {
            journey: Track::new(journey),
            encounter: Track::new(encounter),
            combat_hold: 0.,
            blend: 0.,
            opening: 0.,
        }
    }
    // Check once per output buffer, never per sample or with a blocking lock.
    // If the pilot starts before the optional downloads finish, FX still work.
    #[cfg(target_arch = "wasm32")]
    pub fn refresh_assets(&mut self) {
        if self.journey.frames == 0 {
            if let Some(assets) = WEB_MUSIC.get() {
                self.journey = Track::new(assets[0].as_slice());
                self.encounter = Track::new(assets[1].as_slice());
                self.opening = 0.;
            }
        }
    }
    pub fn combat_contact(&mut self) {
        self.combat_hold = COMBAT_HOLD;
    }
    pub fn next(&mut self, dt: f32, dock: f32, warp: f32, engaged: bool) -> [f32; 2] {
        if dock > 0.5 || warp > 0.8 {
            self.combat_hold = 0.;
        } else if engaged {
            self.combat_hold = COMBAT_HOLD;
        } else {
            self.combat_hold = (self.combat_hold - dt).max(0.);
        }
        let target = self.combat_hold > 0.;
        if target && self.blend == 0. {
            self.encounter.reset();
        }
        self.blend = if target {
            (self.blend + dt / FADE_IN).min(1.)
        } else {
            (self.blend - dt / FADE_OUT).max(0.)
        };
        self.opening = (self.opening + dt).min(1.2);
        let mix = smooth(self.blend);
        let intro = smooth(self.opening / 1.2);
        // Exploration pauses at its exact sample position only after the
        // encounter is fully audible, and resumes that phrase on return.
        // Constant power-ish smoothstep balance avoids level jumps.
        let a = if mix < 1. {
            self.journey.sample(dt)
        } else {
            [0.; 2]
        };
        let b = if mix > 0. {
            self.encounter.sample(dt)
        } else {
            [0.; 2]
        };
        [
            (a[0] * (1. - mix) + b[0] * mix) * intro,
            (a[1] * (1. - mix) + b[1] * mix) * intro,
        ]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compressed_score_covers_complete_loops_and_has_headroom() {
        for bytes in [EXPLORATION, COMBAT] {
            let mut t = Track::new(bytes);
            assert!(t.frames > 24000 * 35 && t.rate == 24000);
            assert!(bytes.len() < 3_000_000);
            let frames = t.frames;
            let mut peak = 0f32;
            let mut stereo = 0f32;
            let mut energy = 0f64;
            let mut prior = [0.; 2];
            for i in 0..frames {
                let a = t.frame(i);
                assert!(a.iter().all(|x| x.is_finite()));
                peak = peak.max(a[0].abs()).max(a[1].abs());
                stereo += (a[0] - a[1]).abs();
                energy += (a[0] * a[0] + a[1] * a[1]) as f64;
                prior = a;
            }
            let first = t.frame(0);
            assert!((first[0] - prior[0]).abs() < 0.025 && (first[1] - prior[1]).abs() < 0.025);
            assert!(peak < 0.30 && peak > 0.055 && stereo > 100. && energy > 20.);
        }
    }
    #[test]
    fn adaptive_transition_from_shot_to_battle_and_back_resumes_phrase() {
        let rate = 8000;
        let dt = 1. / rate as f32;
        let mut s = Score::new(rate);
        let mut hold_cursor = 0.;
        let mut last = [0.; 2];
        let mut peak = 0f32;
        for i in 0..rate * 34 {
            let sec = i / rate;
            if i == rate * 5 {
                s.combat_contact();
            }
            let a = s.next(
                dt,
                if sec >= 30 { 1. } else { 0. },
                0.,
                (8..14).contains(&sec) || (24..30).contains(&sec),
            );
            for j in 0..2 {
                peak = peak.max((a[j] - last[j]).abs());
            }
            last = a;
            if i == rate * 7 {
                assert!(s.blend > 0.9);
            }
            if i == rate * 12 {
                hold_cursor = s.journey.cursor;
                assert_eq!(s.blend, 1.);
            }
            if i == rate * 18 {
                assert!(s.blend > 0.99);
                assert_eq!(s.journey.cursor, hold_cursor);
            }
            if i == rate * 23 {
                assert!(s.blend > 0. && s.blend < 1.);
            }
        }
        assert!(s.blend < 0.02 && s.combat_hold == 0.);
        assert!(
            s.journey.cursor > hold_cursor && peak < 0.25,
            "peak delta {peak}"
        );
    }
    #[test]
    fn invalid_asset_is_silent() {
        assert!(!valid_asset(&EXPLORATION[..EXPLORATION.len()-1]));
        assert!(!valid_asset(b"WBS3"));
        let mut t = Track::new(b"WBS3");
        assert_eq!(t.sample(1. / 48000.), [0.; 2]);
    }
}
