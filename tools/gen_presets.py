#!/usr/bin/env python3
"""Erzeugt plugin/src/presets.rs aus der Preset-Liste unten (eigene Einstellungen, keine Kopien)."""
import math
import pathlib

# Kurzschreibweise (wie beim CSEQ-G, Werte werden auf die Regler des CSEQ-B umgerechnet):
# hp lp | hf(g,f,bell) hm(g,f,q,x3) lm(g,f,q,d3) lf(g,f,bell) | c(ratio,thr,rel,fast,mix) | g(range,thr,rel,hold,exp) | weitere Schlüssel direkt
# Umrechnung: Ratio und Release rasten auf die nächste Stufe, x3 und d3 fließen in die Frequenz ein,
# drive wird zu Mic-Pre, FAST ATK / PEAK / HOLD entfallen (gibt es am CSEQ-B nicht).
RATIO = {"out": 0, 2: 1, 4: 2, 10: 3, "ds": 4}
RELEASE = {"ds": 0, 0.2: 1, 0.4: 2, 0.8: 3, 1.6: 4, "auto": 5}

def ratio_step(r):
    if r in RATIO: return float(RATIO[r])
    if r < 1.25: return 0.0
    if r < 2.9: return 1.0
    if r < 6.5: return 2.0
    return 3.0

def release_step(t):
    if t in RELEASE: return float(RELEASE[t])
    steps = [0.2, 0.4, 0.8, 1.6]
    return float(1 + min(range(4), key=lambda i: abs(math.log(t / steps[i]))))

def clamp(x, lo, hi): return max(lo, min(hi, x))

def P(cat, name, hp=None, lp=None, hf=None, hm=None, lm=None, lf=None, c=None, g=None, **kw):
    v = {}
    if hp: v["hpf"] = hp
    if lp: v["lpf"] = lp
    if hf: v["hfg"], v["hff"] = hf[0], hf[1]; v["hfb"] = 1.0 if len(hf) > 2 and hf[2] else 0.0
    if hm: v["hmg"], v["hmf"], v["hmq"] = hm[0], clamp(hm[1] * (3 if len(hm) > 3 and hm[3] else 1), 600, 7000), hm[2]
    if lm: v["lmg"], v["lmf"], v["lmq"] = lm[0], clamp(lm[1] / (3 if len(lm) > 3 and lm[3] else 1), 200, 2500), lm[2]
    if lf: v["lfg"], v["lff"] = lf[0], clamp(lf[1], 40, 400); v["lfb"] = 1.0 if len(lf) > 2 and lf[2] else 0.0
    if c:
        v["cra"], v["cth"], v["crl"] = ratio_step(c[0]), c[1], release_step(c[2])
        if len(c) > 4: v["cmx"] = c[4]
    if g:
        v["gra"], v["gth"], v["grl"] = g[0], g[1], clamp(g[2], 0.1, 1.6)
        if len(g) > 4: v["gex"] = 1.0 if g[4] else 0.0
    for k, x in kw.items():
        if k in ("cfa", "cpk", "gfa", "gho"):
            continue
        if k == "drive":
            v["pre"] = 1.0
            v["mic"] = round(20 + 50 * float(x))
        else:
            v[k] = float(x)
    return (cat, name, v)

