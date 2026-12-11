//! Kompressor und Gate/Expander im Stil der B-Series-Kanaldynamik.
//!
//! Kompressor wie beim Vorbild nach Art des Bus-Kompressors: Spitzenwert-Erkennung und
//! Regelung in der Rückkopplung (der Detektor misst hinter dem Regelglied). Ratio und
//! Release sind gerastet; die Stellung DS macht daraus einen De-Esser (10:1, Sidechain
//! mit Hochpass bei 7 kHz). Gate/Expander mit RMS-Detektor und Hysterese.
//! Pegelbezug: 0 dBu = −18 dBFS.

pub const DBU_TO_DBFS: f64 = -18.0;
/// Hochpass im Sidechain der Stellung DS.
pub const DS_HPF_HZ: f64 = 7000.0;
/// Attack des Kompressors (Zeitkonstante).
pub const COMP_ATTACK_S: f64 = 0.001;
/// Release der Stellung DS.
pub const DS_RELEASE_S: f64 = 0.04;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ratio {
    Out,
    R2,
    R4,
    R10,
    Ds,
}

impl Ratio {
    pub fn value(self) -> f64 {
        match self {
            Ratio::Out => 1.0,
            Ratio::R2 => 2.0,
            Ratio::R4 => 4.0,
            Ratio::R10 | Ratio::Ds => 10.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Release {
    Ds,
    S02,
    S04,
    S08,
    S16,
    Auto,
}

impl Release {
    /// Release-Zeit in Sekunden (AUTO: schneller Anteil).
    pub fn seconds(self) -> f64 {
        match self {
            Release::Ds => DS_RELEASE_S,
            Release::S02 => 0.2,
            Release::S04 => 0.4,
            Release::S08 => 0.8,
            Release::S16 => 1.6,
            Release::Auto => 0.3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompSettings {
    pub ratio: Ratio,
    /// +10 … −20 dBu
    pub threshold_dbu: f64,
    pub release: Release,
    /// 0 … 1
    pub mix: f64,
}

impl Default for CompSettings {
    fn default() -> Self {
        Self { ratio: Ratio::Out, threshold_dbu: 10.0, release: Release::S04, mix: 1.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateSettings {
    /// 0 … 40 dB; 0 = aus
    pub range_db: f64,
    /// −30 … +10 dBu
    pub threshold_dbu: f64,
    /// 0,1 … 1,6 s
    pub release_s: f64,
    /// Haltezeit in Sekunden
    pub hold_s: f64,
    /// Expander 1:2 statt Gate
    pub expander: bool,
}

/// Feste Haltezeit des Gates (das Vorbild hat keinen Hold-Regler).
pub const GATE_HOLD_S: f64 = 0.03;

impl Default for GateSettings {
    fn default() -> Self {
        Self { range_db: 0.0, threshold_dbu: -30.0, release_s: 0.4, hold_s: GATE_HOLD_S, expander: false }
    }
}

pub const GATE_HYST_DB: f64 = 3.0;
pub const EXP_RATIO: f64 = 2.0;
pub const RMS_TAU: f64 = 0.005;
/// AUTO-Release: langsamer Anteil (Aufbau und Rücklauf, Zeitkonstanten).
pub const AUTO_SLOW_ATTACK_S: f64 = 0.5;
pub const AUTO_SLOW_RELEASE_S: f64 = 1.5;

impl CompSettings {
    pub fn active(&self) -> bool {
        self.ratio != Ratio::Out
    }

    /// Statische Kennlinie des eingeschwungenen Regelkreises: Pegel (dBFS) → Verstärkungsänderung (dB, ≤ 0).
    pub fn static_gain(&self, level_db: f64) -> f64 {
        let r = self.ratio.value();
        if r <= 1.0 {
            return 0.0;
        }
        let over = level_db - (self.threshold_dbu + DBU_TO_DBFS);
        (1.0 / r - 1.0) * over.max(0.0)
    }

    /// Eigene Festlegung für AUTO GAIN: gleicht die Absenkung bei −10 dBFS zur Hälfte aus (nicht in Stellung DS).
    pub fn auto_makeup_db(&self) -> f64 {
        if self.ratio == Ratio::Ds { 0.0 } else { -0.5 * self.static_gain(-10.0) }
    }
}

impl GateSettings {
    pub fn active(&self) -> bool {
        self.range_db > 0.01
    }
}

fn coeff(fs: f64, tau: f64) -> f64 {
    if tau <= 0.0 { 0.0 } else { (-1.0 / (tau * fs)).exp() }
}

fn to_db(v: f64) -> f64 {
    if v > 1e-9 { 20.0 * v.log10() } else { -180.0 }
}

#[derive(Clone, Debug)]
pub struct Dynamics {
    fs: f64,
    ms: f64,
    rms_c: f64,
    att_c: f64,
    comp_fast: f64,
    comp_slow: f64,
    comp_gr: f64,
    gate_gr: f64,
    gate_open: bool,
    hold_left: f64,
    pub last_comp_gr: f64,
    pub last_gate_gr: f64,
}

impl Dynamics {
    pub fn new(fs: f64) -> Self {
        Self {
            fs,
            ms: 0.0,
            rms_c: coeff(fs, RMS_TAU),
            att_c: coeff(fs, COMP_ATTACK_S),
            comp_fast: 0.0,
            comp_slow: 0.0,
            comp_gr: 0.0,
            gate_gr: 0.0,
            gate_open: true,
            hold_left: 0.0,
            last_comp_gr: 0.0,
            last_gate_gr: 0.0,
        }
    }

    pub fn reset(&mut self) {
        let fs = self.fs;
        *self = Self::new(fs);
    }

    /// Liefert (Kompressor-, Gate-)Verstärkung (linear) für den aktuellen Abtastwert.
    /// `sc_comp`: Sidechain des Kompressors (in Stellung DS bereits gefiltert), `sc_gate`: Sidechain des Gates.
    #[inline]
    pub fn process(&mut self, sc_comp: f64, sc_gate: f64, comp: &CompSettings, gate: &GateSettings) -> (f64, f64) {
        // Kompressor: Spitzenwert, Messung hinter dem Regelglied (Rückkopplung)
        let r = comp.ratio.value();
        let target = if r > 1.0 {
            let out_db = to_db(sc_comp.abs().min(63.0)) + self.comp_gr;
            let over = out_db - (comp.threshold_dbu + DBU_TO_DBFS);
            -(r - 1.0) * over.max(0.0)
        } else {
            0.0
        };
        if target < self.comp_fast {
            self.comp_fast = self.att_c * self.comp_fast + (1.0 - self.att_c) * target;
        } else {
            let c = coeff(self.fs, comp.release.seconds() / 3.0);
            self.comp_fast = c * self.comp_fast + (1.0 - c) * target;
        }
        if comp.release == Release::Auto && r > 1.0 {
            // Langsamer Anteil: baut sich bei anhaltender Kompression auf und läuft langsam zurück
            let tau = if target < self.comp_slow { AUTO_SLOW_ATTACK_S } else { AUTO_SLOW_RELEASE_S };
            let c = coeff(self.fs, tau);
            self.comp_slow = c * self.comp_slow + (1.0 - c) * target;
            self.comp_gr = self.comp_fast.min(self.comp_slow);
        } else {
            self.comp_slow = 0.0;
            self.comp_gr = self.comp_fast;
        }

        // Gate / Expander: RMS-Detektor
        let x = sc_gate.abs().min(63.0);
        self.ms = self.rms_c * self.ms + (1.0 - self.rms_c) * x * x;
        let rms_db = to_db((2.0 * self.ms).sqrt()); // Sinus-RMS auf Spitzenwert bezogen
        let mut gate_target = 0.0;
        if gate.active() {
            let thr = gate.threshold_dbu + DBU_TO_DBFS;
            if gate.expander {
                if rms_db >= thr {
                    self.hold_left = gate.hold_s;
                } else if self.hold_left > 0.0 {
                    self.hold_left -= 1.0 / self.fs;
                } else {
                    gate_target = ((rms_db - thr) * (EXP_RATIO - 1.0)).max(-gate.range_db);
                }
            } else {
                if rms_db >= thr {
                    self.gate_open = true;
                } else if rms_db < thr - GATE_HYST_DB {
                    self.gate_open = false;
                }
                if self.gate_open {
                    self.hold_left = gate.hold_s;
                } else if self.hold_left > 0.0 {
                    self.hold_left -= 1.0 / self.fs;
                }
                if !self.gate_open && self.hold_left <= 0.0 {
                    gate_target = -gate.range_db;
                }
            }
            let tau = if gate_target > self.gate_gr { 0.0015 } else { gate.release_s / 3.0 };
            let c = coeff(self.fs, tau);
            self.gate_gr = c * self.gate_gr + (1.0 - c) * gate_target;
        } else {
            self.gate_gr = 0.0;
            self.gate_open = true;
        }

        // Ausklingende Restwerte auf 0 setzen (keine Denormals, wieder bitgenau)
        if target == 0.0 && self.comp_gr > -1e-7 {
            self.comp_fast = 0.0;
            self.comp_slow = 0.0;
            self.comp_gr = 0.0;
        }
        if gate_target == 0.0 && self.gate_gr > -1e-7 {
            self.gate_gr = 0.0;
        }
        self.last_comp_gr = self.comp_gr;
        self.last_gate_gr = self.gate_gr;
        let lin = |db: f64| if db == 0.0 { 1.0 } else { 10f64.powf(db.max(-120.0) / 20.0) };
        (lin(self.comp_gr), lin(self.gate_gr))
    }
}
