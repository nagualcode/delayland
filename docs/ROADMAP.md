# Delayland — Exactness Map & Implementation Roadmap

- **Last Updated:** 2026-12-31
- **Standards:** `jardimsonoro` + `arqueologia-de-audio`
- **Core Reference:** `docs/CIRCUIT.md`

---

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
| **Potted LC Filters `S097623` & `S097624` (Linear Magnitude)** | **Measured `[MEASURED]`** | `×1`: flat to `15.5 kHz`, `−3.15 dB @ 19 kHz`, `−108.8 dB/oct`; `×2`: `−6.8 dB` dip at `8.85 kHz`, `+2.1 dB` edge bump at `9.5 kHz`, `−121.5 dB/oct` stopband. | Synthesize 7th/9th-order elliptic SOS pair matching measured net `LPF1+LPF2` to `< 0.3 dB` (and account for ZOH `sinc` + `VR4/VR5` peaking). |
| **LPF Ferrite Magnetic Saturation** | **Inferred `[ART][INFER]`** | Confirmed by BOSS engineers (`SDE-3000D` notes) as key sonic contributor (post-Pre-emphasis!). | **Needs hardware measurement:** 1 kHz & 8 kHz THD+N sweep from `−20 dBu` to `+16 dBu`. |
| **Head Amp (`TR120`) Variable FR & Discrete BJT Clipping** | **Exact topology `[SCH]`**, clipping curve `[INFER]` | `C9 = 22 pF` across `VR1 (100KB)`, `R6 = 820 Ω + C8 = 10 µF`; `2SC1583F` diff pair + `TR2/3` Class-AB (`+16 dBm` max). | SPICE (`ngspice`) simulation of `TR120` + hardware headroom sweep. |
| **`MSM80C49` Control Lookup Tables (`0–99` → 7-bit DACs)** | **Inferred `[INFER]`** (with `[MAN]` anchors) | Known anchors: `FEEDBACK 80 = 1.000`, `OUT 60 = 1.000`, `RATE 0 = 0.05 Hz`, `RATE 99 = 10.0 Hz`, `DEPTH 50 = −3 V`, `DEPTH 99 = −6 V`. Intermediate `0–99` curves unknown without 80C49 dump or hardware sweep. | **Needs hardware measurement** (step `FB`, `OUT`, `RATE`, `DEPTH` in increments of 10 on a real unit) or 80C49 ROM dump. |
| **VCO Analog Drift & Phase Noise** | **Inferred `[ART][INFER]`** | Analog LC oscillator drift cited by Yoshi Ikegami & Owner's Manual (`±0.4%` display spec). | Measure phase drift of sustained 1 kHz sine through real unit (`MOD = OFF`). |
| **Stereo / Dual-Unit & Modern Extensions** | **Design `[DESIGN]`** | Original is mono (classic rigs used 2 units via `INV OUT` seesaw CV); plugin will offer authentic Single Mono mode + Dual Stereo (`INV CV` linked) mode. | User decision before Phase 2. |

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

1. **Phase 1 — Archaeology & Bench Verification (Current):**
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

## 5. Black-Box Proxy Baseline (`[black-box]`, 2026-12-31)

The installed NA Delay3000 VST3 (v1.2.9) is a proxy, not physical hardware. Its local XML presets were reduced to four Vintage, Pattern-Off, mono, unsynced one-tap states. Grit, Smear, High Pass, Modulation, Ducking, Hold, and stereo offset were neutralized. The measurement harness is `tools/compare_reference_proxy.py`; it uses Pedalboard, warms the processor with 2 seconds of silence, then captures a -20 dBFS impulse and 100 ms / 1 kHz bursts at -30, -18, and -6 dBFS at 48 kHz. Parameter values are read back after setting; `Slapback Delay 02` stores 107 ms but the VST3 accepts 108 ms.

| Test | Proxy result | Delayland result | Interpretation |
|---|---:|---:|---|
| First repeat, 97 / 108 / 283 / 500 ms | 97.146 / 108.146 / 283.125 / 500.146 ms | 97.500 / 108.500 / 283.479 / 500.479 ms | Peak offsets differ by about 0.35 ms; the proxy's dark impulse response also shifts the peak, so do not retune the display value from this metric alone. |
| 1 kHz, Mix 50% decomposition at 97 / 283 / 500 ms | dry = 0.750, wet = 0.750; wet-only gain = 0.3952 relative to dry | `INPUT ATT -2.5 dB` and `DELAY OUT 32` | The translated presets use these existing hardware controls to match the proxy's mix balance. Regression residual was `1.3e-9` on the fitted samples. |
| Wet impulse, relative to 1 kHz | -8.18 dB @ 5 kHz; -24.64 dB @ 8 kHz; -67.78 dB @ 16 kHz | -0.80 dB @ 5 kHz; -0.96 dB @ 8 kHz; -3.58 dB @ 16 kHz | Large tonal mismatch. The proxy Vintage voice is not an interchangeable measurement of the SDE's documented / captured x1 bandwidth. |
| Feedback at 283 ms, setting 48 | loop ratio 0.485; repeat period 453.646 ms (`1.604 × TIME`) | loop ratio 0.420; repeat period 283.042 ms | The proxy recurrence is structurally different from the SDE's single-delay feedback path. Do not bend the white-box loop to this result without an explicit decision. |
| Mixed 1 kHz bursts, -30 / -18 / -6 dBFS | Proxy used as the level baseline | -0.17 / -0.14 / +0.16 dB relative to proxy after the `INPUT ATT -2.5 dB` mapping | The selected mix states now align closely across the tested levels. |

These are `[black-box]` observations of the proxy in the selected control state, not `[MEASURED]` SDE hardware data. The local plugin manual describes Vintage as a separate voice and the overall product as a multi-delay processor; the current evidence does not justify changing the SDE's feedback topology or LC response to match it. Physical SDE recordings remain necessary to decide whether those differences are proxy artifacts or missing hardware behavior.
