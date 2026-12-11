//! Oberfläche des CSEQ-B im thisismade-Design (Fenster 1120 × 960, mit EQ-Kurve).

use nih_plug::prelude::*;
use nih_plug_egui::create_egui_editor;
use nih_plug_egui::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use crate::params::Oversampling;
use cseq_dsp::eq::{Eq as EqBands, EqSettings, FilterSettings, Filters};
use crate::presets::PRESETS;
use crate::{CseqParams, SharedMeters};

pub const WINDOW_W: u32 = 1120;
pub const WINDOW_H: u32 = 960;
/// Höhe des oberen Teils (Felder 01–04) bis zur Trennlinie über der EQ-Kurve.
const FIELDS_BOTTOM: f32 = 624.0;
/// Trennlinie über der unteren Leiste.
const BAR_TOP: f32 = 904.0;

const BG: Color32 = Color32::from_rgb(0xF3, 0xF3, 0xF1);
const LINE: Color32 = Color32::from_rgb(0xC9, 0xC9, 0xC7);
const DOT: Color32 = Color32::from_rgb(0xD2, 0xD2, 0xD0);
const TEXT: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1E);
const LABEL: Color32 = Color32::from_rgb(0x6A, 0x6A, 0x68);
const KEY: Color32 = Color32::from_rgb(0xFB, 0xFB, 0xF9);
const ORANGE: Color32 = Color32::from_rgb(0xFD, 0x69, 0x00);
const DISPLAY: Color32 = Color32::from_rgb(0x10, 0x0C, 0x0B);
const RED: Color32 = Color32::from_rgb(0xFF, 0x20, 0x14);
const GREEN: Color32 = Color32::from_rgb(0x3F, 0xB4, 0x5A);
const LED_OFF: Color32 = Color32::from_rgb(0x3A, 0x34, 0x32);
const TRACK: Color32 = Color32::from_rgb(0x2A, 0x24, 0x22);
const GRID: Color32 = Color32::from_rgb(0x2A, 0x24, 0x22);
const GRID_ZERO: Color32 = Color32::from_rgb(0x4A, 0x44, 0x42);
const DISPLAY_TEXT: Color32 = Color32::from_rgb(0x9A, 0x98, 0x96);
const SHADOW: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 28);

/// Kappenfarben wie beim Vorbild: Blau = EQ-Gain und Width, Grau = Filter, Frequenz, Q, Kompressor, Pegel,
/// Rot = Mic-Pre, Grün = Gate/Expander.
#[derive(Clone, Copy, PartialEq)]
enum Cap {
    Blue,
    Grey,
    Red,
    Green,
}

impl Cap {
    /// (Kappe, Rand, Zeiger)
    fn colors(self) -> (Color32, Color32, Color32) {
        match self {
            Cap::Blue => (Color32::from_rgb(0x2C, 0x4A, 0x9A), Color32::from_rgb(0x1F, 0x36, 0x75), Color32::WHITE),
            Cap::Grey => (Color32::from_rgb(0xA6, 0xA7, 0xA9), Color32::from_rgb(0x85, 0x86, 0x8A), TEXT),
            Cap::Red => (Color32::from_rgb(0xA8, 0x24, 0x30), Color32::from_rgb(0x7F, 0x1A, 0x24), Color32::WHITE),
            Cap::Green => (Color32::from_rgb(0x3F, 0x7A, 0x46), Color32::from_rgb(0x2D, 0x5A, 0x33), Color32::WHITE),
        }
    }
}

const GR_STEPS: [f32; 10] = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 10.0, 14.0, 20.0, 30.0];
/// Nicht in A/B, Undo und Presets einbezogen.
const EXCLUDED: [&str; 2] = ["bypass", "os"];

#[derive(Default)]
struct UiState {
    undo: Vec<Vec<f32>>,
    redo: Vec<Vec<f32>>,
    last: Option<Vec<f32>>,
    slots: [Option<Vec<f32>>; 2],
    slot: usize,
    preset: Option<usize>,
    menu: bool,
}

pub fn create(params: Arc<CseqParams>, meters: Arc<SharedMeters>) -> Option<Box<dyn Editor>> {
    let state = params.editor_state.clone();
    create_egui_editor(
        state,
        UiState::default(),
        |ctx, _| {
            ctx.set_visuals(egui::Visuals::light());
        },
        move |ctx, setter, st| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(BG))
                .show(ctx, |ui| draw(ui, &params, &meters, setter, st));
            ctx.request_repaint();
        },
    )
}

// ---------- Zustand, Presets, Undo, A/B ----------

fn snapshot(params: &CseqParams) -> Vec<f32> {
    params.param_map().iter().map(|(_, p, _)| unsafe { p.unmodulated_normalized_value() }).collect()
}

fn apply(params: &CseqParams, setter: &ParamSetter, values: &[f32]) {
    for ((id, p, _), v) in params.param_map().iter().zip(values) {
        if EXCLUDED.contains(&id.as_str()) {
            continue;
        }
        unsafe {
            if (p.unmodulated_normalized_value() - v).abs() > 1e-7 {
                setter.raw_context.raw_begin_set_parameter(*p);
                setter.raw_context.raw_set_parameter_normalized(*p, *v);
                setter.raw_context.raw_end_set_parameter(*p);
            }
        }
    }
}

