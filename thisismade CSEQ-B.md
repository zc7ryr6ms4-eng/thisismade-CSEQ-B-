# thisismade CSEQ-B – Version 1.0.0

**Kanalzug (Channel Strip) im Stil der B-Series-Konsole** als **VST3**- und **CLAP**-Plugin, geschrieben in **Rust** mit
[nih-plug](https://github.com/robbert-vdh/nih-plug) und egui. Aussehen im thisismade-Design wie der CSEQ-G, mit den
Knopffarben des Vorbilds und einer EQ-Kurve.

- Repository: https://github.com/zc7ryr6ms4-eng/thisismade-CSEQ-B-
- Lizenz: **GPLv3** (die VST3-Anbindung von nih-plug steht unter GPLv3, deshalb gilt sie für das ganze Plugin)
- Der Name **thisismade CSEQ-B** gilt für dieses Plugin durchgehend
- Grundlage: Gerüst, Paketbau und Tests des thisismade CSEQ-G
- Vorschaubild: `data/thisismade-CSEQ-B.png` (echtes Bildschirmfoto der Testfassung, Preset „VOCAL · Pop Lead Upfront")

## Lieferumfang

| System | Datei | Installation |
|---|---|---|
| Ubuntu / Pop!_OS (GNOME und COSMIC) | `thisismade-cseq-b_1.0.0_amd64.deb` | `sudo apt install ./thisismade-cseq-b_1.0.0_amd64.deb` → `/usr/lib/vst3`, `/usr/lib/clap` |
| Linux ohne Paket | `thisismade-CSEQ-B-1.0.0-linux-vst3-clap.zip` | nach `~/.vst3/` bzw. `~/.clap/` entpacken |
| macOS (nur Apple Silicon, M1 und neuer) | `thisismade-CSEQ-B-1.0.0-macOS.pkg` | doppelt anklicken → `/Library/Audio/Plug-Ins/VST3` und `/CLAP` |
| macOS ohne Installer | `thisismade-CSEQ-B-1.0.0-macOS-vst3-clap.zip` | nach `~/Library/Audio/Plug-Ins/VST3` bzw. `/CLAP` kopieren |
| Beide Systeme | `thisismade-CSEQ-B-1.0.0-VST3-Linux-macOS.zip` | Ordner `Linux/` und `macOS/`, je VST3 und CLAP |

Eine VST3 ist ein Ordner mit einem Programmteil für genau ein System und einen Prozessor; deshalb gibt es je eine Fassung
für Linux (x86-64) und macOS (Apple Silicon). Intel-Macs werden nicht unterstützt.

## Knopffarben (wie beim Vorbild)

| Farbe | Regler |
|---|---|
| Blau | EQ-Gain aller vier Bänder, WIDTH |
| Grau | INPUT, HPF, LPF, EQ-Frequenz und Q, kompletter Kompressor, FADER, OUTPUT |
| Rot | MIC · PRE |
| Grün | Gate/Expander (RANGE, THRESH, RELEASE) |

Der Skalenring bleibt im thisismade-Orange. Graue Kappen haben einen dunklen Zeiger, farbige einen hellen.

## Bedienung

Fenster 1120 × 960.

| Feld | Elemente |
|---|---|
| **01 INPUT / FILTERS** | INPUT ±20 dB · MIC · PRE +20…+70 dB (Übertrager-Sättigung, pegelkompensiert; +20 = sauber) mit Taste PRE und Sättigungs-LED (aus / grün / orange / rot) · HPF 16–350 Hz, 12 dB/Okt. (Linksanschlag = aus) · LPF 22–3 kHz, 12 dB/Okt. (Rechtsanschlag = aus) · Ø Phase · FLT › S/C (Filter nur im Sidechain) |
| **02 EQUALISER** | HF 1,5–16 kHz ±15 dB, Kuhschwanz oder BELL · HMF 0,6–7 kHz, Q 0,5–3 · LMF 0,2–2,5 kHz, Q 0,5–3 · LF 40–400 Hz, Kuhschwanz oder BELL · EQ IN · EQ › S/C |
| **03 DYNAMICS** | Kompressor: RATIO gerastet OUT · 2:1 · 4:1 · 10:1 · DS, THRESH +10…−20 dB, RELEASE gerastet DS · 0,2 · 0,4 · 0,8 · 1,6 s · AUTO, MIX · Gate/Expander: RANGE 0–40 dB, THRESH −30…+10 dB, RELEASE 0,1–1,6 s, EXP (1:2) · LED-Anzeigen COMP (orange) und GATE (grün), je 10 Stufen von 1 bis 30 dB · DYN IN · DYN PRE EQ · EXT S/C · S/C LISTEN |
| **04 OUTPUT** | Pegelanzeigen IN/OUT (Balken = RMS, Linie = Spitze, Clip-LED – Klick löscht) · FADER · VCA −40…+12 dB · OUTPUT ±20 dB · WIDTH 0–200 % · AUTO GAIN · BYPASS |
| **05 EQ CURVE** | Frequenzgang von Filtern und EQ zusammen, 20 Hz – 20 kHz, ±18 dB. Punkte ziehen: LF, LMF, HMF, HF (blau) = Frequenz und Gain, HPF und LPF (grau) = Frequenz. Doppelklick auf einen Punkt = Gain bzw. Filter auf Grundstellung |
| **Untere Leiste** | undo / redo · A / B · Presets (‹ › und Liste) · Oversampling 1x / 2x / 4x |

Ziehen nach oben/unten ändert einen Regler, Shift = fein, Mausrad, Doppelklick = Grundstellung.

**DS (De-Esser):** RATIO auf DS macht aus dem Kompressor einen De-Esser: 10:1, der Sidechain hört nur oberhalb von 7 kHz,
abgesenkt wird das ganze Signal. RELEASE auf DS ist die dazu passende kurze Rücklaufzeit (40 ms). Beide Stellungen lassen
sich auch einzeln verwenden. Mit S/C LISTEN hört man, worauf der Kompressor reagiert.

**FADER · VCA:** bis 0 dB reine Pegeländerung; darüber kommt zunehmend VCA-Sättigung dazu. Mit OUTPUT danach den Pegel
zurücknehmen.

## Presets (145)

INIT · VOCAL (18) · DRUMS (24) · BASS (12) · GUITAR (14) · KEYS (12) · BUS (12) · MASTER (8) · INSTR (10) · FX (10) ·
DE-ESS (8) · B-TONE (14) · UTIL (2).

Eigene Einstellungen, **keine Kopien der Werkspresets des SSL-4K-B-Plugins** (deren Werte liegen nicht vor und gehören SSL).
Der Bestand des CSEQ-G (123) ist auf die Regler des CSEQ-B umgerechnet: Ratio und Release rasten auf die nächste Stufe,
×3 und ÷3 fließen in die Frequenz ein, DRIVE wurde zu MIC · PRE, FAST ATK, PEAK und HOLD entfallen. Neu sind DE-ESS
(Stellung DS) und B-TONE (Mic-Pre, VCA-Fader, gerastete Ratios, AUTO-Release). Erzeugt aus `tools/gen_presets.py`.

## Klang – was nachgebildet ist

Eigene digitale Umsetzung nach öffentlich dokumentierten Eigenschaften des B-Series-Kanalzugs, **keine Schaltungsemulation
und kein Abgleich mit Hardware oder dem SSL-Plugin**:

- Kette: Mic-Pre → Input → Phase → Filter → EQ → Dynamik (wahlweise vor dem EQ) → Width → Fader (VCA) → Output
- Mic-Pre: Übertrager-Kennlinie mit geraden und ungeraden Obertönen, tiefe Frequenzen (unter 120 Hz) sättigen früher,
  kleine Pegel bleiben unverändert (pegelkompensiert)
- Hoch- und Tiefpass je 2. Ordnung Butterworth (12 dB/Okt.)
- Mittenbänder mit konstanter Güte: der eingestellte Q-Wert gilt unabhängig von der Verstärkung
- Kuhschwanz mit Güte 0,707 (runder Verlauf ohne Gegenwelle), BELL-Güte 0,8
- Kompressor nach Art des Bus-Kompressors: Spitzenwert-Erkennung, Regelung in der Rückkopplung (der Detektor misst hinter
  dem Regelglied), harte Kennlinie, Attack 1 ms, Stereo-Kopplung über den lauteren Kanal
- AUTO-Release: schneller Anteil (0,3 s) plus langsamer Anteil, der sich bei anhaltender Kompression aufbaut (1,5 s Rücklauf)
- DS: 10:1 mit Hochpass 7 kHz (12 dB/Okt.) im Sidechain, Absenkung breitbandig
- Gate/Expander: RMS-Detektor (5 ms), 3 dB Hysterese, feste Haltezeit 30 ms, Expander 1:2
- Fader: über 0 dB symmetrische weiche Begrenzung (ungerade Obertöne), Anteil wächst bis +12 dB
- Pegelbezug 0 dBu = −18 dBFS
- Oversampling 2x / 4x mit linearphasigen Halbband-Filtern
- Eigene Festlegungen: Güten, Attack, AUTO-Zeiten, DS-Release, Haltezeit, Kennlinien von Mic-Pre und Fader, saubere
  Fader-Stellung bis 0 dB, AUTO GAIN (gleicht die Absenkung bei −10 dBFS zur Hälfte aus)

Nicht übernommen vom Vorbild: Pan, Solo/Cut, Anbindung an Mixer-Software und Controller, Assistenzfunktion.

## Technik

| Ordner / Datei | Inhalt |
|---|---|
| `dsp/` | Klangteil ohne Abhängigkeiten (Filter, EQ, Dynamik, Vorstufe, Fader, Oversampling) und `dsp/tests/signal.rs` |
| `plugin/src/lib.rs` | Plugin, Parameter-Abgleich, Anzeigen |
| `plugin/src/params.rs` | Parameter |
| `plugin/src/editor.rs` | Oberfläche (1120 × 960), EQ-Kurve, Presets, Undo/Redo, A/B |
| `plugin/src/presets.rs` | Werkspresets (erzeugt) |
| `packaging/build-deb.sh`, `packaging/build-macos.sh` | Debian-Paket, macOS-Installer |
| `plugin/src/main.rs` | Standalone-Testfassung (für Fenstertest und Bildschirmfoto) |
| `tools/gen_presets.py` | erzeugt die Presets |
| `.github/workflows/build.yml` | Bauen, Prüfen, Pakete, Testbilder, Zweig `builds`, Release |

Selbst bauen (Linux):

```bash
sudo apt install libasound2-dev libgl-dev libjack-dev libx11-xcb-dev libxcb1-dev libxcb-dri2-0-dev \
  libxcb-icccm4-dev libxcursor-dev libxkbcommon-dev libxcb-shape0-dev libxcb-xfixes0-dev
cargo test -p cseq_dsp --release
cargo xtask bundle thisismade_cseq_b --release   # → target/bundled/
```

## Tests

GitHub Actions bei jedem Push:
- Linux (Ubuntu 24.04): **45 Signalprüfungen** bestanden, **pluginval Stufe 5** (ohne Fenstertest) fehlerfrei,
  Debian-Paket gebaut, installiert (keine fehlende Bibliothek) und rückstandsfrei entfernt
- Fenster: Testfassung (Standalone) unter Xorg geöffnet, Bildschirmfotos; HF-Punkt in der EQ-Kurve mit der Maus gezogen
  (Frequenz und Gain folgen), Preset weitergeschaltet und Presetliste geöffnet – funktioniert. Dafür wurde nur in der
  Testfassung die sRGB-Anforderung abgeschaltet, weil Software-OpenGL sie nicht kennt
- macOS (macos-15, Apple Silicon): gebaut, ad-hoc signiert, `.pkg` und `.zip` erzeugt; Architektur arm64 geprüft

45 Signalprüfungen (`dsp/tests/signal.rs`), u. a.: neutral und Bypass bitgenau, NaN/Inf, HPF und LPF −3 dB bei fc und
12 dB/Okt., Bandverstärkung in der Mitte (±0,01 dB) bei 44,1–192 kHz, konstante Güte, Kuhschwanz ohne Gegenwelle,
Kompressor-Kennlinie, eingeschwungener Regelkreis für 2:1, 4:1 und 10:1 (±0,01 dB), Stabilität der Rückkopplung bei allen
Abtastraten und Oversampling-Stufen, Messung am Sinus, Release-Stufen, AUTO-Release, Attack, DS reagiert nur auf Höhen,
S/C LISTEN, Mix, Stereo-Kopplung, externer Sidechain, Gate-Range, Hysterese, Haltezeit, Expander 1:2, Routing, Width,
Phase, Mic-Pre (Kleinsignal unverändert, Obertöne, Tiefen sättigen früher, sauber bei +20 dB und ausgeschaltet),
Fader (linear bis 0 dB, Sättigung darüber, ungerade Obertöne), Output-Trim, Mono, Oversampling-Latenz und Frequenzgang.

## Bekannte Grenzen

- Klang nicht mit Hardware oder dem SSL-4K-B-Plugin verglichen (keine Messdaten vorhanden); mit Messaufnahmen lässt sich nachstimmen
- In keiner DAW von Hand getestet; macOS-Fassung nur gebaut, nicht gestartet
- Das Fenster ist 960 Pixel hoch und braucht einen Bildschirm mit mindestens 1080 Pixeln Höhe
- Das Fenster braucht OpenGL 3.2 mit sRGB (normale Grafiktreiber von Intel, AMD, NVIDIA und Apple haben das);
  auf Rechnern ohne Grafiktreiber (nur Software-OpenGL) öffnet sich das Fenster nicht
- macOS-Installer nur ad-hoc signiert, nicht notarisiert: beim ersten Öffnen Rechtsklick → Öffnen bzw. in den Systemeinstellungen freigeben
- Keine Windows-Fassung (nicht bestellt)
- „SSL" und „4000 B" sind Marken der Solid State Logic; das Plugin ist davon unabhängig und nennt sie nicht in der Oberfläche
