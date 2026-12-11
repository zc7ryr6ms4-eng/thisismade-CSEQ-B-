//! thisismade CSEQ-B – Kanalzug (Mic-Pre, Filter, 4-Band-EQ, Kompressor/De-Esser, Gate/Expander, VCA-Fader) im Stil der B-Series.

use cseq_dsp::{dynamics, eq, Processor, Settings};
use nih_plug::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

mod editor;
mod params;
pub mod presets;

pub use params::{CompRatio, CompRelease, CseqParams, Oversampling};

/// Messwerte für die Oberfläche (lineare Pegel, Absenkung in dB).
#[derive(Default)]
pub struct SharedMeters {
    pub in_peak: [AtomicF32; 2],
    pub in_rms: [AtomicF32; 2],
    pub out_peak: [AtomicF32; 2],
    pub out_rms: [AtomicF32; 2],
    pub in_clip: [AtomicBool; 2],
    pub out_clip: [AtomicBool; 2],
    pub comp_gr: AtomicF32,
    pub gate_gr: AtomicF32,
    /// Sättigung der Vorstufe (größte Abweichung, linear)
    pub pre_sat: AtomicF32,
    pub stereo: AtomicBool,
}

const BLOCK: usize = 32;
const METER_DECAY_S: f32 = 0.3; // Rücklauf der Anzeigen: −20 dB in 0,3 s
const RMS_TAU_S: f32 = 0.3;

pub struct Cseq {
    params: Arc<CseqParams>,
    proc: Processor,
    meters: Arc<SharedMeters>,
    fs: f32,
    rms_state: [[f32; 2]; 2],
}

impl Default for Cseq {
    fn default() -> Self {
        Self {
            params: Arc::new(CseqParams::default()),
            proc: Processor::new(48000.0, 1),
            meters: Arc::new(SharedMeters::default()),
            fs: 48000.0,
            rms_state: [[0.0; 2]; 2],
        }
    }
}

fn f(v: f32) -> f64 {
    v as f64
}

impl Cseq {
    fn settings(&self, step: u32) -> Settings {
        let p = &self.params;
        let sm = |x: &FloatParam| f(if step > 0 { x.smoothed.next_step(step) } else { x.value() });
        Settings {
            input_db: sm(&p.input),
            pre_on: p.pre.value(),
            mic_db: sm(&p.mic),
            phase_invert: p.phase.value(),
            filters: eq::FilterSettings { hpf_hz: sm(&p.hpf), lpf_hz: sm(&p.lpf) },
            flt_to_sc: p.flt_sc.value(),
            eq: eq::EqSettings {
                hf_gain: sm(&p.hf_gain),
                hf_freq: sm(&p.hf_freq),
                hf_bell: p.hf_bell.value(),
                hmf_gain: sm(&p.hmf_gain),
                hmf_freq: sm(&p.hmf_freq),
                hmf_q: sm(&p.hmf_q),
                lmf_gain: sm(&p.lmf_gain),
                lmf_freq: sm(&p.lmf_freq),
                lmf_q: sm(&p.lmf_q),
                lf_gain: sm(&p.lf_gain),
                lf_freq: sm(&p.lf_freq),
                lf_bell: p.lf_bell.value(),
            },
            eq_in: p.eq_in.value(),
            eq_to_sc: p.eq_sc.value(),
            comp: dynamics::CompSettings {
                ratio: p.c_ratio.value().dsp(),
                threshold_dbu: f(p.c_thr.value()),
                release: p.c_rel.value().dsp(),
                mix: sm(&p.c_mix),
            },
            gate: dynamics::GateSettings {
                range_db: f(p.g_range.value()),
                threshold_dbu: f(p.g_thr.value()),
                release_s: f(p.g_rel.value()),
                hold_s: dynamics::GATE_HOLD_S,
                expander: p.g_exp.value(),
            },
            dyn_in: p.dyn_in.value(),
            dyn_pre_eq: p.dyn_pre.value(),
            ext_sc: p.ext_sc.value(),
            sc_listen: p.sc_listen.value(),
            fader_db: sm(&p.fader),
            output_db: sm(&p.output),
            width: sm(&p.width),
            auto_gain: p.auto_gain.value(),
            bypass: p.bypass.value(),
        }
    }

    fn rebuild(&mut self, factor: usize) {
        self.proc = Processor::new(self.fs as f64, factor);
        let s = self.settings(0);
        self.proc.set(&s);
    }
}

