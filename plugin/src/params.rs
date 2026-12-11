use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use std::sync::Arc;

use crate::editor::{WINDOW_H, WINDOW_W};

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Oversampling {
    #[id = "1x"]
    #[name = "1x"]
    X1,
    #[id = "2x"]
    #[name = "2x"]
    X2,
    #[id = "4x"]
    #[name = "4x"]
    X4,
}

impl Oversampling {
    pub fn factor(self) -> usize {
        match self {
            Oversampling::X1 => 1,
            Oversampling::X2 => 2,
            Oversampling::X4 => 4,
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompRatio {
    #[id = "out"]
    #[name = "out"]
    Out,
    #[id = "2"]
    #[name = "2:1"]
    R2,
    #[id = "4"]
    #[name = "4:1"]
    R4,
    #[id = "10"]
    #[name = "10:1"]
    R10,
    #[id = "ds"]
    #[name = "ds"]
    Ds,
}

impl CompRatio {
    pub fn dsp(self) -> cseq_dsp::dynamics::Ratio {
        use cseq_dsp::dynamics::Ratio;
        match self {
            CompRatio::Out => Ratio::Out,
            CompRatio::R2 => Ratio::R2,
            CompRatio::R4 => Ratio::R4,
            CompRatio::R10 => Ratio::R10,
            CompRatio::Ds => Ratio::Ds,
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompRelease {
    #[id = "ds"]
    #[name = "ds"]
    Ds,
    #[id = "0.2"]
    #[name = "0.2 s"]
    S02,
    #[id = "0.4"]
    #[name = "0.4 s"]
    S04,
    #[id = "0.8"]
    #[name = "0.8 s"]
    S08,
    #[id = "1.6"]
    #[name = "1.6 s"]
    S16,
    #[id = "auto"]
    #[name = "auto"]
    Auto,
}

impl CompRelease {
    pub fn dsp(self) -> cseq_dsp::dynamics::Release {
        use cseq_dsp::dynamics::Release;
        match self {
            CompRelease::Ds => Release::Ds,
            CompRelease::S02 => Release::S02,
            CompRelease::S04 => Release::S04,
            CompRelease::S08 => Release::S08,
            CompRelease::S16 => Release::S16,
            CompRelease::Auto => Release::Auto,
        }
    }
}

fn db_param(name: &str, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, 0.0, FloatRange::Linear { min, max })
        .with_smoother(SmoothingStyle::Linear(30.0))
        .with_step_size(0.1)
        .with_unit(" dB")
        .with_value_to_string(Arc::new(|v| {
            if v.abs() < 0.05 { "0.0".to_string() } else { format!("{v:+.1}") }
        }))
}

fn hz_param(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Skewed { min, max, factor: FloatRange::skew_factor(-1.5) })
        .with_smoother(SmoothingStyle::Logarithmic(30.0))
        .with_value_to_string(formatters::v2s_f32_hz_then_khz(0))
        .with_string_to_value(formatters::s2v_f32_hz_then_khz())
}

fn time_param(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Skewed { min, max, factor: FloatRange::skew_factor(-1.2) })
        .with_unit(" s")
        .with_value_to_string(Arc::new(|v| if v < 1.0 { format!("{v:.2}") } else { format!("{v:.1}") }))
}

/// Werte 0 … `max` (1.0 = 100 %).
fn pct_param(name: &str, default: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0.0, max })
        .with_smoother(SmoothingStyle::Linear(30.0))
        .with_unit(" %")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

#[derive(Params)]
pub struct CseqParams {
    #[persist = "editor-state"]
    pub editor_state: Arc<EguiState>,

    // 01 Input / Filter
    #[id = "in"]
    pub input: FloatParam,
    #[id = "pre"]
    pub pre: BoolParam,
    #[id = "mic"]
    pub mic: FloatParam,
    #[id = "phase"]
    pub phase: BoolParam,
    #[id = "hpf"]
    pub hpf: FloatParam,
    #[id = "lpf"]
    pub lpf: FloatParam,
    #[id = "fltsc"]
    pub flt_sc: BoolParam,

    // 02 EQ
    #[id = "hfg"]
    pub hf_gain: FloatParam,
    #[id = "hff"]
    pub hf_freq: FloatParam,
    #[id = "hfb"]
    pub hf_bell: BoolParam,
    #[id = "hmg"]
    pub hmf_gain: FloatParam,
    #[id = "hmf"]
    pub hmf_freq: FloatParam,
    #[id = "hmq"]
    pub hmf_q: FloatParam,
    #[id = "lmg"]
    pub lmf_gain: FloatParam,
    #[id = "lmf"]
    pub lmf_freq: FloatParam,
    #[id = "lmq"]
    pub lmf_q: FloatParam,
    #[id = "lfg"]
    pub lf_gain: FloatParam,
    #[id = "lff"]
    pub lf_freq: FloatParam,
    #[id = "lfb"]
    pub lf_bell: BoolParam,
    #[id = "eqin"]
    pub eq_in: BoolParam,
    #[id = "eqsc"]
    pub eq_sc: BoolParam,

    // 03 Dynamics
    #[id = "cra"]
    pub c_ratio: EnumParam<CompRatio>,
    #[id = "cth"]
    pub c_thr: FloatParam,
    #[id = "crl"]
    pub c_rel: EnumParam<CompRelease>,
    #[id = "cmx"]
    pub c_mix: FloatParam,
    #[id = "gra"]
    pub g_range: FloatParam,
    #[id = "gth"]
    pub g_thr: FloatParam,
    #[id = "grl"]
    pub g_rel: FloatParam,
    #[id = "gex"]
    pub g_exp: BoolParam,
    #[id = "dynin"]
    pub dyn_in: BoolParam,
    #[id = "dynpre"]
    pub dyn_pre: BoolParam,
    #[id = "extsc"]
    pub ext_sc: BoolParam,
    #[id = "sclisten"]
    pub sc_listen: BoolParam,

    // 04 Output
    #[id = "fader"]
    pub fader: FloatParam,
    #[id = "out"]
    pub output: FloatParam,
    #[id = "width"]
    pub width: FloatParam,
    #[id = "auto"]
    pub auto_gain: BoolParam,
    #[id = "bypass"]
    pub bypass: BoolParam,
    #[id = "os"]
    pub oversampling: EnumParam<Oversampling>,
}

impl Default for CseqParams {
    fn default() -> Self {
        Self {
            editor_state: EguiState::from_size(WINDOW_W, WINDOW_H),

            input: db_param("Input", -20.0, 20.0),
            pre: BoolParam::new("Mic Pre", false),
            mic: FloatParam::new("Mic Gain", 20.0, FloatRange::Linear { min: 20.0, max: 70.0 })
                .with_smoother(SmoothingStyle::Linear(30.0))
                .with_step_size(0.5)
                .with_unit(" dB")
                .with_value_to_string(Arc::new(|v| format!("{v:+.0}"))),
            phase: BoolParam::new("Phase Invert", false),
            hpf: hz_param("HPF", 16.0, 16.0, 350.0).with_value_to_string(Arc::new(|v| {
                if v <= 16.01 { "off".into() } else { format!("{v:.0} Hz") }
            })),
            lpf: hz_param("LPF", 22000.0, 3000.0, 22000.0).with_value_to_string(Arc::new(|v| {
                if v >= 21999.0 { "off".into() } else { format!("{:.1} kHz", v / 1000.0) }
            })),
            flt_sc: BoolParam::new("Filters to Sidechain", false),

            hf_gain: db_param("HF Gain", -15.0, 15.0),
            hf_freq: hz_param("HF Freq", 8000.0, 1500.0, 16000.0),
            hf_bell: BoolParam::new("HF Bell", false),
            hmf_gain: db_param("HMF Gain", -15.0, 15.0),
            hmf_freq: hz_param("HMF Freq", 2000.0, 600.0, 7000.0),
            hmf_q: FloatParam::new("HMF Q", 1.0, FloatRange::Skewed { min: 0.5, max: 3.0, factor: FloatRange::skew_factor(-0.5) })
                .with_smoother(SmoothingStyle::Linear(30.0))
                .with_value_to_string(formatters::v2s_f32_rounded(2)),
            lmf_gain: db_param("LMF Gain", -15.0, 15.0),
            lmf_freq: hz_param("LMF Freq", 600.0, 200.0, 2500.0),
            lmf_q: FloatParam::new("LMF Q", 1.0, FloatRange::Skewed { min: 0.5, max: 3.0, factor: FloatRange::skew_factor(-0.5) })
                .with_smoother(SmoothingStyle::Linear(30.0))
                .with_value_to_string(formatters::v2s_f32_rounded(2)),
            lf_gain: db_param("LF Gain", -15.0, 15.0),
            lf_freq: hz_param("LF Freq", 100.0, 40.0, 400.0),
            lf_bell: BoolParam::new("LF Bell", false),
            eq_in: BoolParam::new("EQ In", true),
            eq_sc: BoolParam::new("EQ to Sidechain", false),

            c_ratio: EnumParam::new("Comp Ratio", CompRatio::Out),
            c_thr: FloatParam::new("Comp Threshold", 10.0, FloatRange::Linear { min: -20.0, max: 10.0 })
                .with_step_size(0.1)
                .with_unit(" dB")
                .with_value_to_string(formatters::v2s_f32_rounded(1)),
            c_rel: EnumParam::new("Comp Release", CompRelease::S04),
            c_mix: pct_param("Comp Mix", 1.0, 1.0),
            g_range: FloatParam::new("Gate Range", 0.0, FloatRange::Linear { min: 0.0, max: 40.0 })
                .with_step_size(0.1)
                .with_unit(" dB")
                .with_value_to_string(formatters::v2s_f32_rounded(1)),
            g_thr: FloatParam::new("Gate Threshold", -30.0, FloatRange::Linear { min: -30.0, max: 10.0 })
                .with_step_size(0.1)
                .with_unit(" dB")
                .with_value_to_string(formatters::v2s_f32_rounded(1)),
            g_rel: time_param("Gate Release", 0.4, 0.1, 1.6),
            g_exp: BoolParam::new("Expander", false),
            dyn_in: BoolParam::new("Dynamics In", true),
            dyn_pre: BoolParam::new("Dynamics pre EQ", false),
            ext_sc: BoolParam::new("External Sidechain", false),
            sc_listen: BoolParam::new("Sidechain Listen", false),

            fader: db_param("Fader", -40.0, 12.0),

            output: db_param("Output", -20.0, 20.0),
            width: pct_param("Width", 1.0, 2.0),
            auto_gain: BoolParam::new("Auto Gain", false),
            bypass: BoolParam::new("Bypass", false).make_bypass(),
            oversampling: EnumParam::new("Oversampling", Oversampling::X1),
        }
    }
}
