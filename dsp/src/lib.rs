//! Signalverarbeitung des **thisismade CSEQ-B** – Kanalzug im Stil der B-Series-Konsole.
//!
//! Kette: Mic-Pre (Übertrager) → Input → Phase → Filter → EQ ⇄ Dynamik → Width → Fader (VCA) → Output.
//! Eigene digitale Umsetzung nach öffentlich dokumentierten Eigenschaften, keine Schaltungsemulation.

pub mod biquad;
use biquad::{Biquad, Coefs};
pub mod dynamics;
pub mod eq;
pub mod oversampling;

use dynamics::{CompSettings, Dynamics, GateSettings};
use eq::{Eq, EqSettings, FilterSettings, Filters};
use oversampling::Oversampler;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub input_db: f64,
    /// Mic-Pre (Übertrager-Sättigung) ein
    pub pre_on: bool,
    /// +20 … +70 dB; +20 = sauber. Pegelkompensiert: bestimmt nur die Sättigung.
    pub mic_db: f64,
    pub phase_invert: bool,
    pub filters: FilterSettings,
    pub flt_to_sc: bool,
    pub eq: EqSettings,
    pub eq_in: bool,
    pub eq_to_sc: bool,
    pub comp: CompSettings,
    pub gate: GateSettings,
    pub dyn_in: bool,
    pub dyn_pre_eq: bool,
    pub ext_sc: bool,
    /// Sidechain abhören
    pub sc_listen: bool,
    /// Fader −40 … +12 dB; über 0 dB zunehmend VCA-Sättigung
    pub fader_db: f64,
    pub output_db: f64,
    /// 0 … 2 (1 = unverändert)
    pub width: f64,
    pub auto_gain: bool,
    pub bypass: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            input_db: 0.0,
            pre_on: false,
            mic_db: MIC_MIN_DB,
            phase_invert: false,
            filters: FilterSettings::default(),
            flt_to_sc: false,
            eq: EqSettings::default(),
            eq_in: true,
            eq_to_sc: false,
            comp: CompSettings::default(),
            gate: GateSettings::default(),
            dyn_in: true,
            dyn_pre_eq: false,
            ext_sc: false,
            sc_listen: false,
            fader_db: 0.0,
            output_db: 0.0,
            width: 1.0,
            auto_gain: false,
            bypass: false,
        }
    }
}

