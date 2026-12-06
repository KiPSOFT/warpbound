#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };

    #[inline]
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    #[inline]
    pub fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    #[inline]
    pub fn scale(self, s: f64) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }

    #[inline]
    pub fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    #[inline]
    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    #[inline]
    pub fn len_sq(self) -> f64 {
        self.dot(self)
    }

    #[inline]
    pub fn len(self) -> f64 {
        self.len_sq().sqrt()
    }

    #[inline]
    pub fn dist(self, o: Self) -> f64 {
        self.sub(o).len()
    }

    #[inline]
    pub fn norm(self) -> Self {
        let l = self.len();
        if l > 1e-9 {
            self.scale(1.0 / l)
        } else {
            Self::new(0.0, 0.0, 1.0)
        }
    }

    #[inline]
    pub fn lerp(self, o: Self, t: f64) -> Self {
        self.scale(1.0 - t).add(o.scale(t))
    }
}

/// Orthonormal ship orientation basis (Right = +X, Up = +Y, Forward = +Z)
#[derive(Clone, Copy, Debug)]
pub struct Basis {
    pub right: Vec3,
    pub up: Vec3,
    pub forward: Vec3,
}

impl Default for Basis {
    fn default() -> Self {
        Self::identity()
    }
}

impl Basis {
    pub const fn identity() -> Self {
        Self {
            right: Vec3::new(1.0, 0.0, 0.0),
            up: Vec3::new(0.0, 1.0, 0.0),
            forward: Vec3::new(0.0, 0.0, 1.0),
        }
    }

    pub fn from_forward(dir: Vec3) -> Self {
        let f = dir.norm();
        let world_up = if f.y.abs() > 0.96 {
            Vec3::new(0.0, 0.0, 1.0)
        } else {
            Vec3::new(0.0, 1.0, 0.0)
        };
        let r = world_up.cross(f).norm();
        let u = f.cross(r).norm();
        Self {
            right: r,
            up: u,
            forward: f,
        }
    }

    /// Yaw around local up axis (positive = turn right)
    pub fn yaw(&mut self, angle: f64) {
        let c = angle.cos();
        let s = angle.sin();
        let new_f = self.forward.scale(c).add(self.right.scale(s));
        let new_r = self.right.scale(c).sub(self.forward.scale(s));
        self.forward = new_f;
        self.right = new_r;
        self.orthonormalize();
    }

    /// Pitch around local right axis (positive = pitch up)
    pub fn pitch(&mut self, angle: f64) {
        let c = angle.cos();
        let s = angle.sin();
        let new_f = self.forward.scale(c).add(self.up.scale(s));
        let new_u = self.up.scale(c).sub(self.forward.scale(s));
        self.forward = new_f;
        self.up = new_u;
        self.orthonormalize();
    }

    /// Roll around local forward axis (positive = roll right)
    pub fn roll(&mut self, angle: f64) {
        let c = angle.cos();
        let s = angle.sin();
        let new_r = self.right.scale(c).sub(self.up.scale(s));
        let new_u = self.up.scale(c).add(self.right.scale(s));
        self.right = new_r;
        self.up = new_u;
        self.orthonormalize();
    }

    pub fn orthonormalize(&mut self) {
        self.forward = self.forward.norm();
        self.right = self.up.cross(self.forward).norm();
        self.up = self.forward.cross(self.right).norm();
    }

    /// Convert world-space delta vector into ship-local coordinates (x=right, y=up, z=forward)
    #[inline]
    pub fn world_to_local(&self, v: Vec3) -> Vec3 {
        Vec3::new(v.dot(self.right), v.dot(self.up), v.dot(self.forward))
    }

    /// Convert ship-local vector into world-space
    #[inline]
    pub fn local_to_world(&self, v: Vec3) -> Vec3 {
        self.right
            .scale(v.x)
            .add(self.up.scale(v.y))
            .add(self.forward.scale(v.z))
    }

    /// Smoothly steer forward vector toward target direction
    pub fn steer_toward(&mut self, target_dir: Vec3, max_turn_rad: f64) {
        let t = target_dir.norm();
        let local = self.world_to_local(t);
        let yaw_err = local.x.atan2(local.z);
        let pitch_err = local.y.atan2((local.x * local.x + local.z * local.z).sqrt());
        let yaw_step = yaw_err.clamp(-max_turn_rad, max_turn_rad);
        let pitch_step = pitch_err.clamp(-max_turn_rad, max_turn_rad);
        self.yaw(yaw_step);
        self.pitch(pitch_step);
        // Gentle horizon stabilization
        let world_up_local = self.world_to_local(Vec3::new(0.0, 1.0, 0.0));
        if self.forward.y.abs() < 0.92 {
            let roll_err = world_up_local.x.atan2(world_up_local.y);
            self.roll((roll_err * 0.25).clamp(-max_turn_rad * 0.5, max_turn_rad * 0.5));
        }
    }

    pub fn heading_deg(&self) -> f64 {
        let mut deg = self.forward.x.atan2(self.forward.z).to_degrees();
        if deg < 0.0 {
            deg += 360.0;
        }
        deg
    }

    pub fn pitch_deg(&self) -> f64 {
        self.forward.y.clamp(-1.0, 1.0).asin().to_degrees()
    }
}

/// Deterministic xorshift64 PRNG for procedural stars, asteroids, mission IDs
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }

    pub fn range(&mut self, min: f64, max: f64) -> f64 {
        min + (max - min) * self.next_f64()
    }
}