fn preset_values(params: &CseqParams, idx: usize) -> Vec<f32> {
    let pr = &PRESETS[idx];
    params
        .param_map()
        .iter()
        .map(|(id, p, _)| unsafe {
            match pr.values.iter().find(|(k, _)| *k == id.as_str()) {
                Some((_, plain)) => p.preview_normalized(*plain),
                None => p.default_normalized_value(),
            }
        })
        .collect()
}

fn load_preset(params: &CseqParams, setter: &ParamSetter, st: &mut UiState, idx: usize) {
    let cur = snapshot(params);
    let v = preset_values(params, idx);
    st.undo.push(cur);
    st.redo.clear();
    apply(params, setter, &v);
    st.last = Some(snapshot(params));
    st.preset = Some(idx);
}

fn track_undo(ctx: &egui::Context, params: &CseqParams, st: &mut UiState) {
    if ctx.input(|i| i.pointer.any_down()) {
        return;
    }
    let snap = snapshot(params);
    match st.last.take() {
        Some(l) if l != snap => {
            st.undo.push(l);
            if st.undo.len() > 200 {
                st.undo.remove(0);
            }
            st.redo.clear();
        }
        _ => {}
    }
    st.last = Some(snap);
}

// ---------- Zeichenhilfen ----------

fn text(p: &Painter, pos: Pos2, align: Align2, s: &str, size: f32, color: Color32) -> Rect {
    p.text(pos, align, s, FontId::proportional(size), color)
}

fn dotted_h(p: &Painter, x0: f32, x1: f32, y: f32) {
    let mut x = x0;
    while x < x1 {
        p.line_segment([Pos2::new(x, y), Pos2::new((x + 1.5).min(x1), y)], Stroke::new(1.0_f32, DOT));
        x += 4.0;
    }
}

fn dir(t: f32) -> Vec2 {
    let a = (-135.0 + 270.0 * t).to_radians();
    Vec2::new(a.sin(), -a.cos())
}

#[allow(clippy::too_many_arguments)]
fn knob<P: Param>(ui: &mut Ui, setter: &ParamSetter, p: &P, c: Pos2, r: f32, label: &str, bipolar: bool, cap: Cap) {
    let rect = Rect::from_center_size(c, Vec2::splat(r * 2.0));
    let id = ui.id().with(p.name());
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let steps = p.step_count();
    if resp.drag_started() {
        setter.begin_set_parameter(p);
        // Ungerasteter Zwischenwert, damit auch gerastete Regler (Ratio, Release) dem Ziehen folgen
        let v0 = p.unmodulated_normalized_value();
        ui.data_mut(|d| d.insert_temp(id, v0));
    }
    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let d = -resp.drag_delta().y / if fine { 900.0 } else { 220.0 };
        let cur = ui.data(|dt| dt.get_temp::<f32>(id)).unwrap_or_else(|| p.unmodulated_normalized_value());
        let nv = (cur + d).clamp(0.0, 1.0);
        ui.data_mut(|dt| dt.insert_temp(id, nv));
        setter.set_parameter_normalized(p, nv);
    }
    if resp.drag_stopped() {
        setter.end_set_parameter(p);
    }
    if resp.double_clicked() {
        setter.begin_set_parameter(p);
        setter.set_parameter_normalized(p, p.default_normalized_value());
        setter.end_set_parameter(p);
    }
    if resp.hovered() && !resp.dragged() {
        let s = ui.input(|i| i.smooth_scroll_delta.y);
        if s != 0.0 {
            let cur = p.unmodulated_normalized_value();
            let nv = match steps {
                Some(n) if n > 0 => {
                    // Gerastet: Mausrad sammeln, je ~40 Punkte eine Stufe
                    let sid = id.with("wheel");
                    let acc = ui.data(|dt| dt.get_temp::<f32>(sid)).unwrap_or(0.0) + s / 40.0;
                    let whole = acc.trunc();
                    ui.data_mut(|dt| dt.insert_temp(sid, acc - whole));
                    cur + whole / n as f32
                }
                _ => cur + s / 1500.0,
            };
            if nv != cur {
                setter.begin_set_parameter(p);
                setter.set_parameter_normalized(p, nv.clamp(0.0, 1.0));
                setter.end_set_parameter(p);
            }
        }
    }

    let v = p.unmodulated_normalized_value();
    let painter = ui.painter();
    let ticks = 27;
    for i in 0..=ticks {
        let t = i as f32 / ticks as f32;
        let on = if bipolar {
            (t - 0.5) * (v - 0.5) >= 0.0 && (t - 0.5).abs() <= (v - 0.5).abs() + 1e-3 && (v - 0.5).abs() > 0.004
        } else {
            t <= v + 1e-3
        };
        let d = dir(t);
        painter.line_segment([c + d * (r - 6.0), c + d * r], Stroke::new(2.0_f32, if on { ORANGE } else { DOT }));
    }
    let (fill, edge, pointer) = cap.colors();
    let br = r - 8.0;
    painter.circle_filled(c + Vec2::new(0.0, 1.5), br, SHADOW);
    painter.circle_filled(c, br, fill);
    painter.circle_stroke(c, br, Stroke::new(1.0_f32, edge));
    let d = dir(v);
    painter.line_segment([c + d * (br - 3.0), c + d * (br - 14.0)], Stroke::new(2.5_f32, pointer));

    text(painter, Pos2::new(c.x, c.y + r + 8.0), Align2::CENTER_CENTER, label, 10.0, LABEL);
    let value = p.normalized_value_to_string(v, true);
    text(painter, Pos2::new(c.x, c.y + r + 21.0), Align2::CENTER_CENTER, &value, 11.0, TEXT);
    resp.on_hover_cursor(CursorIcon::ResizeVertical);
}

