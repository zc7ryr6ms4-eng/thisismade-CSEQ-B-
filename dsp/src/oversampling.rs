//! Überabtastung 2x / 4x mit linearphasigen Halbband-FIR-Filtern (Kaiser-Fenster).

use std::f64::consts::PI;

pub const STAGE1_TAPS: usize = 95; // Verzögerung 47 Takte bei 2x → 47 Grundtakte (hin + zurück)
pub const STAGE2_TAPS: usize = 33; // Verzögerung 16 Takte bei 4x → 8 Grundtakte (hin + zurück)

fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let h = x / 2.0;
    for k in 1..50 {
        term *= (h / k as f64).powi(2);
        sum += term;
        if term < 1e-14 * sum {
            break;
        }
    }
    sum
}

/// Halbband-Tiefpass (Grenze bei einem Viertel der hohen Abtastrate), Summe der Koeffizienten = 1.
pub fn halfband(taps: usize, beta: f64) -> Vec<f64> {
    let m = (taps - 1) as f64 / 2.0;
    let mut h: Vec<f64> = (0..taps)
        .map(|n| {
            let t = n as f64 - m;
            let sinc = if t == 0.0 { 1.0 } else { (PI * t / 2.0).sin() / (PI * t / 2.0) };
            let r = t / m;
            let w = bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / bessel_i0(beta);
            0.5 * sinc * w
        })
        .collect();
    let s: f64 = h.iter().sum();
    for v in h.iter_mut() {
        *v /= s;
    }
    h
}

#[derive(Clone, Debug)]
struct Fir {
    h: Vec<f64>,
    buf: Vec<f64>,
    pos: usize,
}

impl Fir {
    fn new(h: Vec<f64>) -> Self {
        let n = h.len();
        Self { h, buf: vec![0.0; n * 2], pos: 0 }
    }
    #[inline]
    fn push(&mut self, x: f64) {
        let n = self.h.len();
        self.pos = if self.pos == 0 { n - 1 } else { self.pos - 1 };
        self.buf[self.pos] = x;
        self.buf[self.pos + n] = x;
    }
    #[inline]
    fn out(&self) -> f64 {
        let n = self.h.len();
        let b = &self.buf[self.pos..self.pos + n];
        let mut acc = 0.0;
        for i in 0..n {
            acc += self.h[i] * b[i];
        }
        acc
    }
    fn reset(&mut self) {
        self.buf.iter_mut().for_each(|v| *v = 0.0);
    }
}

#[derive(Clone, Debug)]
struct Stage {
    up: Fir,
    down: Fir,
}

impl Stage {
    fn new(taps: usize) -> Self {
        let h = halfband(taps, 8.0);
        Self { up: Fir::new(h.clone()), down: Fir::new(h) }
    }
    #[inline]
    fn upsample(&mut self, x: f64) -> [f64; 2] {
        self.up.push(2.0 * x);
        let a = self.up.out();
        self.up.push(0.0);
        let b = self.up.out();
        [a, b]
    }
    #[inline]
    fn downsample(&mut self, x: [f64; 2]) -> f64 {
        // Ausgabe auf dem geraden Takt: ganzzahlige Gesamtverzögerung
        self.down.push(x[0]);
        let y = self.down.out();
        self.down.push(x[1]);
        y
    }
    fn reset(&mut self) {
        self.up.reset();
        self.down.reset();
    }
}

/// Überabtastung eines Kanals. `factor` 1, 2 oder 4.
#[derive(Clone, Debug)]
pub struct Oversampler {
    pub factor: usize,
    s1: Stage,
    s2: Stage,
}

impl Oversampler {
    pub fn new(factor: usize) -> Self {
        Self { factor: factor.clamp(1, 4), s1: Stage::new(STAGE1_TAPS), s2: Stage::new(STAGE2_TAPS) }
    }

    /// Latenz in Grundtakten.
    pub fn latency(factor: usize) -> usize {
        match factor {
            2 => (STAGE1_TAPS - 1) / 2,
            4 => (STAGE1_TAPS - 1) / 2 + (STAGE2_TAPS - 1) / 4,
            _ => 0,
        }
    }

    pub fn reset(&mut self) {
        self.s1.reset();
        self.s2.reset();
    }

    /// Ein Grundtakt hoch: schreibt `factor` Werte nach `out`.
    #[inline]
    pub fn up(&mut self, x: f64, out: &mut [f64; 4]) {
        match self.factor {
            2 => {
                let a = self.s1.upsample(x);
                out[0] = a[0];
                out[1] = a[1];
            }
            4 => {
                let a = self.s1.upsample(x);
                let b = self.s2.upsample(a[0]);
                let c = self.s2.upsample(a[1]);
                *out = [b[0], b[1], c[0], c[1]];
            }
            _ => out[0] = x,
        }
    }

    /// `factor` Werte zurück auf einen Grundtakt.
    #[inline]
    pub fn down(&mut self, v: &[f64; 4]) -> f64 {
        match self.factor {
            2 => self.s1.downsample([v[0], v[1]]),
            4 => {
                let a = self.s2.downsample([v[0], v[1]]);
                let b = self.s2.downsample([v[2], v[3]]);
                self.s1.downsample([a, b])
            }
            _ => v[0],
        }
    }
}
