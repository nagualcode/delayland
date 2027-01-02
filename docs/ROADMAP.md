# Yoshidelay 3000 — Exactness Map & Implementation Roadmap

- **Last Updated:** 2027-01-01
- **Standards:** `jardimsonoro` + `arqueologia-de-audio`
- **Core Reference:** `docs/CIRCUIT.md`

---

## Current milestone

Phases 1–3 have working implementations. Phase 4 focuses on regenerative decay, dynamic range, pitch and host verification. See [current status](../README.md#engineering-roadmap) and [measured results](CALIBRATION.md). The tables below preserve the original design hypotheses and acceptance goals.

## Phase 4 engineering log · v0.4.0

The [dynamic model](CALIBRATION.md#dynamic-model-in-v040) now includes stateful core saturation, finite converter response, overload recovery, return coupling and repeatable VCO wander. The new tests exercise direction-dependent behavior, range recovery, clock bounds, regeneration and release. These tests verify the model. The component values below still need independent hardware measurements.

The plugin now uses a separate identity. Keep previous releases available to recall historical projects. The v0.2.0 detector description below predates the finite charge model.

## Phase 4 engineering log · v0.2.0

- The audio path now moves both UNIGAIN pads together. The detector voltage never falls below the instantaneous rectified input. The negative headroom knee has continuous slope. The idle LFO keeps the same CV time constant when the engine resumes oversampling.
- Host tail estimates include the slowest channel, a 100 dB target and 8% loop gain margin. HOLD and near-unity feedback retain the infinite sentinel. Verify automated changes on DAWs that cache tail length at initialization.
- A four-return bench test checks 1 kHz regeneration and the loss at 50 Hz and 8 kHz when FILTER is active. It tests internal consistency. Measuring actual RM-2 taper and level-dependent saturation remains open.
- Night 252 uses the reported 252 ms, FB 17, OUT 99, DEPTH 0 setting from local session notes. Sustain 1500 approximates a 20–30 second sustain with FB 58. Its gain is inferred. Twin 400 800 and Wide Doubler explore paired clocks. Slow Orbit recreates the second video's sweep. Dark Recirculation exercises repeated filtering in ×2. These are interpretations, separate from the original eight memories.
- Next bench session should prioritize synchronized dry and wet recordings at several levels. Extract return-by-return spectrum, polarity, peak range transitions and modulation phase before changing static slopes. Repeat at 44.1, 48 and 96 kHz and record blind listening results.

## 1. Exactness Map (Mapa de Exatidão)

| Subsystem | Category | Evidence / Numbers | Status & Next Action |
|---|---|---|---|
| **Signal Flow & Feedback Loop Topology** | **Exact `[SCH]`** | Full ADA feedback loop (`MIX → Pre → LPF1 → Buf(Flt) → S/H → ADC → DRAM → DAC → S/H → LPF2 → De → FbPhase → RM2 → Send/Ret → FltLoopHPF → MIX`) | Closed. |
| **Pre-Emphasis (`TR122`) & De-Emphasis (`TR125`)** | **Exact `[SCH]`** | Exact complementary poles/zeros: `2,567 Hz` & `10,610 Hz` (`+12.33 dB` / `−12.33 dB`, `R43/151=15k`, `R44/150=47k`, `C22/78=1nF`) | Closed. |
| **`FILTER` HF Shelf (`TR23/TR123`)** | **Exact `[SCH]` + Verified `[MEASURED]`** | `fp = 5,917 Hz`, `fz = 32,481 Hz`, `−14.8 dB` (`R71=22k, R82=4.7k, C47=1nF, Rds≈200Ω`). Matches IR to `0.01–0.19 dB` across `1–17 kHz`. | Closed. |
| **`FILTER` Output Low-Shelf (`TR76/TR129`)** | **Exact `[SCH]` + Verified `[MEASURED]`** | `fp = 60.47 Hz`, `fz = 19.34 Hz`, `−9.9 dB` low-shelf (`C116=56nF, R260=47k, G=+9.9dB`). Matches IR to `0.01–0.29 dB` across `20–500 Hz` (`0.1117 dB` total RMS!). | Closed. |
| **`FILTER` Feedback Loop HPF (`TR44/C84`)** | **Exact `[SCH]`** (load Z `[INFER]`) | `C84 = 0.47 µF`, `R159 = 10 kΩ`, `R381 = 10 kΩ` (`fc ≈ 33.9–67.7 Hz` depending on `MIX` input loading). Not observable in `eugtone` IRs (`FEEDBACK = 0`). | Verify exact `fc` with 1 hardware capture at `FEEDBACK = 60, FILTER = ON`. |
| **Companding PCM Quantizer (`AM6012` + `IC10` + `IC6/7`)** | **Exact `[SCH]`** | 12-bit mantissa + 2-bit range (`1.000`, `0.25926`, `0.07407` = `0 / −11.73 / −22.61 dB`; `15.75-bit` eq.); thresholds `±0.5460 V`, `±1.9914 V`. | Exact architecture; verify Peak Hold exact decay rate (`IC2/3`) & switch glitch level on hardware. |
| **Master Clock & Sample Rates (`MB63H101` + VCO)** | **Exact `[SCH][MAN]`** | `64 MSCK/sample` (`×1`), `128` (`×2`); calibrated `3010 ms` / `65536` → `fs1 = 43,545.5 Hz`, `fs2 = 21,772.8 Hz`; unipolar mod `2.8 → 4.2 MHz` (`1.0× → 0.667×` delay); `×1.5` → `1.84 MHz`. | Closed (VCO micro-drift amplitude `[INFER]`). |
| **CV Linearizer (`IC49` + `D38–D41`)** | **Exact `[SCH]`** | 4 silicon-diode breakpoints (`+1.66, +4.53, +9.13, +13.39 V`) shaping `KV1226` varicap curve. | Verify residual triangle warp on hardware `CV` / pitch sweep. |
| **Potted LC Filters `S097623` & `S097624` (Linear Magnitude)** | **Measured `[MEASURED]`** | `×1`: flat to `15.5 kHz`, `−3.15 dB @ 19 kHz`, `−108.8 dB/oct`; `×2`: `−6.8 dB` dip at `8.85 kHz`, `+2.1 dB` edge bump at `9.5 kHz`, `−121.5 dB/oct` stopband. | Implemented seventh-order sections. Original target was matching measured net `LPF1+LPF2` to `< 0.3 dB` (and account for ZOH `sinc` + `VR4/VR5` peaking). |
| **LPF Ferrite Magnetic Saturation** | **Inferred `[ART][INFER]`** | Confirmed by BOSS engineers (`SDE-3000D` notes) as key sonic contributor (post-Pre-emphasis!). | **Needs hardware measurement:** 1 kHz & 8 kHz THD+N sweep from `−20 dBu` to `+16 dBu`. |
| **Head Amp (`TR120`) Variable FR & Discrete BJT Clipping** | **Exact topology `[SCH]`**, clipping curve `[INFER]` | `C9 = 22 pF` across `VR1 (100KB)`, `R6 = 820 Ω + C8 = 10 µF`; `2SC1583F` diff pair + `TR2/3` Class-AB (`+16 dBm` max). | SPICE (`ngspice`) simulation of `TR120` + hardware headroom sweep. |
| **`MSM80C49` Control Lookup Tables (`0–99` → 7-bit DACs)** | **Inferred `[INFER]`** (with `[MAN]` anchors) | Known anchors: `FEEDBACK 80 = 1.000`, `OUT 60 = 1.000`, `RATE 0 = 0.05 Hz`, `RATE 99 = 10.0 Hz`, `DEPTH 50 = −3 V`, `DEPTH 99 = −6 V`. Intermediate `0–99` curves unknown without 80C49 dump or hardware sweep. | **Needs hardware measurement** (step `FB`, `OUT`, `RATE`, `DEPTH` in increments of 10 on a real unit) or 80C49 ROM dump. |
| **VCO Analog Drift & Phase Noise** | **Inferred `[ART][INFER]`** | Analog LC oscillator drift cited by Yoshi Ikegami & Owner's Manual (`±0.4%` display spec). | Measure phase drift of sustained 1 kHz sine through real unit (`MOD = OFF`). |
| **Stereo / Dual-Unit & Modern Extensions** | **Design `[DESIGN]`** | Original is mono (classic rigs used 2 units via `INV OUT` seesaw CV); plugin offers authentic Single Mono mode + Dual Stereo (`INV CV` linked) mode. | Implemented. |

---

## 2. Decisive Hardware Measurements Needed (To Promote `[INFER]` → `[MEASURED]`)

If access to a physical Roland SDE-3000 (or SDE-3000A) is arranged (even 1–2 hours with an audio interface at 96 kHz / 24-bit), the following **6 compact tests** will close every remaining `[INFER]` item:

1. **Control-Law Calibration Sweep** (`MOD=OFF`, 1 kHz sine at `−10 dBu`):
   - Step `OUT` = `0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 99` (gives exact `RM-1` table!).
   - Step `FEEDBACK` = `0, 20, 40, 60, 70, 75, 79, 80, 81, 90, 99` with an impulse (gives exact `RM-2` table AND `TR44/C84` loop HPF corner!).
   - Record `INV OUT` (or modulated 1 kHz tone) at `RATE` = `0, 10, 20, ..., 99` and `DEPTH` = `10, 25, 50, 75, 99` (gives exact `RM-9`, `RM-8`, and `CV Linearizer + KV1226` pitch-modulation waveform!).
2. **Level-Stepped THD & Ferrite Saturation Sweep** (`TIME = 20 ms`, `FB = 0`, `MOD = OFF`):
   - 1 kHz, 5 kHz, 10 kHz sines at input levels from `−40 dBu` to `+16 dBu` in 6 dB steps (captures companding transition steps at `±0.55 V` / `±1.99 V`, `AM6012` DNL, `LPF-1` ferrite saturation, and `TR120` Head Amp clipping!).
3. **96 kHz Log-Sine Sweep (Un-normalized, True Phase)** for all 4 `FILTER × TIME×2` modes + `TIME ×1.5` max (measures true LC excess phase/group delay, stopband beyond 22 kHz, and `×1.5` aliasing!).
4. **Phase-Switch A/B (`DELAY PHASE` & `FEEDBACK PHASE` ON vs OFF)** at `TIME = 5 ms` mixed with dry (verifies any subtle frequency-dependent asymmetry in `TR128`/`TR126`).
5. **Head Amp Input Attenuator Sweep** (`VR1` at `-22 dB`, `0 dB`, `+6 dB` with `UNIGAIN` `+4` and `-20` on `DIRECT` path) to confirm `C9` / `C8` frequency-response shift.
6. **Self-Oscillation & Noise-Floor Capture** (`FB = 80`, `85`, `99` with `FILTER ON/OFF` and `TIME×2 ON/OFF`) — captures saturation ceiling and loop-decay timbre.

---

## 3. Repository Hygiene Note (Before Public Release)

Per `jardimsonoro/references/plugins.md` and `arqueologia-de-audio/SKILL.md`:
- Third-party manuals, service notes PDFs, Gearspace thread PDF, Syntaur PDF, and third-party WAV IRs are currently tracked in git (`docs/*.pdf`, `impulse_response/*`).
- Before publishing the repository publicly, move raw third-party assets to `reference/` (gitignored) and scrub git history, keeping only our own engineering docs (`docs/CIRCUIT.md`, `docs/ROADMAP.md`), scripts (`tools/`), and Rust source code!

---

## 4. Phased Plugin Engineering Plan (Rust + `truce` + `egui`)

1. **Phase 1 — Archaeology & Bench Verification:**
   - [x] Complete schematic/BOM dissection (`docs/CIRCUIT.md`).
   - [x] Quantitative IR audit & zero-free-parameter `FILTER` proof (`0.1117 dB RMS`, `tools/analyze_irs.py`).
   - [ ] Optional: `ngspice` DC/AC/transient verification of `TR120` Head Amp, `IC2/3` Peak Hold, and `IC49` CV Linearizer.
   - [ ] Optional: Hardware capture session (Section 2) or BOSS SDE-3000D black-box comparison.
2. **Phase 2 — Core DSP Engine (White-Box Circuit Model in Rust):**
   - Oversampled analog path (`2×` / `4×` host rate for clean nonlinearities & LC filter accuracy without Nyquist warping) + **true Variable-Sample-Rate (VSR) clocked delay ring buffer** (`65,536` samples, driven by simulated LC-varicap VCO `1.84–4.2 MHz / 64` or `/ 128`!).
   - Exact Pre-emphasis / De-emphasis (`2,567 / 10,610 Hz`), 3-JFET `FILTER` (`TR23` HF shelf + `TR76` −9.9 dB LF shelf + `TR44` loop HPF), cascaded Cauer/elliptic `LPF-1` (with ferrite soft hysteresis model) & `LPF-2` (with `VR4/VR5` aperture peaking + ZOH), and 12+2-bit gain-ranging companding PCM quantizer (with `IC2/3` peak hold & toggleable switch).
   - Exact 8 factory presets (`A-1` to `B-4`) + iconic dual-unit stereo presets (seesaw `INV CV` link).
   - Every hardware quirk behind a `const` verification switch so ablations prove exact impact.
3. **Phase 3 — Plugin Integration, GUI & Quality Gates:**
   - `truce` + `truce-egui` (CLAP/VST3/AU + standalone), `raw-window-metal` patch, unique `JdSn` FourCC registered in `codigos.tsv`, `confere-nomes.py` clean.
   - Responsive GUI (`responsive-gui.md`) with 3 color themes, discrete branding (no trademark/original hardware names in public README/GUI).
   - Full `quality-gates.md` suite: `--features rt-paranoid` allocation tests, ARM emulation, offline render + spectral/IR comparison against `impulse_response/*.wav`, CPU benchmark (`performance.md`), `auval -strict`, `pluginval 10`.

## 5. Black-box comparison, 2026-12-31

The [A/B report](AB.md) supersedes the initial 8192-frame baseline. The NA feedback interval includes a host block. Its normalized parameter accepts 107 ms. Four reference presets now recall a separate measured transfer, preserving the Roland feedback loop and LC filters elsewhere. Physical SDE-3000 comparison remains open.