/// Pillen-Taste; gibt `true` bei Klick zurück.
fn button(ui: &mut Ui, rect: Rect, label: &str, active: bool, id: &str) -> bool {
    let resp = ui.interact(rect, ui.id().with(id), Sense::click());
    let painter = ui.painter();
    let (fill, stroke) = if active { (ORANGE, ORANGE) } else { (KEY, LINE) };
    let cr = CornerRadius::same((rect.height() / 2.0) as u8);
    painter.rect_filled(rect, cr, fill);
    painter.rect_stroke(rect, cr, Stroke::new(1.0_f32, stroke), StrokeKind::Inside);
    text(painter, rect.center(), Align2::CENTER_CENTER, label, 10.0, TEXT);
    resp.clicked()
}

fn toggle(ui: &mut Ui, setter: &ParamSetter, p: &BoolParam, rect: Rect, label: &str) {
    if button(ui, rect, label, p.value(), p.name()) {
        setter.begin_set_parameter(p);
        setter.set_parameter(p, !p.value());
        setter.end_set_parameter(p);
    }
}

fn pill(x: f32, y: f32, w: f32) -> Rect {
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 26.0))
}

fn section_title(p: &Painter, x: f32, y: f32, num: &str, title: &str) {
    let r = text(p, Pos2::new(x, y), Align2::LEFT_CENTER, num, 11.0, LABEL);
    text(p, Pos2::new(r.max.x + 6.0, y), Align2::LEFT_CENTER, title, 11.0, TEXT);
}

fn to_db(v: f32) -> f32 {
    20.0 * v.max(1e-6).log10()
}

fn gr_meter(p: &Painter, x: f32, y: f32, title: &str, gr: f32, color: Color32) {
    text(p, Pos2::new(x + 17.0, y), Align2::CENTER_CENTER, title, 9.0, LABEL);
    let top = y + 9.0;
    p.rect_filled(Rect::from_min_size(Pos2::new(x, top), Vec2::new(36.0, 138.0)), CornerRadius::same(4), DISPLAY);
    for (i, step) in GR_STEPS.iter().enumerate() {
        let sy = top + 6.0 + i as f32 * 13.0;
        let lit = gr >= step - 0.5;
        p.rect_filled(
            Rect::from_min_size(Pos2::new(x + 4.0, sy), Vec2::new(10.0, 9.0)),
            CornerRadius::same(1),
            if lit { color } else { LED_OFF },
        );
        text(p, Pos2::new(x + 18.0, sy + 4.5), Align2::LEFT_CENTER, &format!("{step}"), 8.0, DOT);
    }
}

// ---------- Fenster ----------