impl Plugin for Cseq {
    const NAME: &'static str = "thisismade CSEQ-B";
    const VENDOR: &'static str = "thisismade";
    const URL: &'static str = "https://github.com/zc7ryr6ms4-eng/thisismade-CSEQ-B-";
    const EMAIL: &'static str = "info@thisismade.invalid";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            aux_input_ports: &[new_nonzero_u32(2)],
            names: PortNames { layout: Some("Stereo"), main_input: Some("Input"), main_output: Some("Output"), aux_inputs: &["Sidechain"], aux_outputs: &[] },
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(1),
            aux_input_ports: &[new_nonzero_u32(1)],
            names: PortNames { layout: Some("Mono"), main_input: Some("Input"), main_output: Some("Output"), aux_inputs: &["Sidechain"], aux_outputs: &[] },
            ..AudioIOLayout::const_default()
        },
    ];

    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone(), self.meters.clone())
    }

    fn initialize(
        &mut self,
        layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        context: &mut impl InitContext<Self>,
    ) -> bool {
        self.fs = buffer_config.sample_rate;
        let factor = self.params.oversampling.value().factor();
        self.rebuild(factor);
        context.set_latency_samples(self.proc.latency() as u32);
        let stereo = layout.main_output_channels.map(|c| c.get() > 1).unwrap_or(false);
        self.meters.stereo.store(stereo, Ordering::Relaxed);
        true
    }

    fn reset(&mut self) {
        self.proc.reset();
        self.rms_state = [[0.0; 2]; 2];
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let factor = self.params.oversampling.value().factor();
        if factor != self.proc.factor() {
            self.rebuild(factor);
            context.set_latency_samples(self.proc.latency() as u32);
        }

        let n = buffer.samples();
        let ch = buffer.channels().clamp(1, 2);
        let sc_buf = aux.inputs.first();
        let sc = sc_buf.map(|b| b.as_slice_immutable());
        let main = buffer.as_slice();

        let mut in_peak = [0.0f32; 2];
        let mut out_peak = [0.0f32; 2];
        let rms_c = (-1.0 / (RMS_TAU_S * self.fs)).exp();

        let mut i = 0;
        while i < n {
            let len = (n - i).min(BLOCK);
            let s = self.settings(len as u32);
            self.proc.set(&s);
            for k in i..i + len {
                let mut x = [0.0f64; 2];
                let mut ext = [0.0f64; 2];
                for c in 0..ch {
                    let v = main[c][k];
                    x[c] = v as f64;
                    in_peak[c] = in_peak[c].max(v.abs());
                    self.rms_state[0][c] = rms_c * self.rms_state[0][c] + (1.0 - rms_c) * v * v;
                    if let Some(sc) = sc.as_ref() {
                        if !sc.is_empty() {
                            let sc_ch = c.min(sc.len() - 1);
                            if let Some(e) = sc[sc_ch].get(k) {
                                ext[c] = *e as f64;
                            }
                        }
                    }
                }
                let y = self.proc.frame(x, ext, ch);
                for c in 0..ch {
                    let v = y[c] as f32;
                    main[c][k] = v;
                    out_peak[c] = out_peak[c].max(v.abs());
                    self.rms_state[1][c] = rms_c * self.rms_state[1][c] + (1.0 - rms_c) * v * v;
                }
            }
            i += len;
        }

        // Anzeigen mit Rücklauf
        let decay = 0.1f32.powf(n as f32 / (METER_DECAY_S * self.fs));
        let m = &self.meters;
        let hold = |a: &AtomicF32, v: f32| {
            let old = a.load(Ordering::Relaxed) * decay;
            a.store(if v.is_finite() { v.max(old) } else { 0.0 }, Ordering::Relaxed);
        };
        for c in 0..ch {
            hold(&m.in_peak[c], in_peak[c]);
            hold(&m.out_peak[c], out_peak[c]);
            m.in_rms[c].store(self.rms_state[0][c].max(0.0).sqrt() * std::f32::consts::SQRT_2, Ordering::Relaxed);
            m.out_rms[c].store(self.rms_state[1][c].max(0.0).sqrt() * std::f32::consts::SQRT_2, Ordering::Relaxed);
            if in_peak[c] >= 1.0 {
                m.in_clip[c].store(true, Ordering::Relaxed);
            }
            if out_peak[c] >= 1.0 {
                m.out_clip[c].store(true, Ordering::Relaxed);
            }
        }
        let gr = self.proc.take_meters();
        hold(&m.comp_gr, gr.comp_gr_db as f32);
        hold(&m.gate_gr, gr.gate_gr_db as f32);
        hold(&m.pre_sat, gr.pre_sat as f32);

        ProcessStatus::Normal
    }
}

impl ClapPlugin for Cseq {
    const CLAP_ID: &'static str = "de.thisismade.cseq-b";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Channel strip: mic pre, filters, 4-band EQ, compressor/de-esser, gate/expander (B-Series style)");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Stereo,
        ClapFeature::Mono,
        ClapFeature::Equalizer,
        ClapFeature::Compressor,
        ClapFeature::Gate,
    ];
}

impl Vst3Plugin for Cseq {
    const VST3_CLASS_ID: [u8; 16] = *b"thisismadeCSEQ-B";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Eq, Vst3SubCategory::Dynamics];
}

nih_export_clap!(Cseq);
nih_export_vst3!(Cseq);
