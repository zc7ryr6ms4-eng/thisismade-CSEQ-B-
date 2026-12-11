//! Filter und 4-Band-EQ im Stil des B-Series-Kanalzugs.
//!
//! Grundlage sind die öffentlich dokumentierten Eigenschaften:
//! Hoch- und Tiefpass mit je 12 dB/Okt., zwei Kuhschwanz-/Glockenbänder (HF, LF) und
//! zwei voll parametrische Mittenbänder mit konstanter Bandbreite: die eingestellte Güte
//! gilt unabhängig von der Verstärkung.

use crate::biquad::{Biquad, Coefs};

pub const HPF_MIN: f64 = 16.0;
pub const HPF_MAX: f64 = 350.0;
pub const LPF_MIN: f64 = 3000.0;
pub const LPF_MAX: f64 = 22000.0;
pub const EQ_RANGE_DB: f64 = 15.0;

/// Kuhschwanz-Güte: Butterworth, runder Verlauf ohne Gegenwelle.
pub const SHELF_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// Güte der HF/LF-Glocke (BELL).
pub const BELL_Q: f64 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterSettings {
    /// Hochpass-Eckfrequenz; am Linksanschlag (≤ HPF_MIN) aus.
    pub hpf_hz: f64,
    /// Tiefpass-Eckfrequenz; am Rechtsanschlag (≥ LPF_MAX) aus.
    pub lpf_hz: f64,
}

impl Default for FilterSettings {
    fn default() -> Self {
        Self { hpf_hz: HPF_MIN, lpf_hz: LPF_MAX }
    }
}

impl FilterSettings {
    pub fn hpf_on(&self) -> bool {
        self.hpf_hz > HPF_MIN + 0.01
    }
    pub fn lpf_on(&self) -> bool {
        self.lpf_hz < LPF_MAX - 0.5
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqSettings {
    pub hf_gain: f64,
    pub hf_freq: f64,
    pub hf_bell: bool,
    pub hmf_gain: f64,
    pub hmf_freq: f64,
    pub hmf_q: f64,
    pub lmf_gain: f64,
    pub lmf_freq: f64,
    pub lmf_q: f64,
    pub lf_gain: f64,
    pub lf_freq: f64,
    pub lf_bell: bool,
}

impl Default for EqSettings {
    fn default() -> Self {
        Self {
            hf_gain: 0.0,
            hf_freq: 8000.0,
            hf_bell: false,
            hmf_gain: 0.0,
            hmf_freq: 2000.0,
            hmf_q: 1.0,
            lmf_gain: 0.0,
            lmf_freq: 600.0,
            lmf_q: 1.0,
            lf_gain: 0.0,
            lf_freq: 100.0,
            lf_bell: false,
        }
    }
}

impl EqSettings {
    /// Koeffizienten der vier Bänder (HF, HMF, LMF, LF).
    pub fn coefs(&self, fs: f64) -> [Coefs; 4] {
        let hf = if self.hf_bell {
            Coefs::peak(fs, self.hf_freq, BELL_Q, self.hf_gain)
        } else {
            Coefs::high_shelf(fs, self.hf_freq, SHELF_Q, self.hf_gain)
        };
        let hmf = Coefs::peak(fs, self.hmf_freq, self.hmf_q, self.hmf_gain);
        let lmf = Coefs::peak(fs, self.lmf_freq, self.lmf_q, self.lmf_gain);
        let lf = if self.lf_bell {
            Coefs::peak(fs, self.lf_freq, BELL_Q, self.lf_gain)
        } else {
            Coefs::low_shelf(fs, self.lf_freq, SHELF_Q, self.lf_gain)
        };
        [hf, hmf, lmf, lf]
    }
}

/// Hochpass und Tiefpass, je 2. Ordnung Butterworth (12 dB/Okt.).
#[derive(Clone, Copy, Debug, Default)]
pub struct Filters {
    hp: Biquad,
    lp: Biquad,
    hpf_on: bool,
    lpf_on: bool,
}

impl Filters {
    pub fn update(&mut self, fs: f64, s: &FilterSettings) {
        self.hpf_on = s.hpf_on();
        self.lpf_on = s.lpf_on();
        self.hp.c = Coefs::hp2(fs, s.hpf_hz, std::f64::consts::FRAC_1_SQRT_2);
        self.lp.c = Coefs::lp2(fs, s.lpf_hz, std::f64::consts::FRAC_1_SQRT_2);
    }

    #[inline]
    pub fn process(&mut self, mut x: f64) -> f64 {
        if self.hpf_on {
            x = self.hp.process(x);
        }
        if self.lpf_on {
            x = self.lp.process(x);
        }
        x
    }

    pub fn reset(&mut self) {
        self.hp.reset();
        self.lp.reset();
    }

    pub fn sanitize(&mut self) {
        self.hp.sanitize();
        self.lp.sanitize();
    }

    /// Betrag des Frequenzgangs (für Tests und die EQ-Kurve).
    pub fn magnitude(&self, fs: f64, f: f64) -> f64 {
        let mut m = 1.0;
        if self.hpf_on {
            m *= self.hp.c.magnitude(fs, f);
        }
        if self.lpf_on {
            m *= self.lp.c.magnitude(fs, f);
        }
        m
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Eq {
    bands: [Biquad; 4],
}

impl Eq {
    pub fn update(&mut self, fs: f64, s: &EqSettings) {
        for (b, c) in self.bands.iter_mut().zip(s.coefs(fs)) {
            b.c = c;
        }
    }

    #[inline]
    pub fn process(&mut self, mut x: f64) -> f64 {
        for b in self.bands.iter_mut() {
            if !b.c.is_identity() {
                x = b.process(x);
            }
        }
        x
    }

    pub fn reset(&mut self) {
        for b in self.bands.iter_mut() {
            b.reset();
        }
    }

    pub fn sanitize(&mut self) {
        for b in self.bands.iter_mut() {
            b.sanitize();
        }
    }

    pub fn magnitude(&self, fs: f64, f: f64) -> f64 {
        self.bands.iter().map(|b| b.c.magnitude(fs, f)).product()
    }
}