L = []
# ---------- VOCAL (18)
L += [
 P("VOCAL","Pop Lead Upfront", hp=80, hf=(2.5,12000), hm=(1.5,3500,1.5), lm=(-2,400,2), lf=(1,100,True), c=(4,-12,0.3,True), cfa=1),
 P("VOCAL","Pop Lead Air", hp=90, hf=(4,16000), hm=(1,5000,1.2), lm=(-1.5,300,1.5), c=(3,-10,0.4)),
 P("VOCAL","Rap Vocal Punch", hp=100, hf=(2,10000), hm=(3,2500,1.2), lm=(-3,350,1.8), c=(6,-14,0.15,True)),
 P("VOCAL","Rap Vocal Dark", hp=90, hf=(-1.5,8000), hm=(2,1800,1.0), lm=(-2,250,1.5), lf=(1.5,120,True), c=(4,-12,0.2)),
 P("VOCAL","R&B Smooth", hp=70, hf=(3,14000), hm=(-1.5,3000,1.5), lm=(1,200,1.0), c=(3,-10,0.6), cmx=0.8),
 P("VOCAL","Rock Lead Grit", hp=100, hf=(2,8000), hm=(4,2200,1.0), lm=(-3,500,2.0), c=(8,-15,0.15,True), drive=0.35),
 P("VOCAL","Ballad Gentle", hp=70, hf=(2,12000), hm=(-1,2800,1.0), c=(2,-8,0.8)),
 P("VOCAL","Backing Vocals Thin", hp=180, hf=(2,10000), lm=(-4,350,1.2), c=(4,-12,0.3), width=1.3),
 P("VOCAL","Backing Vocals Wide", hp=150, hf=(3,12000), hm=(-1.5,3000,1.0), c=(3,-10,0.4), width=1.6),
 P("VOCAL","Spoken Word", hp=80, lp=14000, hm=(2,3000,1.0), lm=(-2,250,1.5), c=(3,-10,0.4), g=(10,-20,0.3,0.1,True)),
 P("VOCAL","Podcast Voice", hp=90, lp=15000, hf=(1.5,8000), hm=(2,2500,1.0), lm=(-3,300,1.5), c=(4,-14,0.3), g=(15,-22,0.25,0.1,True), auto=1),
 P("VOCAL","De-Harsh", hp=80, hm=(-4,3500,2.0), hf=(1,12000), c=(3,-10,0.3)),
 P("VOCAL","Telephone", hp=350, lp=3500, hm=(6,1500,1.2), c=(6,-15,0.2), drive=0.5),
 P("VOCAL","Megaphone", hp=350, lp=4000, hm=(9,1800,2.0), lm=(-6,400,1.0), c=(21,-15,0.1,True), drive=0.8),
 P("VOCAL","Choir Room", hp=60, hf=(2,10000), lm=(-1.5,300,0.8), c=(2,-6,1.0)),
 P("VOCAL","Shout Control", hp=100, hm=(-2,3000,1.5), c=(10,-8,0.1,True,1.0), cpk=1),
 P("VOCAL","Whisper Lift", hp=120, hf=(5,12000), hm=(2,4000,1.0), c=(4,-18,0.3)),
 P("VOCAL","Doubles Tuck", hp=200, lp=12000, hm=(-2,3000,1.0), c=(4,-12,0.3), out=-3),
]
# ---------- KICK / SNARE / DRUMS (24)
L += [
 P("DRUMS","Kick Click & Thump", hp=30, lf=(5,60,True), lm=(-5,350,1.5), hm=(4,3500,1.5), c=(4,-8,0.15), g=(20,-10,0.15,0.02)),
 P("DRUMS","Kick Deep", hp=25, lp=12000, lf=(6,50), lm=(-4,300,1.2), c=(3,-6,0.3)),
 P("DRUMS","Kick Rock", hp=35, lf=(4,80,True), lm=(-6,400,2.0), hm=(5,2500,1.2), c=(6,-10,0.1,True), g=(25,-8,0.1,0.01)),
 P("DRUMS","Kick Sub 808", hp=25, lf=(4,45,True), lm=(-3,250,1.0), c=(3,-6,0.4), drive=0.3),
 P("DRUMS","Kick Gate Tight", hp=30, lf=(3,60,True), lm=(-4,350,1.5), g=(35,-6,0.1,0.0), gfa=1),
 P("DRUMS","Snare Crack", hp=80, hf=(3,8000), hm=(4,4000,1.2), lm=(2,200,1.5), c=(4,-10,0.2,True), g=(20,-8,0.2,0.03)),
 P("DRUMS","Snare Fat", hp=70, lm=(4,200,1.2), hm=(2,5000,1.0), hf=(2,10000), c=(6,-12,0.3)),
 P("DRUMS","Snare Ring Control", hp=90, lm=(-5,600,2.5), hm=(3,4500,1.2), c=(4,-10,0.2), g=(15,-6,0.15,0.02)),
 P("DRUMS","Snare Bottom", hp=150, hf=(4,10000), lm=(-6,400,1.5), g=(30,-4,0.1,0.01)),
 P("DRUMS","Rimshot", hp=120, hm=(5,2500,1.5), lm=(-3,400,1.5), c=(4,-8,0.1,True)),
 P("DRUMS","Tom Rack", hp=60, lf=(3,110,True), lm=(-5,450,1.8), hm=(3,3500,1.2), g=(25,-6,0.3,0.05)),
 P("DRUMS","Tom Floor", hp=40, lf=(4,80,True), lm=(-5,400,1.5), hm=(3,3000,1.0), g=(25,-6,0.4,0.05)),
 P("DRUMS","Overheads Bright", hp=120, hf=(3,12000), lm=(-2,400,1.0), c=(2,-6,0.4)),
 P("DRUMS","Overheads Cymbal Tame", hp=150, hf=(-2,8000), hm=(-2,4000,1.5), c=(2,-8,0.6)),
 P("DRUMS","Room Smash", hp=60, hf=(2,10000), lm=(-3,500,1.0), c=(21,-20,0.1,True,0.5), drive=0.4),
 P("DRUMS","Room Natural", hp=50, lm=(-2,350,1.0), c=(3,-8,0.6)),
 P("DRUMS","Hi-Hat Clean", hp=300, hf=(2,12000), lm=(-3,1000,1.0), c=(2,-6,0.2)),
 P("DRUMS","Hi-Hat Gate", hp=350, hf=(2,10000), g=(20,-12,0.1,0.0), gfa=1),
 P("DRUMS","Percussion Snap", hp=150, hm=(3,4000,1.2), c=(4,-10,0.1,True)),
 P("DRUMS","Drum Loop Lift", hp=40, hf=(3,10000), lf=(2,70), lm=(-2,400,1.0), c=(4,-12,0.2)),
 P("DRUMS","Clap Wide", hp=200, hm=(3,2000,1.0), hf=(2,10000), width=1.6),
 P("DRUMS","Kick In Out Blend", hp=30, lf=(4,70,True), hm=(3,4000,1.0), lm=(-4,300,1.2), c=(4,-10,0.2,False,0.6)),
 P("DRUMS","Snare Parallel", hp=80, lm=(3,200,1.0), hm=(3,5000,1.0), c=(21,-20,0.2,True,0.4)),
 P("DRUMS","Electronic Kit Tight", hp=30, lf=(3,60), hm=(2,3000,1.0), c=(4,-8,0.1,True), g=(15,-12,0.1,0.01)),
]
# ---------- BASS (12)
L += [
 P("BASS","DI Round", hp=35, lf=(3,80), lm=(-2,250,1.2), hm=(2,800,1.0), c=(4,-12,0.3)),
 P("BASS","DI Growl", hp=40, lf=(2,90), hm=(4,1200,1.2), c=(6,-14,0.2,True), drive=0.4),
 P("BASS","Amp Deep", hp=40, lp=8000, lf=(3,70,True), lm=(-3,300,1.0), c=(4,-12,0.4)),
 P("BASS","Pick Bass Clank", hp=40, hm=(4,2500,1.5), lm=(-2,350,1.0), c=(4,-12,0.2)),
 P("BASS","Slap", hp=35, hf=(3,6000), lm=(-4,400,1.2), lf=(2,80), c=(8,-14,0.1,True)),
 P("BASS","Synth Bass Solid", hp=30, lf=(2,60), lm=(-2,250,1.0), c=(4,-10,0.3)),
 P("BASS","Sub Control", hp=30, lp=6000, lf=(2,45,True), c=(3,-8,0.5)),
 P("BASS","Upright Warm", hp=40, lm=(1.5,200,0.8), hm=(-2,2500,1.0), c=(3,-10,0.5)),
 P("BASS","Bass Even", hp=35, c=(10,-16,0.3,True)),
 P("BASS","Bass Fuzz Tame", hp=50, lp=6000, hm=(-3,2000,1.5), c=(4,-10,0.3), drive=0.6),
 P("BASS","Bass Mono Tight", hp=35, lf=(2,80), c=(4,-12,0.3), width=0.0),
 P("BASS","Reggae Dub", hp=30, lp=4000, lf=(5,70,True), lm=(-3,500,1.0), c=(3,-8,0.6)),
]
# ---------- GUITAR (14)
L += [
 P("GUITAR","Acoustic Strum", hp=90, hf=(3,12000), lm=(-3,250,1.2), hm=(1.5,3000,1.0), c=(3,-10,0.4)),
 P("GUITAR","Acoustic Fingerpick", hp=70, hf=(2,10000), lm=(-2,200,1.0), c=(2,-8,0.6)),
 P("GUITAR","Acoustic Thin Pop", hp=180, hf=(4,12000), lm=(-4,300,1.0), c=(4,-12,0.3)),
 P("GUITAR","Electric Clean Sparkle", hp=90, hf=(3,8000), hm=(2,3500,1.0), lm=(-2,400,1.2), c=(3,-10,0.3)),
 P("GUITAR","Crunch Mid Push", hp=100, lp=12000, hm=(3,1600,1.2), lm=(-2,300,1.2)),
 P("GUITAR","High Gain Tidy", hp=100, lp=10000, lm=(-3,250,1.5), hm=(-2,3500,2.0), hf=(-1,8000)),
 P("GUITAR","Lead Solo Cut", hp=120, hm=(4,2000,1.2), lm=(-2,400,1.0), c=(3,-8,0.3), drive=0.2),
 P("GUITAR","Rhythm Double Wide", hp=110, lp=12000, lm=(-2,300,1.0), width=1.7),
 P("GUITAR","Funk Chop", hp=150, hm=(3,2500,1.0), c=(6,-12,0.1,True), g=(20,-12,0.1,0.0)),
 P("GUITAR","Jangle", hp=150, hf=(4,10000), hm=(2,3000,0.8), c=(4,-12,0.2)),
 P("GUITAR","Muddy Fix", hp=100, lm=(-5,300,1.5)),
 P("GUITAR","Fizz Fix", hp=80, lp=9000, hm=(-3,4500,2.0)),
 P("GUITAR","Slide Smooth", hp=90, hm=(-2,3000,1.5), c=(3,-10,0.5)),
 P("GUITAR","Lo-Fi Radio", hp=350, lp=4500, hm=(6,1500,1.0), drive=0.6, width=0.0),
]
# ---------- KEYS (12)
L += [
 P("KEYS","Piano Pop Bright", hp=50, hf=(3,10000), lm=(-2,300,1.0), c=(3,-10,0.4)),
 P("KEYS","Piano Warm", hp=40, hf=(-1,8000), lm=(1,200,0.8), c=(2,-8,0.6)),
 P("KEYS","Piano Ballad Wide", hp=40, hf=(2,12000), c=(2,-6,0.8), width=1.4),
 P("KEYS","Rhodes Bell", hp=60, hm=(2,2000,1.0), lm=(-2,300,1.0), c=(3,-10,0.4)),
 P("KEYS","Wurli Bite", hp=80, hm=(3,1500,1.2), c=(4,-12,0.3), drive=0.3),
 P("KEYS","Organ Rock", hp=60, lp=12000, hm=(2,1200,1.0), drive=0.4),
 P("KEYS","Synth Pad Clean", hp=120, lm=(-3,400,1.0), hf=(2,12000), width=1.4),
 P("KEYS","Synth Lead Focus", hp=150, hm=(3,2500,1.2), c=(4,-12,0.2)),
 P("KEYS","Synth Pluck Snap", hp=100, hf=(3,8000), c=(4,-10,0.1,True)),
 P("KEYS","Arp Tuck", hp=200, lp=10000, lm=(-2,500,1.0), out=-2),
 P("KEYS","Harpsichord Soft", hp=100, hf=(-2,8000), hm=(-2,3000,1.0)),
 P("KEYS","Mellotron Old", hp=150, lp=6000, hm=(3,1200,1.0), drive=0.3),
]
# ---------- BUS (12)
L += [
 P("BUS","Drum Bus Glue", hp=25, hf=(2,10000), lf=(1.5,80), c=(4,-10,0.3,False)),
 P("BUS","Drum Bus Punch", hp=30, lf=(2,70,True), hm=(2,4000,1.0), c=(4,-12,0.1,False)),
 P("BUS","Drum Bus Parallel", hp=30, hf=(3,10000), lf=(3,60), c=(21,-20,0.1,True,0.35)),
 P("BUS","Vocal Bus", hp=80, hf=(1.5,12000), lm=(-1.5,300,1.0), c=(2,-6,0.4)),
 P("BUS","Guitar Bus", hp=90, lp=14000, lm=(-1.5,300,1.0), c=(2,-6,0.4)),
 P("BUS","Keys Bus", hp=60, lm=(-1.5,400,1.0), c=(2,-6,0.6)),
 P("BUS","Backing Bus Tuck", hp=150, hm=(-2,3000,1.0), c=(3,-10,0.4), width=1.3),
 P("BUS","Strings Bus", hp=60, hf=(1.5,12000), lm=(-1,300,1.0), c=(2,-6,0.8)),
 P("BUS","Brass Bus", hp=80, hm=(-1.5,2500,1.0), c=(3,-8,0.3)),
 P("BUS","FX Return Clean", hp=200, lp=12000, lm=(-2,400,1.0)),
 P("BUS","Reverb Return Dark", hp=250, lp=8000, lm=(-3,500,1.0), width=1.3),
 P("BUS","Mix Bus Gentle", hp=20, hf=(1,14000), c=(1.5,-6,0.6)),
]
# ---------- MASTER (8)
L += [
 P("MASTER","Master Air", hf=(1.5,16000), c=(1.5,-4,0.6)),
 P("MASTER","Master Low Clean", hp=25, lm=(-1,250,0.8)),
 P("MASTER","Master Warm", hf=(-0.5,10000), lf=(1,100), drive=0.1),
 P("MASTER","Master Smile", hp=20, hf=(1.5,12000), lf=(1.5,60), hm=(-1,3000,0.6)),
 P("MASTER","Master Glue Light", hp=20, c=(2,-6,0.6)),
 P("MASTER","Master Mono Bass Check", width=0.0),
 P("MASTER","Master Wider", width=1.25),
 P("MASTER","Master Tame Harsh", hm=(-1.5,3500,1.0)),
]
# ---------- INSTRUMENTS (10)
L += [
 P("INSTR","Strings Section", hp=60, hf=(2,12000), lm=(-1.5,300,1.0), c=(2,-6,0.8)),
 P("INSTR","Solo Violin", hp=150, hm=(-2,2500,1.5), hf=(2,10000), c=(2,-8,0.6)),
 P("INSTR","Cello Body", hp=50, lm=(1.5,200,1.0), hm=(-1.5,2500,1.0), c=(2,-8,0.6)),
 P("INSTR","Trumpet Tame", hp=150, hm=(-3,2000,1.5), c=(3,-10,0.3)),
 P("INSTR","Sax Warm", hp=100, hm=(-2,2500,1.2), lm=(1,250,1.0), c=(3,-10,0.4)),
 P("INSTR","Flute Breath", hp=200, hf=(2,10000), c=(2,-8,0.4)),
 P("INSTR","Harp Bright", hp=80, hf=(3,12000), c=(2,-8,0.5)),
 P("INSTR","Choir Pad", hp=100, lm=(-2,300,1.0), width=1.3),
 P("INSTR","Ukulele", hp=150, hf=(3,10000), lm=(-3,300,1.0), c=(3,-10,0.3)),
 P("INSTR","Banjo Tame", hp=150, hm=(-3,2500,1.5), hf=(-1,8000), c=(3,-10,0.2)),
]
# ---------- FX (10)
L += [
 P("FX","AM Radio", hp=350, lp=3500, hm=(6,1200,1.0), c=(21,-15,0.2,True), drive=0.6, width=0.0),
 P("FX","Vinyl Lo-Fi", hp=120, lp=6000, hm=(2,1500,0.8), drive=0.5),
 P("FX","Pump Sidechain Style", c=(10,-20,0.25,True)),
 P("FX","Gated Reverb Chop", g=(40,-6,0.1,0.15), gfa=1),
 P("FX","Squash Max", c=(21,-20,0.1,True), drive=0.5, auto=1),
 P("FX","Underwater", lp=3000, lf=(4,120)),
 P("FX","Thin Wall", hp=350, lp=8000, width=2.0),
 P("FX","Mono Center", width=0.0),
 P("FX","Super Wide", width=2.0, hp=150),
 P("FX","Expander Clean Up", g=(20,-20,0.5,0.1,True)),
]
# ---------- DE-ESS (8): Stellung DS, 10:1 mit Hochpass im Sidechain
L += [
 P("DE-ESS","De-Ess Gentle", c=("ds",0,"ds")),
 P("DE-ESS","De-Ess Firm", c=("ds",-8,"ds")),
 P("DE-ESS","De-Ess Lead Vocal", hp=80, hf=(2,12000), c=("ds",-5,"ds")),
 P("DE-ESS","De-Ess Bright Vocal", hp=90, hf=(4,14000), hm=(1,4000,1.2), c=("ds",-9,"ds")),
 P("DE-ESS","De-Ess Slow Release", c=("ds",-6,0.2)),
 P("DE-ESS","De-Ess Parallel", c=("ds",-12,"ds",False,0.6)),
 P("DE-ESS","Cymbal Tamer", hp=150, c=("ds",-4,0.2)),
 P("DE-ESS","Hi-Hat Bleed Control", hp=80, c=("ds",-10,"ds")),
]
# ---------- B-TONE (14): Mic-Pre, VCA-Fader, gerastete Ratios, AUTO-Release
L += [
 P("B-TONE","Transformer Warmth", pre=1, mic=38),
 P("B-TONE","Transformer Push", pre=1, mic=52, out=-1),
 P("B-TONE","Transformer Hot", pre=1, mic=66, out=-2),
 P("B-TONE","VCA Fader Drive", fader=6, out=-5),
 P("B-TONE","VCA Fader Slam", fader=12, out=-9),
 P("B-TONE","Console Stage", pre=1, mic=34, fader=3, out=-3),
 P("B-TONE","Grabby Snare 10 to 1", hp=80, hm=(3,4000,1.2), lm=(2,220,1.5), c=(10,-10,0.2)),
 P("B-TONE","Kick Grab 4 to 1", hp=30, lf=(4,60,True), lm=(-4,350,1.5), hm=(3,3500,1.5), c=(4,-8,0.2), pre=1, mic=40),
 P("B-TONE","Stone Room Drums", hp=50, hf=(2,10000), lm=(-3,450,1.0), c=(10,-18,0.2,False,0.6), pre=1, mic=48, fader=4, out=-4),
 P("B-TONE","Auto Release Glue", hp=25, c=(2,-6,"auto")),
 P("B-TONE","Auto Release Vocal Leveler", hp=80, hf=(2,12000), lm=(-2,350,1.5), c=(4,-12,"auto")),
 P("B-TONE","Bass Thick 4 to 1", hp=35, lf=(3,80), hm=(2,900,1.0), c=(4,-12,0.4), pre=1, mic=45),
 P("B-TONE","Guitar Bite", hp=90, hm=(3,3000,1.2), lm=(-2,400,1.5), c=(2,-8,0.4), pre=1, mic=42),
 P("B-TONE","Warm And Round Mix", hf=(-0.5,10000), lf=(1,90), c=(2,-4,"auto"), pre=1, mic=30),
]
# ---------- UTILITY (2), Startpunkt eingeschlossen
L = [P("INIT","Default")] + L + [P("UTIL","Phase Flip", phase=1), P("UTIL","Gain +6 dB", out=6)]

