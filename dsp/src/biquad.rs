//! Biquad-Filter (Transposed Direct Form II) mit Koeffizienten nach RBJ-Audio-EQ-Cookbook.

use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coefs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl Default for Coefs {
    fn default() -> Self {
        Self::identity()
    }
}

fn clamp_f(fs: f64, f: f64) -> f64 {
    f.clamp(1.0, fs * 0.49)
}

impl Coefs {
    pub const fn identity() -> Self {
        Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 }
    }

    pub fn is_identity(&self) -> bool {
        *self == Self::identity()
    }

    fn norm(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 }
    }

    /// Hochpass 1. Ordnung (bilinear, vorverzerrt).
    pub fn hp1(fs: f64, f: f64) -> Self {
        let k = (PI * clamp_f(fs, f) / fs).tan();
        let b0 = 1.0 / (1.0 + k);
        Self { b0, b1: -b0, b2: 0.0, a1: (k - 1.0) / (k + 1.0), a2: 0.0 }
    }

    /// Tiefpass 1. Ordnung (bilinear, vorverzerrt).
    pub fn lp1(fs: f64, f: f64) -> Self {
        let k = (PI * clamp_f(fs, f) / fs).tan();
        let b0 = k / (1.0 + k);
        Self { b0, b1: b0, b2: 0.0, a1: (k - 1.0) / (k + 1.0), a2: 0.0 }
    }

    pub fn lp2(fs: f64, f: f64, q: f64) -> Self {
        let w = 2.0 * PI * clamp_f(fs, f) / fs;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        Self::norm((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }

    pub fn hp2(fs: f64, f: f64, q: f64) -> Self {
        let w = 2.0 * PI * clamp_f(fs, f) / fs;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        Self::norm((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }

    pub fn peak(fs: f64, f: f64, q: f64, gain_db: f64) -> Self {
        if gain_db == 0.0 {
            return Self::identity();
        }
        let a = 10f64.powf(gain_db / 40.0);
        let w = 2.0 * PI * clamp_f(fs, f) / fs;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        Self::norm(1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a)
    }

    pub fn low_shelf(fs: f64, f: f64, q: f64, gain_db: f64) -> Self {
        if gain_db == 0.0 {
            return Self::identity();
        }
        let a = 10f64.powf(gain_db / 40.0);
        let w = 2.0 * PI * clamp_f(fs, f) / fs;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        let sa = 2.0 * a.sqrt() * al;
        Self::norm(
            a * ((a + 1.0) - (a - 1.0) * c + sa),
            2.0 * a * ((a - 1.0) - (a + 1.0) * c),
            a * ((a + 1.0) - (a - 1.0) * c - sa),
            (a + 1.0) + (a - 1.0) * c + sa,
            -2.0 * ((a - 1.0) + (a + 1.0) * c),
            (a + 1.0) + (a - 1.0) * c - sa,
        )
    }

    pub fn high_shelf(fs: f64, f: f64, q: f64, gain_db: f64) -> Self {
        if gain_db == 0.0 {
            return Self::identity();
        }
        let a = 10f64.powf(gain_db / 40.0);
        let w = 2.0 * PI * clamp_f(fs, f) / fs;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        let sa = 2.0 * a.sqrt() * al;
        Self::norm(
            a * ((a + 1.0) + (a - 1.0) * c + sa),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
            a * ((a + 1.0) + (a - 1.0) * c - sa),
            (a + 1.0) - (a - 1.0) * c + sa,
            2.0 * ((a - 1.0) - (a + 1.0) * c),
            (a + 1.0) - (a - 1.0) * c - sa,
        )
    }

    /// Betrag des Frequenzgangs bei `f` (linear).
    pub fn magnitude(&self, fs: f64, f: f64) -> f64 {
        let w = 2.0 * PI * f / fs;
        let (s1, c1) = (-w).sin_cos();
        let (s2, c2) = (-2.0 * w).sin_cos();
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = self.b1 * s1 + self.b2 * s2;
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = self.a1 * s1 + self.a2 * s2;
        ((nr * nr + ni * ni) / (dr * dr + di * di)).sqrt()
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    pub c: Coefs,
    z1: f64,
    z2: f64,
}

impl Biquad {
    pub fn with(c: Coefs) -> Self {
        Self { c, z1: 0.0, z2: 0.0 }
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let c = &self.c;
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Zustände bei extremen Werten (NaN/Inf) zurücksetzen.
    #[inline]
    pub fn sanitize(&mut self) {
        if !self.z1.is_finite() || !self.z2.is_finite() {
            self.reset();
        }
    }
}