#[inline]
fn db_to_lin(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

pub const MIC_MIN_DB: f64 = 20.0;
pub const MIC_MAX_DB: f64 = 70.0;
pub const FADER_MAX_DB: f64 = 12.0;
/// Unterhalb dieser Frequenz sättigt der Übertrager früher.
pub const PRE_LF_HZ: f64 = 120.0;

impl Settings {
    /// Aussteuerung der Vorstufe 0 … 1 (0 = sauber).
    pub fn pre_drive(&self) -> f64 {
        if self.pre_on { ((self.mic_db - MIC_MIN_DB) / (MIC_MAX_DB - MIC_MIN_DB)).clamp(0.0, 1.0) } else { 0.0 }
    }
    /// Anteil der VCA-Sättigung 0 … 1 (nur über 0 dB Fader).
    pub fn vca_amount(&self) -> f64 {
        (self.fader_db / FADER_MAX_DB).clamp(0.0, 1.0)
    }
}

/// Übertrager-Kennlinie: weiche, leicht unsymmetrische Sättigung (gerade und ungerade Obertöne),
/// Kleinsignal-Verstärkung 1.
#[inline]
pub fn pre_shape(x: f64, drive: f64) -> f64 {
    if drive <= 0.0 {
        return x;
    }
    let k = drive * 2.5;
    let b = 0.15;
    let tb = (k * b).tanh();
    ((k * (x + b)).tanh() - tb) / (k * (1.0 - tb * tb))
}

/// VCA-Kennlinie des Faders: symmetrische weiche Begrenzung (ungerade Obertöne), Kleinsignal-Verstärkung 1.
#[inline]
pub fn vca_shape(x: f64, amount: f64) -> f64 {
    if amount <= 0.0 {
        return x;
    }
    let k = 0.5;
    x + amount * ((k * x).tanh() / k - x)
}

#[derive(Clone, Debug)]
struct Strip {
    fs: f64,
    filt: [Filters; 2],
    filt_sc: [Filters; 2],
    eq: [Eq; 2],
    eq_sc: [Eq; 2],
    ds_hp: [Biquad; 2],
    pre_lp: [f64; 2],
    pre_a: f64,
    dynamics: Dynamics,
    in_gain: f64,
    fader_gain: f64,
    out_gain: f64,
    pre_sat: f64,
}

impl Strip {
    fn new(fs: f64) -> Self {
        Self {
            fs,
            filt: [Filters::default(); 2],
            filt_sc: [Filters::default(); 2],
            eq: [Eq::default(); 2],
            eq_sc: [Eq::default(); 2],
            ds_hp: [Biquad::with(Coefs::hp2(fs, dynamics::DS_HPF_HZ, std::f64::consts::FRAC_1_SQRT_2)); 2],
            pre_lp: [0.0; 2],
            pre_a: 1.0 - (-2.0 * std::f64::consts::PI * PRE_LF_HZ / fs).exp(),
            dynamics: Dynamics::new(fs),
            in_gain: 1.0,
            fader_gain: 1.0,
            out_gain: 1.0,
            pre_sat: 0.0,
        }
    }

    fn update(&mut self, s: &Settings, coefs: bool) {
        if coefs {
            for f in self.filt.iter_mut().chain(self.filt_sc.iter_mut()) {
                f.update(self.fs, &s.filters);
            }
            for e in self.eq.iter_mut().chain(self.eq_sc.iter_mut()) {
                e.update(self.fs, &s.eq);
            }
        }
        self.in_gain = db_to_lin(s.input_db);
        self.fader_gain = db_to_lin(s.fader_db);
        let makeup = if s.auto_gain && s.dyn_in { s.comp.auto_makeup_db() } else { 0.0 };
        self.out_gain = db_to_lin(s.output_db + makeup);
    }

    fn reset(&mut self) {
        for f in self.filt.iter_mut().chain(self.filt_sc.iter_mut()) {
            f.reset();
        }
        for e in self.eq.iter_mut().chain(self.eq_sc.iter_mut()) {
            e.reset();
        }
        for b in self.ds_hp.iter_mut() {
            b.reset();
        }
        self.pre_lp = [0.0; 2];
        self.dynamics.reset();
    }

    fn sanitize(&mut self) {
        for f in self.filt.iter_mut().chain(self.filt_sc.iter_mut()) {
            f.sanitize();
        }
        for e in self.eq.iter_mut().chain(self.eq_sc.iter_mut()) {
            e.sanitize();
        }
        for b in self.ds_hp.iter_mut() {
            b.sanitize();
        }
        if !self.pre_lp[0].is_finite() || !self.pre_lp[1].is_finite() {
            self.pre_lp = [0.0; 2];
        }
    }

    #[inline]
    fn frame(&mut self, s: &Settings, x: [f64; 2], ext: [f64; 2], ch: usize) -> [f64; 2] {
        let mut a = [0.0; 2];
        let drive = s.pre_drive();
        for c in 0..ch {
            let mut v = x[c];
            if drive > 0.0 {
                // Übertrager: tiefe Frequenzen werden stärker ausgesteuert, Kleinsignal bleibt unverändert
                self.pre_lp[c] += self.pre_a * (v - self.pre_lp[c]);
                let lf = 1.5 * drive * self.pre_lp[c];
                let y = pre_shape(v + lf, drive) - lf;
                self.pre_sat = self.pre_sat.max((y - v).abs());
                v = y;
            }
            v *= self.in_gain;
            if s.phase_invert {
                v = -v;
            }
            if !s.flt_to_sc {
                v = self.filt[c].process(v);
            }
            a[c] = v;
        }
        let eq_audio = s.eq_in && !s.eq_to_sc;
        if eq_audio && !s.dyn_pre_eq {
            for c in 0..ch {
                a[c] = self.eq[c].process(a[c]);
            }
        }
        if s.dyn_in {
            let ds = s.comp.ratio == dynamics::Ratio::Ds;
            let mut det_comp: f64 = 0.0;
            let mut det_gate: f64 = 0.0;
            let mut listen = [0.0; 2];
            for c in 0..ch {
                let mut v = if s.ext_sc { ext[c] } else { a[c] };
                if s.flt_to_sc {
                    v = self.filt_sc[c].process(v);
                }
                if s.eq_in && s.eq_to_sc {
                    v = self.eq_sc[c].process(v);
                }
                det_gate = det_gate.max(v.abs());
                let vc = if ds { self.ds_hp[c].process(v) } else { v };
                det_comp = det_comp.max(vc.abs());
                listen[c] = vc;
            }
            let (cg, gg) = self.dynamics.process(det_comp, det_gate, &s.comp, &s.gate);
            if s.sc_listen {
                a = listen;
            } else {
                let mix = s.comp.mix.clamp(0.0, 1.0);
                let cmix = 1.0 - mix + mix * cg;
                for c in 0..ch {
                    a[c] *= cmix * gg;
                }
            }
        }
        if eq_audio && s.dyn_pre_eq {
            for c in 0..ch {
                a[c] = self.eq[c].process(a[c]);
            }
        }
        if ch == 2 && s.width != 1.0 {
            let m = 0.5 * (a[0] + a[1]);
            let d = 0.5 * (a[0] - a[1]) * s.width;
            a = [m + d, m - d];
        }
        let vca = s.vca_amount();
        for v in a.iter_mut().take(ch) {
            *v = vca_shape(*v * self.fader_gain, vca) * self.out_gain;
        }
        a
    }
}

/// Messwerte eines Blocks.
#[derive(Clone, Copy, Debug, Default)]
pub struct Meters {
    /// stärkste Kompressor-Absenkung im Block (dB, ≥ 0)
    pub comp_gr_db: f64,
    /// stärkste Gate-Absenkung im Block (dB, ≥ 0)
    pub gate_gr_db: f64,
    /// größte Abweichung durch die Vorstufe im Block (linear, bezogen auf Vollaussteuerung)
    pub pre_sat: f64,
}

/// Komplette Verarbeitung mit Überabtastung, Bypass und Latenzausgleich.
#[derive(Clone, Debug)]
pub struct Processor {
    fs: f64,
    factor: usize,
    settings: Settings,
    strip: Strip,
    os_main: [Oversampler; 2],
    os_sc: [Oversampler; 2],
    meters: Meters,
}

impl Processor {
    pub fn new(fs: f64, factor: usize) -> Self {
        let factor = match factor {
            2 => 2,
            4 => 4,
            _ => 1,
        };
        let s = Settings::default();
        let mut p = Self {
            fs,
            factor,
            settings: s,
            strip: Strip::new(fs * factor as f64),
            os_main: [Oversampler::new(factor), Oversampler::new(factor)],
            os_sc: [Oversampler::new(factor), Oversampler::new(factor)],
            meters: Meters::default(),
        };
        p.strip.update(&s, true);
        p
    }

    pub fn sample_rate(&self) -> f64 {
        self.fs
    }
    pub fn factor(&self) -> usize {
        self.factor
    }
    pub fn latency(&self) -> usize {
        Oversampler::latency(self.factor)
    }
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn set(&mut self, s: &Settings) {
        let coefs = s.filters != self.settings.filters || s.eq != self.settings.eq;
        self.settings = *s;
        self.strip.update(s, coefs);
    }

    pub fn reset(&mut self) {
        self.strip.reset();
        for o in self.os_main.iter_mut().chain(self.os_sc.iter_mut()) {
            o.reset();
        }
        self.meters = Meters::default();
    }

    /// Messwerte seit dem letzten Aufruf holen und zurücksetzen.
    pub fn take_meters(&mut self) -> Meters {
        std::mem::take(&mut self.meters)
    }

    /// Ein Abtastwert (Grundrate). `ch` = 1 (mono) oder 2 (stereo).
    #[inline]
    pub fn frame(&mut self, x: [f64; 2], ext: [f64; 2], ch: usize) -> [f64; 2] {
        let ch = ch.clamp(1, 2);
        let clean = |v: f64| if v.is_finite() { v.clamp(-64.0, 64.0) } else { 0.0 };
        let x = [clean(x[0]), clean(x[1])];
        let ext = [clean(ext[0]), clean(ext[1])];
        let s = self.settings;
        let n = self.factor;
        let mut up = [[0.0f64; 4]; 2];
        let mut up_sc = [[0.0f64; 4]; 2];
        for c in 0..ch {
            self.os_main[c].up(x[c], &mut up[c]);
            if s.ext_sc {
                self.os_sc[c].up(ext[c], &mut up_sc[c]);
            }
        }
        if !s.bypass {
            for i in 0..n {
                let y = self.strip.frame(&s, [up[0][i], up[1][i]], [up_sc[0][i], up_sc[1][i]], ch);
                for c in 0..ch {
                    up[c][i] = y[c];
                }
                self.meters.comp_gr_db = self.meters.comp_gr_db.max(-self.strip.dynamics.last_comp_gr);
                self.meters.gate_gr_db = self.meters.gate_gr_db.max(-self.strip.dynamics.last_gate_gr);
                self.meters.pre_sat = self.meters.pre_sat.max(std::mem::take(&mut self.strip.pre_sat));
            }
        }
        let mut out = [0.0; 2];
        for c in 0..ch {
            out[c] = self.os_main[c].down(&up[c]);
            if !out[c].is_finite() {
                out[c] = 0.0;
                self.strip.sanitize();
            }
        }
        out
    }
}