IDS = {"in","pre","mic","phase","hpf","lpf","fltsc","hfg","hff","hfb","hmg","hmf","hmq","lmg","lmf","lmq","lfg","lff","lfb","eqin","eqsc",
       "cra","cth","crl","cmx","gra","gth","grl","gex","dynin","dynpre","extsc","sclisten","fader","out","width","auto"}
for cat, name, v in L:
    assert set(v) <= IDS, (name, set(v) - IDS)

names = set()
for cat, name, _ in L:
    assert (cat, name) not in names, name
    names.add((cat, name))

out = ['//! Werkspresets (erzeugt von tools/gen_presets.py – nicht von Hand ändern).', '',
       'pub struct Preset {', '    pub category: &\'static str,', '    pub name: &\'static str,',
       '    /// Parameter-ID → Wert (Klartext-Wert, Schalter 0/1); alles andere auf Grundstellung', '    pub values: &\'static [(&\'static str, f32)],', '}', '',
       f'pub const PRESETS: &[Preset] = &[']
for cat, name, v in L:
    vals = ", ".join(f'("{k}", {float(x)!r})' for k, x in v.items())
    out.append(f'    Preset {{ category: "{cat}", name: "{name}", values: &[{vals}] }},')
out.append('];')
pathlib.Path(__file__).resolve().parent.parent.joinpath("plugin/src/presets.rs").write_text("\n".join(out) + "\n")
print(len(L), "Presets")