fn draw(ui: &mut Ui, params: &CseqParams, meters: &SharedMeters, setter: &ParamSetter, st: &mut UiState) {
    let p = params;
    let painter = ui.painter().clone();
    let w = WINDOW_W as f32;

    // Rahmenlinien
    painter.line_segment([Pos2::new(0.0, 60.0), Pos2::new(w, 60.0)], Stroke::new(1.0_f32, LINE));
    painter.line_segment([Pos2::new(0.0, FIELDS_BOTTOM), Pos2::new(w, FIELDS_BOTTOM)], Stroke::new(1.0_f32, LINE));
    painter.line_segment([Pos2::new(0.0, BAR_TOP), Pos2::new(w, BAR_TOP)], Stroke::new(1.0_f32, LINE));
    for x in [170.0, 500.0, 830.0] {
        painter.line_segment([Pos2::new(x, 60.0), Pos2::new(x, FIELDS_BOTTOM)], Stroke::new(1.0_f32, LINE));
    }

    // Kopf
    let r = text(&painter, Pos2::new(24.0, 31.0), Align2::LEFT_CENTER, "thisismade", 13.0, LABEL);
    let r = text(&painter, Pos2::new(r.max.x + 10.0, 30.0), Align2::LEFT_CENTER, "CSEQ-B", 22.0, TEXT);
    text(&painter, Pos2::new(r.max.x + 18.0, 31.0), Align2::LEFT_CENTER, "B-SERIES CHANNEL STRIP · EQ · DYNAMICS", 11.0, LABEL);
    let stereo = meters.stereo.load(Ordering::Relaxed);
    let os = p.oversampling.value();
    let info = format!("{} · {}", if stereo { "STEREO" } else { "MONO" }, match os {
        Oversampling::X1 => "1x",
        Oversampling::X2 => "2x OS",
        Oversampling::X4 => "4x OS",
    });
    let r = text(&painter, Pos2::new(w - 24.0, 31.0), Align2::RIGHT_CENTER, &info, 11.0, LABEL);
    painter.circle_filled(Pos2::new(r.min.x - 10.0, 31.0), 4.0, if p.bypass.value() { DOT } else { ORANGE });

    // 01 Input / Filter
    section_title(&painter, 12.0, 76.0, "01", "INPUT / FILTERS");
    knob(ui, setter, &p.input, Pos2::new(85.0, 121.0), 29.0, "INPUT", true, Cap::Grey);
    knob(ui, setter, &p.mic, Pos2::new(85.0, 219.0), 29.0, "MIC · PRE", false, Cap::Red);
    // Sättigungsanzeige der Vorstufe: aus, grün (leicht), orange (mittel), rot (stark)
    let sat = meters.pre_sat.load(Ordering::Relaxed);
    let sat_col = if !p.pre.value() || sat < 0.002 {
        DOT
    } else if sat < 0.02 {
        GREEN
    } else if sat < 0.08 {
        ORANGE
    } else {
        RED
    };
    painter.circle_filled(Pos2::new(127.0, 196.0), 4.0, sat_col);
    knob(ui, setter, &p.hpf, Pos2::new(85.0, 317.0), 29.0, "HPF", false, Cap::Grey);
    knob(ui, setter, &p.lpf, Pos2::new(85.0, 415.0), 29.0, "LPF", false, Cap::Grey);
    toggle(ui, setter, &p.pre, pill(36.0, 493.0, 52.0), "PRE");
    toggle(ui, setter, &p.phase, pill(94.0, 493.0, 40.0), "Ø");
    toggle(ui, setter, &p.flt_sc, pill(36.0, 525.0, 98.0), "FLT › S/C");

    // 02 EQ
    section_title(&painter, 186.0, 76.0, "02", "EQUALISER · 4 BAND");
    let rows: [(&str, f32); 4] = [("HF", 92.0), ("HMF", 190.0), ("LMF", 288.0), ("LF", 386.0)];
    for (i, (name, y)) in rows.iter().enumerate() {
        let cy = y + 34.0;
        text(&painter, Pos2::new(186.0, cy), Align2::LEFT_CENTER, name, 12.0, TEXT);
        if i < 3 {
            dotted_h(&painter, 186.0, 484.0, y + 94.0);
        }
    }
    let kx = [256.0, 322.0, 388.0];
    let kr = 27.0;
    knob(ui, setter, &p.hf_gain, Pos2::new(kx[0], 126.0), kr, "GAIN", true, Cap::Blue);
    knob(ui, setter, &p.hf_freq, Pos2::new(kx[1], 126.0), kr, "FREQ", false, Cap::Grey);
    toggle(ui, setter, &p.hf_bell, pill(436.0, 113.0, 48.0), "BELL");
    knob(ui, setter, &p.hmf_gain, Pos2::new(kx[0], 224.0), kr, "GAIN", true, Cap::Blue);
    knob(ui, setter, &p.hmf_freq, Pos2::new(kx[1], 224.0), kr, "FREQ", false, Cap::Grey);
    knob(ui, setter, &p.hmf_q, Pos2::new(kx[2], 224.0), kr, "Q", false, Cap::Grey);
    knob(ui, setter, &p.lmf_gain, Pos2::new(kx[0], 322.0), kr, "GAIN", true, Cap::Blue);
    knob(ui, setter, &p.lmf_freq, Pos2::new(kx[1], 322.0), kr, "FREQ", false, Cap::Grey);
    knob(ui, setter, &p.lmf_q, Pos2::new(kx[2], 322.0), kr, "Q", false, Cap::Grey);
    knob(ui, setter, &p.lf_gain, Pos2::new(kx[0], 420.0), kr, "GAIN", true, Cap::Blue);
    knob(ui, setter, &p.lf_freq, Pos2::new(kx[1], 420.0), kr, "FREQ", false, Cap::Grey);
    toggle(ui, setter, &p.lf_bell, pill(436.0, 407.0, 48.0), "BELL");
    text(&painter, Pos2::new(186.0, 512.0), Align2::LEFT_CENTER, "EQ", 10.0, LABEL);
    toggle(ui, setter, &p.eq_in, pill(186.0, 524.0, 64.0), "EQ IN");
    toggle(ui, setter, &p.eq_sc, pill(256.0, 524.0, 80.0), "EQ › S/C");

    // 03 Dynamics
    section_title(&painter, 516.0, 76.0, "03", "DYNAMICS");
    let comp_gr = meters.comp_gr.load(Ordering::Relaxed);
    let gate_gr = meters.gate_gr.load(Ordering::Relaxed);
    let dx = [546.0, 610.0, 674.0, 738.0];
    // Kompressor (graue Kappen)
    text(&painter, Pos2::new(516.0, 100.0), Align2::LEFT_CENTER, "COMPRESSOR", 12.0, TEXT);
    knob(ui, setter, &p.c_ratio, Pos2::new(dx[0], 140.0), kr, "RATIO", false, Cap::Grey);
    knob(ui, setter, &p.c_thr, Pos2::new(dx[1], 140.0), kr, "THRESH", false, Cap::Grey);
    knob(ui, setter, &p.c_rel, Pos2::new(dx[2], 140.0), kr, "RELEASE", false, Cap::Grey);
    knob(ui, setter, &p.c_mix, Pos2::new(dx[3], 140.0), kr, "MIX", false, Cap::Grey);
    text(&painter, Pos2::new(516.0, 213.0), Align2::LEFT_CENTER, "RATIO: OUT · 2 · 4 · 10 · DS", 9.0, LABEL);
    text(&painter, Pos2::new(516.0, 227.0), Align2::LEFT_CENTER, "RELEASE: DS · 0.2 · 0.4 · 0.8 · 1.6 · AUTO", 9.0, LABEL);
    gr_meter(&painter, 778.0, 98.0, "COMP", comp_gr, ORANGE);
    dotted_h(&painter, 516.0, 814.0, 267.0);
    // Gate / Expander (grüne Kappen)
    text(&painter, Pos2::new(516.0, 288.0), Align2::LEFT_CENTER, "GATE / EXPANDER", 12.0, TEXT);
    knob(ui, setter, &p.g_range, Pos2::new(dx[0], 328.0), kr, "RANGE", false, Cap::Green);
    knob(ui, setter, &p.g_thr, Pos2::new(dx[1], 328.0), kr, "THRESH", false, Cap::Green);
    knob(ui, setter, &p.g_rel, Pos2::new(dx[2], 328.0), kr, "RELEASE", false, Cap::Green);
    toggle(ui, setter, &p.g_exp, pill(516.0, 396.0, 48.0), "EXP");
    gr_meter(&painter, 778.0, 286.0, "GATE", gate_gr, GREEN);
    dotted_h(&painter, 516.0, 814.0, 455.0);
    // Routing
    text(&painter, Pos2::new(516.0, 474.0), Align2::LEFT_CENTER, "ROUTING", 10.0, LABEL);
    toggle(ui, setter, &p.dyn_in, pill(516.0, 486.0, 68.0), "DYN IN");
    toggle(ui, setter, &p.dyn_pre, pill(590.0, 486.0, 88.0), "DYN PRE EQ");
    toggle(ui, setter, &p.ext_sc, pill(684.0, 486.0, 68.0), "EXT S/C");
    toggle(ui, setter, &p.sc_listen, pill(516.0, 518.0, 84.0), "S/C LISTEN");

    // 04 Output
    section_title(&painter, 846.0, 76.0, "04", "OUTPUT");
    io_meters(ui, &painter, meters);
    knob(ui, setter, &p.fader, Pos2::new(900.0, 446.0), 29.0, "FADER · VCA", false, Cap::Grey);
    knob(ui, setter, &p.output, Pos2::new(975.0, 446.0), 29.0, "OUTPUT", true, Cap::Grey);
    knob(ui, setter, &p.width, Pos2::new(1050.0, 446.0), 29.0, "WIDTH", true, Cap::Blue);
    toggle(ui, setter, &p.auto_gain, pill(895.0, 520.0, 84.0), "AUTO GAIN");
    toggle(ui, setter, &p.bypass, pill(985.0, 520.0, 72.0), "BYPASS");
    text(&painter, Pos2::new(846.0, 600.0), Align2::LEFT_CENTER, "Doppelklick: Grundstellung · Shift: fein", 10.0, LABEL);

    // 05 EQ-Kurve
    eq_curve(ui, &painter, params, setter);

    bottom_bar(ui, &painter, params, setter, st);
    track_undo(ui.ctx(), params, st);
}

