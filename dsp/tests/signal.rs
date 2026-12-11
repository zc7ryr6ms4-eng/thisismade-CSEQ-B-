//! Signalprüfungen des CSEQ-B-Klangteils.
#![allow(clippy::needless_range_loop)]

use cseq_dsp::biquad::Coefs;
use cseq_dsp::dynamics::{CompSettings, GateSettings, Ratio, Release, DBU_TO_DBFS};
use cseq_dsp::eq::{EqSettings, FilterSettings, Filters, Eq};
use cseq_dsp::oversampling::{halfband, Oversampler};
use cseq_dsp::{Processor, Settings};
use std::f64::consts::PI;

const RATES: [f64; 4] = [44100.0, 48000.0, 96000.0, 192000.0];

fn db(x: f64) -> f64 {
    20.0 * x.log10()
}

fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a:.4} statt {b:.4} (±{tol})");
}

/// Pegel (dB) eines Sinus nach der Verarbeitung, eingeschwungen gemessen.
fn sine_gain(p: &mut Processor, f: f64, amp: f64, ch: usize) -> f64 {
    let fs = p.sample_rate();
    let n_settle = (fs * 0.5) as usize;
    let n = (fs * 0.2) as usize;
    let mut acc_in = 0.0;
    let mut acc_out = 0.0;
    for i in 0..(n_settle + n) {
        let x = amp * (2.0 * PI * f * i as f64 / fs).sin();
        let y = p.frame([x, x], [0.0; 2], ch);
        if i >= n_settle {
            acc_in += x * x;
            acc_out += y[0] * y[0];
        }
    }
    10.0 * (acc_out / acc_in).log10()
}

fn proc_with(fs: f64, os: usize, f: impl FnOnce(&mut Settings)) -> Processor {
    let mut s = Settings::default();
    f(&mut s);
    let mut p = Processor::new(fs, os);
    p.set(&s);
    p
}

// ---------- Grundsätzliches ----------

#[test]
fn neutral_is_bit_exact() {
    for fs in RATES {
        let mut p = Processor::new(fs, 1);
        for i in 0..5000 {
            let x = ((i * 7919) % 2000) as f64 / 1000.0 - 1.0;
            let y = p.frame([x, -x * 0.5], [0.0; 2], 2);
            assert_eq!(y[0], x);
            assert_eq!(y[1], -x * 0.5);
        }
    }
}

#[test]
fn bypass_is_bit_exact_without_oversampling() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.bypass = true;
        s.eq.hf_gain = 10.0;
        s.comp.ratio = Ratio::R10;
        s.comp.threshold_dbu = -20.0;
    });
    for i in 0..2000 {
        let x = (i as f64 * 0.013).sin() * 0.9;
        assert_eq!(p.frame([x, x], [0.0; 2], 2)[0], x);
    }
}

#[test]
fn nan_and_inf_are_removed() {
    let mut p = proc_with(48000.0, 2, |s| {
        s.eq.lf_gain = 6.0;
        s.comp.ratio = Ratio::R4;
        s.comp.threshold_dbu = -10.0;
    });
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let y = p.frame([v, v], [0.0; 2], 2);
        assert!(y[0].is_finite() && y[1].is_finite());
    }
    let mut last = 0.0;
    for i in 0..48000 {
        last = p.frame([(i as f64 * 0.05).sin() * 0.1; 2], [0.0; 2], 2)[0];
    }
    assert!(last.is_finite());
}

// ---------- Filter ----------

#[test]
fn hpf_is_12db_per_octave_butterworth() {
    for fs in RATES {
        let mut f = Filters::default();
        f.update(fs, &FilterSettings { hpf_hz: 100.0, lpf_hz: 22000.0 });
        close(db(f.magnitude(fs, 100.0)), -3.01, 0.05, "HPF −3 dB bei fc");
        close(db(f.magnitude(fs, 25.0)), -24.1, 0.3, "HPF 2 Oktaven darunter");
        close(db(f.magnitude(fs, 2000.0)), 0.0, 0.01, "HPF Durchlass");
    }
}

#[test]
fn lpf_is_12db_per_octave() {
    for fs in [192000.0] {
        let mut f = Filters::default();
        f.update(fs, &FilterSettings { hpf_hz: 16.0, lpf_hz: 3000.0 });
        close(db(f.magnitude(fs, 3000.0)), -3.01, 0.05, "LPF −3 dB bei fc");
        close(db(f.magnitude(fs, 12000.0)), -24.1, 0.6, "LPF 2 Oktaven darüber");
        close(db(f.magnitude(fs, 200.0)), 0.0, 0.01, "LPF Durchlass");
    }
}

#[test]
fn filters_off_at_end_stops() {
    let s = FilterSettings::default();
    assert!(!s.hpf_on() && !s.lpf_on());
}

// ---------- EQ ----------

#[test]
fn eq_band_gains_at_centre() {
    for fs in RATES {
        for g in [-15.0, -6.0, 3.0, 15.0] {
            let s = EqSettings { hmf_gain: g, hmf_freq: 2000.0, lmf_gain: 0.0, ..Default::default() };
            let mut e = Eq::default();
            e.update(fs, &s);
            close(db(e.magnitude(fs, 2000.0)), g, 0.01, "HMF Mitte");
            let s = EqSettings { lmf_gain: g, lmf_freq: 300.0, ..Default::default() };
            e.update(fs, &s);
            close(db(e.magnitude(fs, 300.0)), g, 0.01, "LMF Mitte");
        }
    }
}

#[test]
fn shelves_reach_full_gain() {
    let fs = 96000.0;
    let s = EqSettings { lf_gain: 12.0, lf_freq: 100.0, hf_gain: -9.0, hf_freq: 8000.0, ..Default::default() };
    let mut e = Eq::default();
    e.update(fs, &s);
    close(db(e.magnitude(fs, 15.0)), 12.0, 0.3, "LF Kuhschwanz unten");
    close(db(e.magnitude(fs, 40000.0)), -9.0, 0.5, "HF Kuhschwanz oben");
    close(db(e.magnitude(fs, 1000.0)), 0.0, 0.6, "Mitte fast unverändert");
}

#[test]
fn mid_bands_have_constant_q() {
    // Konstante Güte: die Breite bei halber Verstärkung (in dB) bleibt bei 3 und 15 dB nahezu gleich
    let fs = 96000.0;
    let bw = |g: f64| {
        let s = EqSettings { hmf_gain: g, hmf_freq: 1000.0, hmf_q: 1.0, ..Default::default() };
        let c = s.coefs(fs)[1];
        let c_ref = Coefs::peak(fs, 1000.0, 1.0, g);
        assert_eq!(c, c_ref, "Güte unabhängig von der Verstärkung");
        let mut lo = 1000.0;
        while db(c.magnitude(fs, lo)) > g / 2.0 {
            lo /= 1.001;
        }
        2.0 * (1000.0f64 / lo).log2()
    };
    let (a, b) = (bw(3.0), bw(15.0));
    assert!((a / b - 1.0).abs() < 0.25, "Breite {a} und {b} Oktaven");
}

#[test]
fn shelves_have_no_overshoot() {
    let fs = 96000.0;
    let c = EqSettings { lf_gain: 12.0, lf_freq: 100.0, ..Default::default() }.coefs(fs)[3];
    let mut f = 20.0;
    while f < 20000.0 {
        let m = db(c.magnitude(fs, f));
        assert!(m > -0.01 && m < 12.01, "Kuhschwanz ohne Gegenwelle: {m} dB bei {f} Hz");
        f *= 1.05;
    }
}