/// Frequenzgang von Filtern und EQ (20 Hz – 20 kHz, ±18 dB) mit ziehbaren Punkten je Band.
fn eq_curve(ui: &mut Ui, painter: &Painter, p: &CseqParams, setter: &ParamSetter) {
    section_title(painter, 16.0, FIELDS_BOTTOM + 13.0, "05", "EQ CURVE");
    text(
        painter,
        Pos2::new(1104.0, FIELDS_BOTTOM + 13.0),
        Align2::RIGHT_CENTER,
        "Filter + EQ · 20 Hz – 20 kHz · ±18 dB · Punkte ziehen = Frequenz und Gain",
        10.0,
        LABEL,
    );
    let rect = Rect::from_min_max(Pos2::new(16.0, FIELDS_BOTTOM + 27.0), Pos2::new(1104.0, FIELDS_BOTTOM + 265.0));
    painter.rect_filled(rect, CornerRadius::same(8), DISPLAY);
    let width = rect.width();
    let mid = rect.center().y;
    let half = rect.height() / 2.0;
    let fx = |f: f32| rect.min.x + (f / 20.0).log10() / 3.0 * width;
    let xf = |x: f32| 20.0 * 10f32.powf((x - rect.min.x) / width * 3.0);
    let gy = |db: f32| mid - db.clamp(-18.0, 18.0) / 18.0 * half;

    // Raster
    for (f, label) in [(50.0, "50"), (100.0, "100"), (200.0, "200"), (500.0, "500"), (1000.0, "1k"), (2000.0, "2k"), (5000.0, "5k"), (10000.0, "10k")] {
        let x = fx(f);
        painter.line_segment([Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)], Stroke::new(1.0_f32, GRID));
        text(painter, Pos2::new(x, rect.max.y - 8.0), Align2::CENTER_CENTER, label, 9.0, DISPLAY_TEXT);
    }
    for d in [-12.0f32, -6.0, 6.0, 12.0] {
        painter.line_segment([Pos2::new(rect.min.x, gy(d)), Pos2::new(rect.max.x, gy(d))], Stroke::new(1.0_f32, GRID));
    }
    painter.line_segment([Pos2::new(rect.min.x, mid), Pos2::new(rect.max.x, mid)], Stroke::new(1.0_f32, GRID_ZERO));
    for (d, label) in [(12.0f32, "+12"), (0.0, "0 dB"), (-12.0, "−12")] {
        text(painter, Pos2::new(rect.max.x - 4.0, gy(d) - 7.0), Align2::RIGHT_CENTER, label, 9.0, DISPLAY_TEXT);
    }

    // Kurve: dieselben Filter wie im Klangteil, bei hoher Rate gerechnet (zeigt den Verlauf ohne Höhenverbiegung)
    const FS: f64 = 384_000.0;
    let fset = FilterSettings { hpf_hz: p.hpf.value() as f64, lpf_hz: p.lpf.value() as f64 };
    let eset = EqSettings {
        hf_gain: p.hf_gain.value() as f64,
        hf_freq: p.hf_freq.value() as f64,
        hf_bell: p.hf_bell.value(),
        hmf_gain: p.hmf_gain.value() as f64,
        hmf_freq: p.hmf_freq.value() as f64,
        hmf_q: p.hmf_q.value() as f64,
        lmf_gain: p.lmf_gain.value() as f64,
        lmf_freq: p.lmf_freq.value() as f64,
        lmf_q: p.lmf_q.value() as f64,
        lf_gain: p.lf_gain.value() as f64,
        lf_freq: p.lf_freq.value() as f64,
        lf_bell: p.lf_bell.value(),
    };
    let mut flt = Filters::default();
    flt.update(FS, &fset);
    let mut eq = EqBands::default();
    eq.update(FS, &eset);
    let flt_on = !p.flt_sc.value();
    let eq_on = p.eq_in.value() && !p.eq_sc.value();
    let mag_db = |f: f32| -> f32 {
        let mut m = 1.0;
        if flt_on {
            m *= flt.magnitude(FS, f as f64);
        }
        if eq_on {
            m *= eq.magnitude(FS, f as f64);
        }
        (20.0 * m.max(1e-6).log10()) as f32
    };
    let fill = Color32::from_rgba_unmultiplied(0xFD, 0x69, 0x00, 40);
    // Kurve und Fläche bleiben innerhalb des Anzeigefelds
    let clipped = painter.with_clip_rect(rect.shrink(2.0));
    let step = 4.0;
    let n = (width / step) as usize;
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let x = rect.min.x + i as f32 * step;
        let y = gy(mag_db(xf(x)));
        pts.push(Pos2::new(x, y));
    }
    for w in pts.windows(2) {
        let y = (w[0].y + w[1].y) / 2.0;
        clipped.rect_filled(Rect::from_min_max(Pos2::new(w[0].x, y.min(mid)), Pos2::new(w[1].x, y.max(mid))), CornerRadius::ZERO, fill);
    }
    clipped.add(egui::Shape::line(pts, Stroke::new(2.0_f32, if p.bypass.value() { DISPLAY_TEXT } else { ORANGE })));

    // Punkte: EQ-Bänder blau (Frequenz + Gain), Filter grau (nur Frequenz)
    let bands: [(&str, &FloatParam, Option<&FloatParam>, f32, f32); 6] = [
        ("HPF", &p.hpf, None, 16.0, 350.0),
        ("LF", &p.lf_freq, Some(&p.lf_gain), 40.0, 400.0),
        ("LMF", &p.lmf_freq, Some(&p.lmf_gain), 200.0, 2500.0),
        ("HMF", &p.hmf_freq, Some(&p.hmf_gain), 600.0, 7000.0),
        ("HF", &p.hf_freq, Some(&p.hf_gain), 1500.0, 16000.0),
        ("LPF", &p.lpf, None, 3000.0, 22000.0),
    ];
    for (name, freq, gain, fmin, fmax) in bands {
        let f = freq.value();
        let x = fx(f).clamp(rect.min.x + 8.0, rect.max.x - 8.0);
        let y = gy(mag_db(f)).clamp(rect.min.y + 8.0, rect.max.y - 8.0);
        let pos = Pos2::new(x, y);
        let id = ui.id().with(("eq-point", name));
        let resp = ui.interact(Rect::from_center_size(pos, Vec2::splat(20.0)), id, Sense::click_and_drag());
        if resp.drag_started() {
            setter.begin_set_parameter(freq);
            if let Some(g) = gain {
                setter.begin_set_parameter(g);
                let g0 = g.value();
                ui.data_mut(|d| d.insert_temp(id, g0));
            }
        }
        if resp.dragged() {
            if let Some(pt) = resp.interact_pointer_pos() {
                let x = pt.x.clamp(rect.min.x, rect.max.x);
                setter.set_parameter(freq, xf(x).clamp(fmin, fmax));
            }
            if let Some(g) = gain {
                let cur = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or_else(|| g.value());
                let nv = (cur - resp.drag_delta().y / half * 18.0).clamp(-15.0, 15.0);
                ui.data_mut(|d| d.insert_temp(id, nv));
                setter.set_parameter(g, nv);
            }
        }
        if resp.drag_stopped() {
            setter.end_set_parameter(freq);
            if let Some(g) = gain {
                setter.end_set_parameter(g);
            }
        }
        if resp.double_clicked() {
            let target = gain.unwrap_or(freq);
            setter.begin_set_parameter(target);
            setter.set_parameter(target, target.default_plain_value());
            setter.end_set_parameter(target);
        }
        // Filter am Anschlag (aus): nur ein kleiner Ring am Rand, ohne Beschriftung
        let filter_off = gain.is_none() && (f <= fmin + 0.01 || f >= fmax - 0.5);
        if filter_off {
            painter.circle_stroke(pos, 4.0, Stroke::new(1.5_f32, DISPLAY_TEXT));
        } else {
            let (cap, _, _) = if gain.is_some() { Cap::Blue.colors() } else { Cap::Grey.colors() };
            painter.circle_filled(pos, 5.5, Color32::WHITE);
            painter.circle_filled(pos, 4.0, cap);
            let ty = if y > rect.min.y + 24.0 { y - 13.0 } else { y + 14.0 };
            let tx = x.clamp(rect.min.x + 14.0, rect.max.x - 40.0);
            text(painter, Pos2::new(tx, ty), Align2::CENTER_CENTER, name, 9.0, BG);
        }
        resp.on_hover_cursor(if gain.is_some() { CursorIcon::Move } else { CursorIcon::ResizeHorizontal });
    }
}

fn io_meters(ui: &mut Ui, painter: &Painter, m: &SharedMeters) {
    let bx = Rect::from_min_size(Pos2::new(846.0, 92.0), Vec2::new(258.0, 304.0));
    painter.rect_filled(bx, CornerRadius::same(10), DISPLAY);
    let top = 114.0;
    let h = 242.0;
    let bottom = top + h;
    let ypos = |db: f32| bottom - ((db + 60.0) / 60.0).clamp(0.0, 1.0) * h;
    for d in [0, -6, -12, -18, -24, -36, -48, -60] {
        let s = if d == 0 { "0".to_string() } else { format!("−{}", -d) };
        text(painter, Pos2::new(975.0, ypos(d as f32)), Align2::CENTER_CENTER, &s, 9.0, DOT);
    }
    let stereo = m.stereo.load(Ordering::Relaxed);
    let groups = [
        ("IN", [883.0, 911.0], &m.in_peak, &m.in_rms, &m.in_clip),
        ("OUT", [1015.0, 1043.0], &m.out_peak, &m.out_rms, &m.out_clip),
    ];
    for (name, xs, peak, rms, clip) in groups {
        let mut max_db = -100.0f32;
        for (i, x) in xs.iter().enumerate() {
            let c = if stereo { i } else { 0 };
            let pk = to_db(peak[c].load(Ordering::Relaxed));
            let rm = to_db(rms[c].load(Ordering::Relaxed));
            max_db = max_db.max(pk);
            let led = Rect::from_min_size(Pos2::new(*x, top - 8.0), Vec2::new(24.0, 5.0));
            let clipped = clip[c].load(Ordering::Relaxed);
            painter.rect_filled(led, CornerRadius::same(1), if clipped { RED } else { LED_OFF });
            let hit = ui.interact(led.expand(4.0), ui.id().with((name, i, "clip")), Sense::click());
            if hit.clicked() {
                clip[c].store(false, Ordering::Relaxed);
            }
            let bar = Rect::from_min_size(Pos2::new(*x, top), Vec2::new(24.0, h));
            painter.rect_filled(bar, CornerRadius::same(2), TRACK);
            let y = ypos(rm);
            let red_y = ypos(-10.0);
            if y < bottom {
                painter.rect_filled(Rect::from_min_max(Pos2::new(*x, y.max(red_y)), Pos2::new(x + 24.0, bottom)), CornerRadius::ZERO, ORANGE);
                if y < red_y {
                    painter.rect_filled(Rect::from_min_max(Pos2::new(*x, y), Pos2::new(x + 24.0, red_y)), CornerRadius::ZERO, RED);
                }
            }
            if pk > -60.0 {
                let py = ypos(pk);
                painter.rect_filled(Rect::from_min_max(Pos2::new(*x, py - 1.0), Pos2::new(x + 24.0, py + 1.0)), CornerRadius::ZERO, BG);
            }
        }
        let cx = (xs[0] + xs[1] + 24.0) / 2.0;
        text(painter, Pos2::new(cx, bottom + 14.0), Align2::CENTER_CENTER, name, 10.0, DOT);
        let v = if max_db <= -60.0 { "−∞".to_string() } else { format!("{max_db:.1}").replace('-', "−") };
        text(painter, Pos2::new(cx, bottom + 28.0), Align2::CENTER_CENTER, &v, 10.0, ORANGE);
    }
}