#[test]
fn bell_switches_change_shape() {
    let fs = 96000.0;
    let shelf = EqSettings { lf_gain: 10.0, lf_freq: 100.0, ..Default::default() }.coefs(fs)[3];
    let bell = EqSettings { lf_gain: 10.0, lf_freq: 100.0, lf_bell: true, ..Default::default() }.coefs(fs)[3];
    assert!(db(shelf.magnitude(fs, 20.0)) > 9.0);
    assert!(db(bell.magnitude(fs, 20.0)) < 5.0);
    close(db(bell.magnitude(fs, 100.0)), 10.0, 0.01, "LF BELL Mitte");
}

#[test]
fn zero_gain_is_identity() {
    assert!(Coefs::peak(48000.0, 1000.0, 1.0, 0.0).is_identity());
    assert!(Coefs::low_shelf(48000.0, 100.0, 0.707, 0.0).is_identity());
}

// ---------- Kompressor ----------

#[test]
fn compressor_static_curve() {
    for (ratio, r) in [(Ratio::R2, 2.0), (Ratio::R4, 4.0), (Ratio::R10, 10.0), (Ratio::Ds, 10.0)] {
        let c = CompSettings { ratio, threshold_dbu: 0.0, ..Default::default() };
        let thr = DBU_TO_DBFS;
        close(c.static_gain(thr - 10.0), 0.0, 1e-12, "unter dem Einsatzpunkt");
        close(c.static_gain(thr + 12.0), (1.0 / r - 1.0) * 12.0, 1e-9, "über dem Einsatzpunkt");
    }
    assert_eq!(CompSettings::default().static_gain(0.0), 0.0, "OUT regelt nicht");
    assert!(!CompSettings::default().active());
}

/// Eingeschwungene Absenkung (dB) bei einem konstanten Detektorpegel.
fn settled_gr(ratio: Ratio, thr_dbu: f64, level_db: f64, fs: f64) -> f64 {
    let mut p = proc_with(fs, 1, |s| {
        s.comp.ratio = ratio;
        s.comp.threshold_dbu = thr_dbu;
        s.comp.release = Release::S02;
    });
    let x = db_to_lin(level_db);
    let mut y = 0.0;
    for _ in 0..(fs as usize) {
        y = p.frame([x, x], [0.0; 2], 2)[0];
    }
    db(y / x)
}

#[test]
fn feedback_loop_settles_on_static_curve() {
    // Gleichspannung als Prüfsignal: der Spitzenwert-Detektor sieht einen konstanten Pegel
    for fs in [44100.0, 48000.0, 96000.0, 192000.0] {
        for (ratio, r) in [(Ratio::R2, 2.0), (Ratio::R4, 4.0), (Ratio::R10, 10.0)] {
            let g = settled_gr(ratio, -10.0, -8.0, fs);
            close(g, (1.0 / r - 1.0) * 20.0, 0.01, "Regelkreis eingeschwungen");
        }
    }
}

#[test]
fn compressor_measured_on_sine() {
    for fs in [44100.0, 48000.0, 96000.0] {
        let mut p = proc_with(fs, 1, |s| {
            s.comp.ratio = Ratio::R4;
            s.comp.threshold_dbu = -10.0;
            s.comp.release = Release::S04;
        });
        // Sinus-Spitzenwert −8 dBFS, 20 dB über −28 dBFS: Spitzenwert-Regelung liegt knapp unter der Kennlinie (−15 dB)
        let g = sine_gain(&mut p, 1000.0, db_to_lin(-8.0), 2);
        assert!(g < -12.5 && g > -15.0, "4:1, 20 dB über Einsatzpunkt: {g}");
    }
}

#[test]
fn compressor_is_stable_at_all_rates() {
    // Rückkopplung darf nicht schwingen: Absenkung nach dem Einschwingen ohne Welligkeit
    for fs in RATES {
        for os in [1, 2, 4] {
            let mut p = proc_with(fs, os, |s| {
                s.comp.ratio = Ratio::R10;
                s.comp.threshold_dbu = -20.0;
            });
            let mut ys = vec![];
            for i in 0..(fs as usize) {
                let y = p.frame([0.5, 0.5], [0.0; 2], 2)[0];
                if i > (fs * 0.9) as usize {
                    ys.push(y);
                }
            }
            let (mn, mx) = ys.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
            assert!(mx - mn < 1e-6 && mn > 0.0, "stabil bei {fs} Hz, {os}x: {mn} … {mx}");
        }
    }
}