fn bottom_bar(ui: &mut Ui, painter: &Painter, params: &CseqParams, setter: &ParamSetter, st: &mut UiState) {
    let y = BAR_TOP + 13.0;
    let b = |x: f32, w: f32| Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 30.0));

    if button(ui, b(20.0, 52.0), "undo", false, "undo") {
        if let Some(v) = st.undo.pop() {
            st.redo.push(snapshot(params));
            apply(params, setter, &v);
            st.last = Some(snapshot(params));
        }
    }
    if button(ui, b(78.0, 52.0), "redo", false, "redo") {
        if let Some(v) = st.redo.pop() {
            st.undo.push(snapshot(params));
            apply(params, setter, &v);
            st.last = Some(snapshot(params));
        }
    }
    painter.line_segment([Pos2::new(140.0, y + 4.0), Pos2::new(140.0, y + 26.0)], Stroke::new(1.0_f32, LINE));
    for (i, (x, l)) in [(150.0, "A"), (190.0, "B")].iter().enumerate() {
        if button(ui, b(*x, 34.0), l, st.slot == i, l) && st.slot != i {
            let cur = snapshot(params);
            st.slots[st.slot] = Some(cur.clone());
            match st.slots[i].clone() {
                Some(v) => apply(params, setter, &v),
                None => st.slots[i] = Some(cur),
            }
            st.slot = i;
            st.last = Some(snapshot(params));
        }
    }
    painter.line_segment([Pos2::new(234.0, y + 4.0), Pos2::new(234.0, y + 26.0)], Stroke::new(1.0_f32, LINE));

    let n = PRESETS.len();
    if button(ui, b(244.0, 30.0), "‹", false, "prev") {
        let i = st.preset.map(|i| (i + n - 1) % n).unwrap_or(0);
        load_preset(params, setter, st, i);
    }
    let disp = Rect::from_min_size(Pos2::new(282.0, y), Vec2::new(300.0, 30.0));
    let resp = ui.interact(disp, ui.id().with("preset-display"), Sense::click());
    painter.rect_filled(disp, CornerRadius::same(6), DISPLAY);
    match st.preset {
        Some(i) => {
            let pr = &PRESETS[i];
            let r = text(painter, Pos2::new(disp.min.x + 12.0, disp.center().y), Align2::LEFT_CENTER, pr.category, 12.0, ORANGE);
            text(painter, Pos2::new(r.max.x + 6.0, disp.center().y), Align2::LEFT_CENTER, &format!("· {}", pr.name), 12.0, BG);
            text(painter, Pos2::new(disp.max.x - 24.0, disp.center().y), Align2::RIGHT_CENTER, &format!("{} / {}", i + 1, n), 11.0, DOT);
        }
        None => {
            text(painter, Pos2::new(disp.min.x + 12.0, disp.center().y), Align2::LEFT_CENTER, "Presets", 12.0, BG);
            text(painter, Pos2::new(disp.max.x - 24.0, disp.center().y), Align2::RIGHT_CENTER, &format!("{n}"), 11.0, DOT);
        }
    }
    // Aufklapp-Dreieck
    let tc = Pos2::new(disp.max.x - 12.0, disp.center().y);
    painter.add(egui::Shape::convex_polygon(
        vec![Pos2::new(tc.x - 4.0, tc.y - 2.0), Pos2::new(tc.x + 4.0, tc.y - 2.0), Pos2::new(tc.x, tc.y + 3.0)],
        DOT,
        Stroke::NONE,
    ));
    if resp.clicked() {
        st.menu = !st.menu;
    }
    if button(ui, b(588.0, 30.0), "›", false, "next") {
        let i = st.preset.map(|i| (i + 1) % n).unwrap_or(0);
        load_preset(params, setter, st, i);
    }

    text(painter, Pos2::new(900.0, y + 15.0), Align2::RIGHT_CENTER, "OVERSAMPLING", 10.0, LABEL);
    let os = params.oversampling.value();
    for (x, l, v) in [(910.0, "1x", Oversampling::X1), (946.0, "2x", Oversampling::X2), (982.0, "4x", Oversampling::X4)] {
        if button(ui, Rect::from_min_size(Pos2::new(x, y + 2.0), Vec2::new(32.0, 26.0)), l, os == v, l) {
            setter.begin_set_parameter(&params.oversampling);
            setter.set_parameter(&params.oversampling, v);
            setter.end_set_parameter(&params.oversampling);
        }
    }
    text(painter, Pos2::new(1100.0, y + 15.0), Align2::RIGHT_CENTER, &format!("v{}", env!("CARGO_PKG_VERSION")), 10.0, LABEL);

    if st.menu {
        preset_menu(ui, params, setter, st, resp.clicked());
    }
}