fn db_to_lin(d: f64) -> f64 {
    10f64.powf(d / 20.0)
}

#[test]
fn compressor_release_steps() {
    let fs = 48000.0;
    let mut left = vec![];
    for rel in [Release::Ds, Release::S02, Release::S04, Release::S08, Release::S16] {
        let mut p = proc_with(fs, 1, |s| {
            s.comp.ratio = Ratio::R10;
            s.comp.threshold_dbu = -20.0;
            s.comp.release = rel;
        });
        for i in 0..(fs as usize) {
            p.frame([0.5 * (i as f64 * 0.1).sin(); 2], [0.0; 2], 2);
        }
        p.take_meters();
        p.frame([0.5 * (fs * 0.1).sin(); 2], [0.0; 2], 2);
        let gr0 = p.take_meters().comp_gr_db;
        // Nach der Release-Zeit in Stille: rund 5 % der Absenkung übrig (Zeitkonstante = Zeit / 3)
        for _ in 0..((fs * rel.seconds()) as usize) {
            p.frame([0.0; 2], [0.0; 2], 2);
        }
        p.take_meters();
        p.frame([0.0; 2], [0.0; 2], 2);
        let gr1 = p.take_meters().comp_gr_db;
        assert!(gr0 > 10.0, "Absenkung vorher {gr0}");
        assert!(gr1 < gr0 * 0.07 && gr1 > gr0 * 0.03, "Release {rel:?}: {gr1} von {gr0}");
        left.push(rel.seconds());
    }
    assert!(left.windows(2).all(|w| w[0] < w[1]), "Stufen aufsteigend");
}

#[test]
fn auto_release_is_programme_dependent() {
    // Nach kurzem Impuls läuft AUTO schnell zurück, nach langer Kompression langsam
    let fs = 48000.0;
    let left_after = |burst_s: f64| {
        let mut p = proc_with(fs, 1, |s| {
            s.comp.ratio = Ratio::R10;
            s.comp.threshold_dbu = -20.0;
            s.comp.release = Release::Auto;
        });
        for _ in 0..((fs * burst_s) as usize) {
            p.frame([0.5; 2], [0.0; 2], 2);
        }
        p.take_meters();
        p.frame([0.5; 2], [0.0; 2], 2);
        let gr0 = p.take_meters().comp_gr_db;
        for _ in 0..((fs * 0.5) as usize) {
            p.frame([0.0; 2], [0.0; 2], 2);
        }
        p.take_meters();
        p.frame([0.0; 2], [0.0; 2], 2);
        p.take_meters().comp_gr_db / gr0
    };
    let (short, long) = (left_after(0.02), left_after(4.0));
    assert!(short < 0.05, "kurzer Impuls: {short}");
    assert!(long > 0.3, "lange Kompression: {long}");
}

#[test]
fn attack_is_fast_peak_detection() {
    // Spitzenwert-Erkennung mit 1 ms Zeitkonstante: nach 5 ms ist der größte Teil der Absenkung erreicht
    let fs = 48000.0;
    let mut p = proc_with(fs, 1, |s| {
        s.comp.ratio = Ratio::R10;
        s.comp.threshold_dbu = -20.0;
    });
    for _ in 0..240 {
        p.frame([0.8; 2], [0.0; 2], 2);
    }
    let gr = p.take_meters().comp_gr_db;
    let full = -CompSettings { ratio: Ratio::R10, threshold_dbu: -20.0, ..Default::default() }.static_gain(db(0.8));
    assert!(gr > full * 0.9 && gr < full * 1.6, "nach 5 ms {gr} von {full}");
}

#[test]
fn ds_mode_reacts_to_sibilance_only() {
    let run = |f: f64, ratio: Ratio| {
        let mut p = proc_with(96000.0, 1, |s| {
            s.comp.ratio = ratio;
            s.comp.threshold_dbu = -10.0;
            s.comp.release = Release::Ds;
        });
        sine_gain(&mut p, f, 0.5, 2)
    };
    // 200 Hz liegt weit unter dem 7-kHz-Hochpass des Sidechains: keine Absenkung, das Signal selbst bleibt ungefiltert
    close(run(200.0, Ratio::Ds), 0.0, 0.05, "DS lässt Tiefen durch");
    assert!(run(10000.0, Ratio::Ds) < -8.0, "DS senkt bei Zischlauten breitbandig ab");
    assert!(run(200.0, Ratio::R10) < -8.0, "10:1 ohne DS regelt auch bei 200 Hz");
}

#[test]
fn sidechain_listen_outputs_detector_signal() {
    let mut p = proc_with(96000.0, 1, |s| {
        s.comp.ratio = Ratio::Ds;
        s.sc_listen = true;
    });
    assert!(sine_gain(&mut p, 200.0, 0.1, 2) < -40.0, "Abhören: 200 Hz hinter dem DS-Hochpass kaum vorhanden");
    let mut p = proc_with(96000.0, 1, |s| {
        s.comp.ratio = Ratio::Ds;
        s.sc_listen = true;
    });
    close(sine_gain(&mut p, 20000.0, 0.1, 2), 0.0, 0.3, "Abhören: Höhen kommen durch");
}

#[test]
fn mix_blends_dry() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.comp.ratio = Ratio::R10;
        s.comp.threshold_dbu = -20.0;
        s.comp.mix = 0.0;
    });
    let g = sine_gain(&mut p, 1000.0, 0.5, 2);
    close(g, 0.0, 1e-9, "Mix 0 = trocken");
}

#[test]
fn stereo_link_uses_louder_channel() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.comp.ratio = Ratio::R10;
        s.comp.threshold_dbu = -10.0;
    });
    let mut last = [0.0; 2];
    for i in 0..48000 {
        let x = 0.8 * (i as f64 * 0.1).sin();
        last = p.frame([x, 0.01], [0.0; 2], 2);
    }
    assert!(last[1].abs() < 0.01 * 0.5, "leiser Kanal wird mitgeregelt");
}

#[test]
fn external_sidechain_controls_gain() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.comp.ratio = Ratio::R10;
        s.comp.threshold_dbu = -10.0;
        s.ext_sc = true;
    });
    let mut y = 0.0;
    for i in 0..48000 {
        let k = 0.8 * (i as f64 * 0.1).sin();
        y = p.frame([0.01, 0.01], [k, k], 2)[0];
    }
    assert!(y < 0.005);
}

// ---------- Gate / Expander ----------

#[test]
fn gate_closes_to_range_and_reopens() {
    let fs = 48000.0;
    let mut p = proc_with(fs, 1, |s| {
        s.gate.range_db = 30.0;
        s.gate.threshold_dbu = -10.0;
        s.gate.release_s = 0.1;
        s.gate.hold_s = 0.0;
    });
    let quiet = db_to_lin(-60.0);
    let g = sine_gain(&mut p, 1000.0, quiet, 2);
    close(g, -30.0, 0.2, "Gate zu: Range");
    let g = sine_gain(&mut p, 1000.0, 0.5, 2);
    close(g, 0.0, 0.05, "Gate offen");
}

#[test]
fn gate_hysteresis() {
    let fs = 48000.0;
    let mut p = proc_with(fs, 1, |s| {
        s.gate.range_db = 30.0;
        s.gate.threshold_dbu = 0.0;
        s.gate.hold_s = 0.0;
        s.gate.release_s = 0.1;
    });
    // Erst klar offen, dann 1,5 dB unter dem Einsatzpunkt: bleibt offen (Hysterese 3 dB)
    sine_gain(&mut p, 1000.0, 0.5, 2);
    let g = sine_gain(&mut p, 1000.0, db_to_lin(-18.0 - 1.5), 2);
    close(g, 0.0, 0.05, "Hysterese hält offen");
    let g = sine_gain(&mut p, 1000.0, db_to_lin(-18.0 - 6.0), 2);
    close(g, -30.0, 0.2, "deutlich darunter zu");
}