fn preset_menu(ui: &mut Ui, params: &CseqParams, setter: &ParamSetter, st: &mut UiState, just_opened: bool) {
    let ctx = ui.ctx().clone();
    let mut chosen = None;
    let area = egui::Area::new(egui::Id::new("cseq-preset-menu"))
        .pivot(Align2::LEFT_BOTTOM)
        .fixed_pos(Pos2::new(282.0, BAR_TOP - 8.0))
        .order(egui::Order::Foreground)
        .show(&ctx, |ui| {
            egui::Frame::NONE
                .fill(KEY)
                .stroke(Stroke::new(1.0_f32, LINE))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(300.0);
                    egui::ScrollArea::vertical().max_height(540.0).show(ui, |ui| {
                        let mut last_cat = "";
                        for (i, pr) in PRESETS.iter().enumerate() {
                            if pr.category != last_cat {
                                last_cat = pr.category;
                                ui.add_space(4.0);
                                ui.label(egui::RichText::new(pr.category).size(10.0).color(ORANGE).strong());
                            }
                            let sel = st.preset == Some(i);
                            if ui.selectable_label(sel, egui::RichText::new(pr.name).size(12.0).color(TEXT)).clicked() {
                                chosen = Some(i);
                            }
                        }
                    });
                });
        });
    if let Some(i) = chosen {
        load_preset(params, setter, st, i);
        st.menu = false;
    } else if !just_opened && ctx.input(|i| i.pointer.any_click()) && !area.response.contains_pointer() {
        st.menu = false;
    }
}