#[test]
fn expander_ratio_1_to_2() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.gate.range_db = 40.0;
        s.gate.threshold_dbu = -10.0;
        s.gate.expander = true;
        s.gate.hold_s = 0.0;
    });
    let g = sine_gain(&mut p, 1000.0, db_to_lin(-28.0 - 10.0), 2);
    close(g, -10.0, 0.5, "10 dB unter Einsatz → −10 dB");
}

#[test]
fn gate_hold_delays_closing() {
    let fs = 48000.0;
    let mut p = proc_with(fs, 1, |s| {
        s.gate.range_db = 30.0;
        s.gate.threshold_dbu = -10.0;
        s.gate.hold_s = 0.2;
        s.gate.release_s = 0.1;
    });
    for i in 0..24000 {
        p.frame([0.5 * (i as f64 * 0.1).sin(); 2], [0.0; 2], 2);
    }
    p.take_meters();
    for _ in 0..4800 {
        p.frame([0.0; 2], [0.0; 2], 2);
    }
    assert!(p.take_meters().gate_gr_db < 0.5, "innerhalb Hold offen");
    for _ in 0..24000 {
        p.frame([0.0; 2], [0.0; 2], 2);
    }
    p.take_meters();
    p.frame([0.0; 2], [0.0; 2], 2);
    assert!(p.take_meters().gate_gr_db > 25.0, "nach Hold zu");
}

// ---------- Routing, Ausgang ----------

#[test]
fn filters_to_sidechain_leave_audio_unfiltered() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.filters.hpf_hz = 300.0;
        s.flt_to_sc = true;
    });
    close(sine_gain(&mut p, 50.0, 0.1, 2), 0.0, 1e-9, "Audio ungefiltert");
}

#[test]
fn eq_to_sidechain_leaves_audio_flat() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.eq.hmf_gain = 12.0;
        s.eq_to_sc = true;
    });
    close(sine_gain(&mut p, 2000.0, 0.1, 2), 0.0, 1e-9, "Audio ohne EQ");
}

#[test]
fn dyn_pre_eq_order() {
    // Dynamik vor EQ: EQ-Anhebung erhöht die Absenkung nicht
    let run = |pre: bool| {
        let mut p = proc_with(48000.0, 1, |s| {
            s.eq.hmf_gain = 12.0;
            s.eq.hmf_freq = 1000.0;
            s.comp.ratio = Ratio::R10;
            s.comp.threshold_dbu = -10.0;
            s.dyn_pre_eq = pre;
        });
        sine_gain(&mut p, 1000.0, 0.1, 2);
        p.take_meters();
        sine_gain(&mut p, 1000.0, 0.1, 2);
        p.take_meters().comp_gr_db
    };
    assert!(run(false) > run(true) + 5.0);
}

#[test]
fn width_and_output() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.width = 0.0;
        s.output_db = -6.0;
    });
    let y = p.frame([1.0, 0.0], [0.0; 2], 2);
    close(y[0], 0.5 * db_to_lin(-6.0), 1e-12, "Width 0 = mono");
    close(y[1], y[0], 1e-12, "Width 0 = mono R");
}

#[test]
fn phase_invert() {
    let mut p = proc_with(48000.0, 1, |s| s.phase_invert = true);
    assert_eq!(p.frame([0.3, -0.2], [0.0; 2], 2), [-0.3, 0.2]);
}

fn harmonic(p: &mut Processor, amp: f64, k: f64) -> f64 {
    let fs = p.sample_rate();
    let n = fs as usize;
    let (mut re, mut im) = (0.0, 0.0);
    for i in 0..n {
        let t = i as f64 / fs;
        let y = p.frame([amp * (2.0 * PI * 1000.0 * t).sin(); 2], [0.0; 2], 2)[0];
        re += y * (2.0 * PI * 1000.0 * k * t).cos();
        im += y * (2.0 * PI * 1000.0 * k * t).sin();
    }
    2.0 * (re * re + im * im).sqrt() / n as f64
}

#[test]
fn mic_pre_keeps_small_signals_and_adds_harmonics() {
    let fs = 48000.0;
    let hot = |s: &mut Settings| {
        s.pre_on = true;
        s.mic_db = 70.0;
    };
    let mut p = proc_with(fs, 1, hot);
    close(sine_gain(&mut p, 1000.0, 0.001, 2), 0.0, 0.05, "Kleinsignal unverändert (pegelkompensiert)");
    let mut p = proc_with(fs, 1, hot);
    let (h2, h3) = (harmonic(&mut p, 0.7, 2.0), harmonic(&mut p, 0.7, 3.0));
    assert!(h2 > 0.001 && h3 > 0.001, "2. und 3. Harmonische {h2} {h3}");
    assert!(p.take_meters().pre_sat > 0.01, "Sättigungsanzeige");
}

#[test]
fn mic_pre_is_clean_at_minimum_and_when_off() {
    for (on, mic) in [(true, 20.0), (false, 70.0)] {
        let mut p = proc_with(48000.0, 1, |s| {
            s.pre_on = on;
            s.mic_db = mic;
        });
        for i in 0..2000 {
            let x = (i as f64 * 0.013).sin() * 0.9;
            assert_eq!(p.frame([x, x], [0.0; 2], 2)[0], x);
        }
        assert_eq!(p.take_meters().pre_sat, 0.0);
    }
}

#[test]
fn mic_pre_saturates_low_frequencies_earlier() {
    let fs = 96000.0;
    let thd3 = |f: f64| {
        let mut p = proc_with(fs, 1, |s| {
            s.pre_on = true;
            s.mic_db = 50.0;
        });
        let n = fs as usize;
        let (mut re, mut im) = (0.0, 0.0);
        for i in 0..n {
            let t = i as f64 / fs;
            let y = p.frame([0.5 * (2.0 * PI * f * t).sin(); 2], [0.0; 2], 2)[0];
            re += y * (2.0 * PI * 3.0 * f * t).cos();
            im += y * (2.0 * PI * 3.0 * f * t).sin();
        }
        2.0 * (re * re + im * im).sqrt() / n as f64
    };
    assert!(thd3(40.0) > thd3(2000.0) * 1.5, "Tiefen sättigen früher: {} gegen {}", thd3(40.0), thd3(2000.0));
}

#[test]
fn fader_is_clean_up_to_0_db_and_saturates_above() {
    let fs = 48000.0;
    // −6 dB: reine Pegeländerung
    let mut p = proc_with(fs, 1, |s| s.fader_db = -6.0);
    let y = p.frame([0.8, 0.8], [0.0; 2], 2)[0];
    close(y, 0.8 * db_to_lin(-6.0), 1e-12, "Fader unter 0 dB linear");
    // +12 dB: Kleinsignal +12 dB, hoher Pegel begrenzt, ungerade Obertöne
    let mut p = proc_with(fs, 1, |s| s.fader_db = 12.0);
    close(sine_gain(&mut p, 1000.0, 0.0005, 2), 12.0, 0.05, "Kleinsignal +12 dB");
    let mut p = proc_with(fs, 1, |s| s.fader_db = 12.0);
    assert!(sine_gain(&mut p, 1000.0, 0.5, 2) < 10.5, "hoher Pegel wird weich begrenzt");
    let mut p = proc_with(fs, 1, |s| s.fader_db = 12.0);
    let (h2, h3) = (harmonic(&mut p, 0.5, 2.0), harmonic(&mut p, 0.5, 3.0));
    assert!(h3 > 0.01 && h2 < h3 * 0.01, "VCA: ungerade Obertöne ({h2} {h3})");
}

#[test]
fn output_trim_is_clean_after_fader() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.fader_db = 12.0;
        s.output_db = -12.0;
    });
    close(sine_gain(&mut p, 1000.0, 0.0005, 2), 0.0, 0.05, "Fader +12, Trim −12: Kleinsignal unverändert");
}

#[test]
fn mono_works() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.eq.lf_gain = 6.0;
        s.comp.ratio = Ratio::R4;
        s.pre_on = true;
        s.mic_db = 40.0;
    });
    let y = p.frame([0.2, 99.0], [0.0; 2], 1);
    assert!(y[0].is_finite());
    assert_eq!(y[1], 0.0);
}

// ---------- Überabtastung ----------

#[test]
fn halfband_has_unity_dc_and_zero_taps() {
    let h = halfband(95, 8.0);
    close(h.iter().sum::<f64>(), 1.0, 1e-12, "DC");
    let m = 47;
    for k in (2..=46).step_by(2) {
        assert!(h[m + k].abs() < 1e-15, "Halbband-Null bei {k}");
    }
}

#[test]
fn oversampling_latency_matches() {
    for os in [2, 4] {
        let fs = 48000.0;
        let mut p = Processor::new(fs, os);
        let lat = p.latency();
        let mut out = vec![];
        for i in 0..400 {
            let x = if i == 0 { 1.0 } else { 0.0 };
            out.push(p.frame([x, x], [0.0; 2], 2)[0]);
        }
        let peak = out.iter().enumerate().max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap()).unwrap().0;
        assert_eq!(peak, lat, "Latenz {os}x");
        assert_eq!(Oversampler::latency(os), lat);
    }
}

#[test]
fn oversampling_is_flat_in_audio_band() {
    for os in [2, 4] {
        for fs in [44100.0, 48000.0] {
            for f in [100.0, 1000.0, 10000.0, 18000.0] {
                let mut p = Processor::new(fs, os);
                close(sine_gain(&mut p, f, 0.5, 2), 0.0, 0.05, &format!("{os}x {fs} {f} Hz"));
            }
        }
    }
}

#[test]
fn oversampling_reduces_cramping() {
    // HF-Glocke bei 16 kHz und 44,1 kHz: mit 2x näher am Analogwert (+12 dB in der Mitte)
    let s = |st: &mut Settings| {
        st.eq.hf_bell = true;
        st.eq.hf_gain = 12.0;
        st.eq.hf_freq = 16000.0;
    };
    let mut p1 = proc_with(44100.0, 1, s);
    let mut p2 = proc_with(44100.0, 2, s);
    let g1 = sine_gain(&mut p1, 12000.0, 0.05, 2);
    let g2 = sine_gain(&mut p2, 12000.0, 0.05, 2);
    let analog = {
        let fs_hi = 4_000_000.0;
        db(Coefs::peak(fs_hi, 16000.0, cseq_dsp::eq::BELL_Q, 12.0).magnitude(fs_hi, 12000.0))
    };
    assert!((g2 - analog).abs() < (g1 - analog).abs(), "1x {g1}, 2x {g2}, analog {analog}");
}

#[test]
fn block_independence() {
    // Ergebnis hängt nicht von der Aufteilung ab (frame-weise Verarbeitung), aber von set()-Zeitpunkt:
    // gleiche Einstellungen → identische Ausgabe in zwei Instanzen
    let s = |st: &mut Settings| {
        st.eq.hmf_gain = 5.0;
        st.comp.ratio = Ratio::R4;
        st.comp.threshold_dbu = -15.0;
        st.gate.range_db = 20.0;
    };
    let mut a = proc_with(48000.0, 2, s);
    let mut b = proc_with(48000.0, 2, s);
    for i in 0..10000 {
        let x = (i as f64 * 0.031).sin() * 0.6;
        assert_eq!(a.frame([x, x], [0.0; 2], 2), b.frame([x, x], [0.0; 2], 2));
    }
}

#[test]
fn gate_settings_default_inactive() {
    assert!(!GateSettings::default().active());
}
