# Roland SDE-3000 (1983) — Hardware Archaeology & Circuit Specification

- **Target Hardware:** Roland SDE-3000 Digital Delay (1U rackmount, released 1983; lead designer: Yoshi Ikegami)
- **Primary PCB References:** Main Board `7411706026` (`MT4117-060`, PCB `2291057901`), RAM Board `7411711002` (`RAM4117-110`, PCB `2291083800`), Switch Board `7411708005` (`SW4117-080`, PCB `2291058100`), LED Board `7411707001` (`LED4117-070`, PCB `2291058000`), Power Supply Board `7411709000` (`PS4117-090`, PCB `2291058500`) `[SCH][BOM]`
- **Date:** 2026-12-30
- **Methodology:** Jardim Sonoro Vintage Audio Archaeology (`jardimsonoro` + `arqueologia-de-audio`). Every quantitative claim carries an origin tag.

## Evidence Tags

| Tag | Meaning | Tunable? |
|---|---|---|
| `[SCH]` | Read directly from Roland SDE-1000/3000 Service Notes (Feb 5, 1984) schematics & PCB drawings | No |
| `[BOM]` | Read directly from the official Roland Parts List | No |
| `[MAN]` | Roland SDE-3000 Owner's Manual or Service Notes prose/calibration specs | No (unless schematic/measurement contradicts) |
| `[MEASURED]` | Measured from hardware captures (`impulse_response/gearspace/*.wav`, `eugtone` Gearspace capture, 2018-05-11) | Only with superior hardware capture |
| `[ART]` | Primary-source engineering interviews / BOSS SDE-3000D technical notes (Yoshi Ikegami, 2023) | Contextual / hypothesis |
| `[INFER]` | Derived from schematic physics + datasheets, not yet verified on a physical unit | Yes, via measurement |
| `[DESIGN]` | Engineering decision where hardware evidence ends | Yes |

---

## 1. Silicon & Component Inventory (Step 0)

| Ref / Part | Function | Package / Notes | Evidence / Status |
|---|---|---|---|
| **IC31** `MB63H101` (`RDD63H101`) | Custom Fujitsu CMOS Gate Array ("Main Controller" / "long chip"): timing generator, 12-bit SAR engine, DRAM refresh/addressing, 3×4-bit shift-register packer, mute processor, `DB0–DB7` companding strobe logic | 64-pin DIP; shared with SDE-1000, BOSS DD-2, early DD-3, RSD-10, RDD-10 | `[SCH][BOM]` Full internal block diagram & timing chart on Service Notes pp. 7, 10. **Fully understood.** |
| **IC30** `MSM80C49-44RS` | Oki CMOS 8-bit MCU (MCS-48 family, masked ROM, 11.0 MHz `PX-1` crystal): front-panel scan, VFD `FIP16A5R` driver, 8 preset battery-backed memory (`CR1/3N` 3 V), `HDCK` frequency counter for ms display, serial `DATA/SHIFT` to `MB63H101`, 7-bit DAC latches | 40-pin DIP; `T0 = 0V` selects SDE-3000 mode (`+5V` = SDE-1000) | `[SCH][BOM]` **Mask ROM NOT publicly dumped** (Oki CMOS 80C49 mask ROMs resist standard Intel 8749 dumpers). Parameter lookup curves (`0–99` → 7-bit DAC words) are `[INFER]` except calibrated anchor points (`FEEDBACK=80`, `OUT=60`, `RATE=0/99`, `DEPTH=50/99`). |
| **IC1–IC12** (RAM Board) | 12× Mitsubishi `M5K4164NP-20` (64K × 1-bit DRAM) organized as 4 banks (`RS16/32/48/64`) × 3 parallel bits × 4 serial nibbles = **65,536 × 12-bit audio words** | 16-bit address space (`0000`–`FFFF`) | `[SCH][BOM]` **Exact.** |
| **IC41, IC43** (Main Board) | 2× `M5K4164NP-20` ("Companding RAMs"): store **2-bit exponent/range code per sample** (65,536 × 2-bit), addressed via `IC36/IC38` (`74LS283` adders adding bank offset `DB0/DB1`) | Gives 14 bits stored per sample (12-bit mantissa + 2-bit range) | `[SCH][BOM]` **Exact.** |
| **IC15** `AM6012` | AMD/Philips 12-bit high-speed multiplying current-output DAC (3-bit segmented MSB + 9-bit diffused R-2R ladder, 250 ns settling, ±0.025% DNL, ±0.05% INL). Time-multiplexed between SAR A/D and D/A! | Driven at `I_ref = 1.000 mA` (`+15V / (10k + 5k)`), bipolar `±2.000 mA` via `7k + VR6` | `[SCH][BOM]` + AM6012 datasheet. **Exact.** |
| **IC14** `HA-2525-5` | Harris wideband high-slew-rate op-amp (120 V/µs): I-to-V converter for `AM6012` (`R179 = 5kΩ 1% MF` → `±10.0 V` theoretical, `±9 V` typical at `TP-1`) | High speed needed for 12-step SAR in < 22.9 µs | `[SCH][BOM]` **Exact.** |
| **IC8** `NJM311D` | High-speed voltage comparator for 12-bit SAR A/D conversion | Compares held audio (`TP-2`) vs attenuated DAC (`IC10` output) | `[SCH][BOM]` **Exact.** |
| **IC2, IC3** `NJM082DR` | Dual JFET op-amps: bipolar precision **Peak Hold** detector (`D5/D6/D11/D12`, `C17/C32 = 0.01 µF`, `R27/R58 = 1 MΩ`) feeding companding comparators | Fast attack, finite RC release (~10 ms open / loop-coupled) | `[SCH][BOM]` **Exact topology.** |
| **IC6, IC7** `TDB0119` | Dual high-speed comparators (LM119/319 eq.): 4-level symmetric window detector (`±0.546 V`, `±1.991 V`) generating 2-bit companding range code | Precision 1% metal-oxide ladder `R110–R117` (`1.5k, 120, 180, 68 Ω`) | `[SCH][BOM]` **Exact.** |
| **IC5** `HI-302-5`, **IC9** `HI-201-5`, **IC10** `HI-303-5` | Harris fast analog switches: Input S/H (`IC5` + `C57 470pF` + `TR124 2SK150`), Output S/H (`IC9` + `C88 0.0027µF`), and **3-step D/A Companding Attenuator** (`IC10` + `R166=1.2k, R167=300, R165=120 Ω` 1% MF) | SN 372900–395099 used temporary sub-board `2291091900` with `HI-201` | `[SCH][BOM]` **Exact.** |
| **LPF-1** `S097623` (`2244023900`) & **LPF-2** `S097624` (`2244023800`) | Sealed potted 6-pin dual-section passive **LC elliptic/Cauer low-pass filter modules** (2 kΩ nominal impedance: `1.8 kΩ` source, `2.2 kΩ` load). Each contains separate `×1` (~19 kHz) and `×2` (~9.5 kHz) ferrite-inductor ladders | Ferrite cores introduce subtle magnetic saturation when driven hot by Pre-emphasis `[ART]` | `[SCH][BOM][MEASURED]` Internal L/C values NOT published (potted cans). Transfer magnitude & slope measured `[MEASURED]`; magnetic saturation law `[INFER]`. |
| **TR120–TR129** `2SC1583F` | Monolithic dual matched NPN transistors forming **discrete Class-AB operational amplifiers** for EVERY audio stage: Head Amp (`TR120`), Mix (`TR121`), Pre-emphasis (`TR122`), Buffer (`TR123`), De-emphasis (`TR125`), Feedback Phase (`TR126`), Mix Out (`TR127`), Delay Phase (`TR128/TR129`) | ±15 V rails; `2SC2603` / `2SA1115` discrete complements | `[SCH][BOM]` **Exact.** |
| **IC47, IC48** `BA662A` | Rohm OTA VCAs: `IC47` = exponential triangle/square LFO core (`0.05–10 Hz`, with `TR94/95` exp pair + `ERS-B33G561` 560 Ω Posistor); `IC48` = Mod Depth VCA | Classic Roland OTA (Juno/TB-303/TR-808 lineage) | `[SCH][BOM]` **Exact.** |
| **IC49, IC50, IC46** `M5218L` | Mitsubishi dual low-noise op-amps: `IC49` = 4-diode (`D38–D41`) **CV Linearizer**; `IC50B` = VCO AGC integrator; `IC46` = External CV IN level shifter | Not in the main audio signal path! | `[SCH][BOM]` **Exact.** |
| **L1** `OSC S097614` + **D62** `KV1226X/Y` + **TR85/86** `2SC1923-R` | **Analog LC-Varicap RF Master Clock VCO** (`1.84–4.2 MHz`, nominal `~2.79 MHz` → `fs ≈ 43.55–43.75 kHz` in ×1, `21.77–21.88 kHz` in ×2), amplitude-stabilized by `D36/IC50B/TR88` AGC | Toko dual varactor `KV1226` (CB-2-4) | `[SCH][BOM][MAN]` **Exact topology.** Thermal drift / phase noise magnitude `[INFER]`. |
| **RM-1, RM-2, RM-8, RM-9** `RGSD-16L104G` | Four 100 kΩ R-2R ladder networks driven by 7-bit latches (`40174` + `4013`) and `4053` CMOS analog switches for: Delay Level (`RM-1`), Feedback Level (`RM-2`), Mod Depth (`RM-8`), LFO Rate (`RM-9`) | 7-bit (128 levels) digitally controlled analog attenuators/DACs | `[SCH][BOM]` **Exact.** |
| **RL-1, RL-2** `PRBD-4` | Reed relays muting `MIXED OUT` and `DELAY OUT` (power-on 10 s, delay-time change, preset recall) | Purely mechanical bypass (`SW1`) bypasses electronics even with power OFF | `[SCH][BOM][MAN]` **Exact.** |

---

## 2. Complete Signal Flow Architecture `[SCH]`

```
INPUT (JK1) ──► SW2 (UNIGAIN +4/-20 dBm) ──► SW1 (Mech Bypass) ──► HEAD AMP (TR120 discrete) [VR1 100KB INPUT ATT]
                                                                          │
                          ┌─────────────────────── DIRECT PATH ───────────┴───────────────┐
                          │                                                               ▼
                          │                                              MIX AMP (TR121) ◄── FEEDBACK RETURN
                          │                                                     │
                          │                                                     ▼
                          │                                              PRE-EMPHASIS (TR122: +12.3 dB HF shelf, 2.57–10.61 kHz)
                          │                                                     │
                          │                                                     ▼
                          │                                              LPF-1 (S097623: potted LC elliptic, ×1 ~19k / ×2 ~9.5k)
                          │                                                     │
                          │                                                     ▼
                          │                                              BUFFER (TR123) ◄── [FILTER SW -> TR23: -15.1 dB HF shelf, fp=5.96kHz]
                          │                                                     │
                          │                                                     ▼
                          │                                              INPUT S/H (IC5 HI-302 + TR124 2SK150, clocked at SAH)
                          │                                                ├──► PEAK HOLD (IC2/IC3 NJM082) ──► COMPARATOR (IC6/7 TDB0119)
                          │                                                │      (2-bit Range Code -> Companding RAMs IC41/43)
                          │                                                ▼
                          │                                              12-bit SAR A/D (IC8 NJM311 + IC31 MB63H101 + IC15 AM6012 + IC10 HI-303 ATT)
                          │                                                     │
                          │                                                     ▼
                          │                                              DRAM RING BUFFER (12× 4164 = 65,536×12-bit + 2× 4164 = 65,536×2-bit)
                          │                                                (Clocked by Analog LC-Varicap VCO: 1.84–4.2 MHz / 64 [or /128 in ×2])
                          │                                                     │
                          │                                                     ▼
                          │                                              12-bit + 2-bit COMPANDING D/A (IC15 AM6012 + IC14 HA-2525 + IC10 HI-303 ATT)
                          │                                                     │
                          │                                                     ▼
                          │                                              OUTPUT S/H (IC9 HI-201 + C88 2.7nF, ZOH aperture)
                          │                                                     │
                          │                                                     ▼
                          │                                              LPF-2 (S097624: potted LC elliptic) + VR4/VR5 Aperture Peaking
                          │                                                     │
                          │                                                     ▼
                          │                                              DE-EMPHASIS (TR125: exact inverse -12.3 dB HF shelf, 2.57–10.61 kHz)
                          │                                                │
                          │              ┌─────────────────────────────────┴─────────────────────────────────┐
                          │              ▼ (FEEDBACK BRANCH)                                                 ▼ (DELAY OUTPUT BRANCH)
                          │      FEEDBACK PHASE (TR126 + TR43 JFET: 0° / 180°)                    DELAY LEVEL DAC (RM-1 7-bit R-2R + 4053)
                          │              │                                                                   │
                          │      VR3 (50KB cal) ──► FEEDBACK LEVEL DAC (RM-2 7-bit R-2R + 4053)              ▼
                          │              │                                                        DELAY PHASE & FILTER LOW-SHELF (TR128/TR129)
                          │      SEND (JK5) ──► [External FX Loop] ──► RETURN (JK4)                 ├── TR78 JFET: 0° / 180° Delay Phase
                          │              │                                                          └── TR76 JFET: [FILTER SW -> -9.9 dB Low-Shelf, fp=60.5Hz]
                          │      TR65/64 Buffer ──► C84 (0.47µF) + TR44 [FILTER SW -> Loop HPF]              │
                          │              │                                                           ┌───────┴───────┐
                          │              └─────────────────────────► back to MIX AMP (TR121)         ▼               ▼
                          ▼                                                                   MIX OUT (TR127)    RL-2 ──► DELAY OUT (JK3)
                    MIX OUT (TR127: sums DIRECT + DELAY) ──► RL-1 ──► MIXED OUT (JK2)
```

> **CRITICAL TOPOLOGICAL FACT `[SCH]`:** Every repeat in the feedback loop traverses the **entire analog-digital-analog chain**: `MIX → Pre-emphasis → LPF-1 (ferrite saturation) → Buffer (FILTER HF shelf) → S/H → 12+2-bit Companding A/D → DRAM → Companding D/A → S/H (ZOH) → LPF-2 → De-emphasis → Feedback Phase → RM-2 → SEND/RETURN → FILTER Loop HPF → MIX`. Repeats therefore accumulate filter roll-off, phase dispersion, ZOH droop, companding quantization, and discrete-transistor/ferrite harmonics on **every pass**.

---

## 3. Stage-by-Stage Circuit Analysis & Equations

### 3.1 Input Stage & Head Amp (`TR120: 2SC1583F`) `[SCH][MAN][ART]`
- **UNIGAIN (`SW2`)**: Selects `+4 dBm` (56 kΩ input Z, max `+16 dBm` before clipping) or `-20 dBm` (560 kΩ input Z, max `-8 dBm`).
- **Discrete Differential Op-Amp**: `TR120` (`2SC1583F` dual matched NPN), tail sink `TR1` (`R10 = 330 Ω`), Class-AB output `TR2/TR3` (`R12 = 56 Ω`, `R16 = 100 Ω`), input clamping diodes `D1/D2` to `±15 V`.
- **Gain Range**: `2 dB (1.26×)` to `30 dB (31.6×)` controlled by `VR1` (`100KB INPUT ATT`) `[MAN]`.
- **Variable Frequency Response with Input Gain** (confirmed by BOSS SDE-3000D engineering notes `[ART]` and verified on `[SCH]`):
  - Feedback leg has `VR1 (100kΩ)` in parallel with **`C9 = 22 pF`** (and `R3=47kΩ + R4=100kΩ`).
  - Shunt leg to ground has **`R6 = 820 Ω` + `C8 = 10 µF`** (and `R2 = 3.3 kΩ` + `C3 = 10 µF` in `+4 dBm` mode).
  - At max gain (`R_f ≈ 100 kΩ`): HF pole $f_{p,\text{HF}} = \frac{1}{2\pi \cdot 22\,\text{pF} \cdot 100\,\text{k}\Omega} = 72.3\,\text{kHz}$ (subtle phase roll at 15–20 kHz); LF pole $f_{p,\text{LF}} = \frac{1}{2\pi \cdot 10\,\mu\text{F} \cdot 820\,\Omega} = 19.4\,\text{Hz}$ (full 1st-order HPF).
  - At minimum gain (`R_f → 0`): HF pole shifts > 1 MHz and LF pole collapses into a negligible shelf (gain approaches unity down to DC).
  - Direct path leaves Head Amp through `C1 (10 µF BP)` → `R198 (56 kΩ)` + `C96 (10 µF BP)` into `MIX OUT (TR127)`, achieving `10 Hz – 100 kHz (+0/−1 dB)` and `0.008% THD` `[MAN]`.

### 3.2 Pre-Emphasis (`TR122`) & De-Emphasis (`TR125`) `[SCH]`
Both stages use discrete `2SC1583F` differential amplifiers with **exact complementary RC networks**:
- **Pre-Emphasis (`TR122`)**: Input `R44 = 47 kΩ` in parallel with (`R43 = 15 kΩ` + `C22 = 0.001 µF`); feedback `R45 = 56 kΩ || C23 = 5 pF`.
  $$H_{\text{pre}}(s) = -\frac{R_{45}}{R_{44}} \cdot \frac{1 + s C_{22}(R_{43} + R_{44})}{1 + s C_{22} R_{43}} \cdot \frac{1}{1 + s C_{23} R_{45}}$$
  - Zero: $f_z = \frac{1}{2\pi \cdot 1\,\text{nF} \cdot 62\,\text{k}\Omega} = \mathbf{2,567\,\text{Hz}}$
  - Pole: $f_p = \frac{1}{2\pi \cdot 1\,\text{nF} \cdot 15\,\text{k}\Omega} = \mathbf{10,610\,\text{Hz}}$
  - Asymptotic HF boost: $62 / 15 = 4.133\times = \mathbf{+12.33\,\text{dB}}$ (`+9.33 dB` / `2.93×` at 10 kHz; Service Notes p. 6 cites "unity at 1 kHz and 2.5 at 10 kHz" for the shared SDE-1000/3000 block).
- **De-Emphasis (`TR125`)**: Exact inverse placed in feedback (`R150 = 47 kΩ || (R151 = 15 kΩ + C78 = 0.001 µF)` and `C77 = 5 pF`):
  $$H_{\text{de}}(s) \propto \frac{1 + s C_{78} R_{151}}{1 + s C_{78}(R_{150} + R_{151})}$$
  - Pole: $\mathbf{2,567\,\text{Hz}}$, Zero: $\mathbf{10,610\,\text{Hz}}$ (cancels Pre-emphasis flat to 0.00 dB in the linear domain).
- **Sonic Impact (Crucial!)**: High frequencies enter `LPF-1` (ferrite inductors) and the `Companding A/D` **up to +11 dB hotter** than lows — causing bright transients to trigger higher companding ranges and mild ferrite saturation sooner, while `De-emphasis` attenuates high-frequency quantization noise and ADC switching hash by **−9.3 to −11.0 dB**!

### 3.3 The Three-JFET Split `FILTER` Network `[SCH][MEASURED]`
> **MAJOR DISCOVERY:** Contrary to popular myth ("a simple low-pass / high-pass filter"), the SDE-3000 `FILTER` button (`IC18` pin 10) simultaneously switches **THREE separate JFETs** in different locations of the topology:

1. **High-Frequency Shelf — `TR23` on Buffer `TR123` (INSIDE Feedback Loop, post-`LPF-1`, pre-A/D) `[SCH][MEASURED]`:**
   - Feedback resistor `R71 = 22 kΩ` is shunted by `C47 = 0.001 µF` + `R82 = 4.7 kΩ` + `TR23` (`2SK30ATM-GR`, $R_{\text{DS(on)}} \approx 200\,\Omega$).
   - Transfer function:
     $$H_{\text{flt,HF}}(s) = \frac{1 + s C_{47}(R_{82} + R_{\text{DS}})}{1 + s C_{47}(R_{71} + R_{82} + R_{\text{DS}})}$$
   - **Pole:** $f_p = \mathbf{5,917\,\text{Hz}}$ (`5,961 Hz` ideal) | **Zero:** $f_z = \mathbf{32,481\,\text{Hz}}$ | **Depth:** **−14.8 dB** (`−15.09 dB` ideal).
   - Active on the **first delay AND compounded on every feedback repeat**.

2. **Output Low-Shelf (NOT a full HPF!) — `TR76` on Delay Phase `TR129` (OUTPUT Path, post-`RM-1`) `[SCH][MEASURED]`:**
   - Stage `TR129` has nominal non-inverting gain $G = \mathbf{+9.9\,\text{dB}}$ (`3.126×`) `[MAN]`.
   - With `FILTER = OFF`, `TR76` is ON, keeping `C113 (10 µF BP)` in the shunt leg (flat to < 10 Hz).
   - With `FILTER = ON`, `TR76` turns OFF, leaving **`C116 = 0.056 µF`** with **`R260 = 47 kΩ`**:
     $$H_{\text{flt,LF}}(s) = \frac{1}{G} \cdot \frac{1 + s / \omega_z}{1 + s / \omega_p}, \quad f_p = \frac{1}{2\pi \cdot 56\,\text{nF} \cdot 47\,\text{k}\Omega} = \mathbf{60.47\,\text{Hz}}, \quad f_z = \frac{f_p}{3.126} = \mathbf{19.34\,\text{Hz}}$$
   - **Depth:** **−9.9 dB Low-Shelf** (NOT an infinite-cut HPF!).

3. **Feedback-Loop High-Pass — `TR44` on `RETURN` Buffer `TR65/TR64` (INSIDE Feedback Loop) `[SCH]`:**
   - `C84 = 0.47 µF/50V` + `R159 = 10 kΩ` / `R381 = 10 kΩ`, switched by `TR44` (soft-ramped by `R164 = 1 MΩ`, `C85 = 0.039 µF` → 39 ms anti-click ramp).
   - With `FILTER = ON`, repeated echoes lose low-end rumble on **every feedback pass** ($f_c \approx 34\text{–}68\,\text{Hz}$ depending on loading `[SCH][INFER]`), while the first echo gets its bass tightened by `TR76` (`−9.9 dB` low-shelf).

#### Quantitative Verification Against Hardware IR (`eugtone` 2018, Feedback = 0) `[MEASURED]`
Evaluating `H_flt,HF(s) × H_flt,LF(s)` with **ZERO free parameters** against `SDE_IR_filter_off.wav − SDE_IR_off_off.wav`:

| Frequency | Schematic Model (dB) | Measured ×1 (dB) | Measured ×2 (dB) | Error (Model − ×1) |
|---:|---:|---:|---:|---:|
| 20 Hz | −7.03 | −6.74 | −6.65 | −0.29 dB |
| 30 Hz | −5.41 | −5.32 | −5.24 | −0.09 dB |
| 50 Hz | −3.17 | −3.15 | −3.16 | −0.02 dB |
| 100 Hz | −1.06 | −1.07 | −1.09 | +0.01 dB |
| 500 Hz | +0.05 | +0.03 | +0.05 | +0.01 dB |
| 1,000 Hz | 0.00 | +0.01 | 0.00 | −0.01 dB |
| 3,000 Hz | −0.83 | −0.80 | −0.82 | −0.02 dB |
| 5,000 Hz | −2.11 | −2.04 | −2.08 | −0.06 dB |
| 8,000 Hz | −4.13 | −4.01 | −4.08 | −0.12 dB |
| 12,000 Hz | −6.40 | −6.23 | *(stopband)* | −0.16 dB |
| 17,000 Hz | −8.48 | −8.28 | *(stopband)* | −0.19 dB |

- **RMS Error across 20 Hz – 17 kHz (9 octaves, zero free parameters): `0.1117 dB`.**
- **Refuted Hypothesis:** Pure 1st-order HPF (to −∞ dB) gave `−8.39 dB` at 20 Hz (error `−1.65 dB`, RMS `0.386 dB`). The −9.9 dB low-shelf law reduced 20 Hz error by 5.7× and total RMS error to `0.11 dB`.

### 3.4 Anti-Aliasing & Reconstruction LC Filters (`S097623` & `S097624`) + ZOH Aperture `[SCH][MAN][MEASURED]`
- **Hardware Modules**: Two sealed potted 6-pin passive LC ladder modules (`LPF-1 = S097623`, `LPF-2 = S097624`), each terminated with `1.8 kΩ` source and `2.2 kΩ` load resistors (`2.0 kΩ` characteristic Z). Each module houses TWO completely independent LC ladders switched by JFETs (`TR25/TR24` on LPF-1, `TR53/TR41` on LPF-2, with 47 ms click-suppression ramps `C60/61/71/79 = 0.047 µF`):
  - **`TIME ×1`**: Nominal bandwidth **19 kHz** (`10 Hz – 17 kHz +0.5/−3 dB` total including ZOH `sinc`) `[MAN]`.
  - **`TIME ×2`**: Nominal bandwidth **9.5 kHz** (`10 Hz – 8 kHz +0.5/−3 dB` total including ZOH `sinc`) `[MAN]`.
- **Aperture-Compensation Peaking (`VR4`, `VR5`) `[SCH][MAN]`**:
  - Around `LPF-2`, passive bridged-RC networks (`×1`: `C72=470pF, C73=2.7nF, R127=27kΩ, VR4=10kΩ`; `×2`: `C80=1.5nF, C81=1.5nF, R152=27kΩ, VR5=10kΩ`) are factory-trimmed to compensate ZOH $\text{sinc}(\pi f / f_s)$ droop:
    - `×1` at 8.5 kHz: ZOH `sinc` = `−0.55 dB`, trimmed via `VR4` to `−0.2 dB` (`+0.35 dB` boost).
    - `×2` at 5.0 kHz: ZOH `sinc` = `−0.77 dB`, trimmed via `VR5` to `−0.2 dB` (`+0.57 dB` boost).
- **Measured Total Magnitude Characteristics (`SDE_IR_off_off.wav` & `SDE_IR_off_timex2.wav`) `[MEASURED]`**:
  - After factoring out Zero-Order-Hold $\text{sinc}(\pi f / f_s)$ ($f_{s1} = 43,545.5\,\text{Hz}$, $f_{s2} = 21,772.8\,\text{Hz}$):
    - **`×1` net LPF1+LPF2**: Dead flat (`0.00 ± 0.16 dB`) up to `15.5 kHz`; `−1.16 dB` at `17.0 kHz`; `−3.15 dB` at `19.0 kHz`; `−17.26 dB` at `21.0 kHz` (**−108.8 dB/oct** transition slope).
    - **`×2` net LPF1+LPF2**: Flat up to `7.0 kHz` (`−0.05 dB`); `−1.29 dB` at `8.0 kHz` (`−3.31 dB` total with ZOH); **elliptic passband dip `−6.81 dB` at `8.85 kHz`** followed by **passband edge ripple peak `−4.71 dB` (+2.1 dB bump) at `9.50 kHz`**; then plunges at **−121.5 dB/oct** (`10.5 → 12.75 kHz`) to `−60.8 dB` floor by `13.5 kHz`.
  - **Filter Order Deduction `[INFER]`**: Combined transition slope of `−121.5 dB/oct` with a pronounced passband edge ripple peak at `9.5 kHz` and dip at `8.85 kHz` is characteristic of **two cascaded 7th-order (or 9th-order) passive Cauer/elliptic LC ladders** (`14th–18th` combined order), likely with slight inductor Q-loss & unit-to-unit detuning between `LPF-1` and `LPF-2`.
  - **Ferrite Core Magnetic Saturation `[ART][INFER]`**: BOSS engineers explicitly identified **"magnetic saturation in the anti-alias filter"** as a key contributor to the SDE-3000's warmth. Because `LPF-1` sits directly after `+12.3 dB` Pre-emphasis, high-frequency energy drives the miniature ferrite inductors into soft odd-order hysteresis/saturation (softening pick attack and snare transients). Exact B-H threshold requires direct hardware THD vs frequency/level sweep (`ROADMAP.md`).

### 3.5 Floating-Point Gain-Ranging Companding PCM (12-Bit Mantissa + 2-Bit Exponent) `[SCH][BOM][MAN]`
Unlike the SDE-1000 and BOSS DD-2/DD-3 (which use an analog `NE570` compander), the SDE-3000 implements an **instantaneous/peak-held 3-range digital floating-point converter** using a single shared 12-bit `AM6012` DAC (`IC15`) and a 3-tap 1% metal-film attenuator (`IC10: HI-303`):

- **Full-Scale DAC Voltage (`TP-1`)**:
  - `AM6012` reference current: $I_{\text{ref}} = +15\,\text{V} / (R_{197}\,10\text{k} + R_{196}\,5\text{k}) = 1.000\,\text{mA} \implies I_{\text{FS}} = 4.000\,\text{mA}$ (`±2.000 mA` bipolar offset via `R177 7k + VR6 1k`).
  - `HA-2525` (`IC14`) feedback `R179 = 5.00 kΩ` → **$V_{\text{FS}} \approx \pm 9.5\text{–}10.0\,\text{V}$** (`±9 V` typical in Service Notes p. 13).
- **Peak Hold (`IC2, IC3: NJM082`)**:
  - Dual positive/negative precision peak detector (`D5/D6`, `D11/D12`), hold capacitors `C17 = C32 = 0.01 µF`, discharge `R27 = R58 = 1 MΩ` ($\tau_{\text{rel}} \le 10\,\text{ms}$, visibly tracking low-frequency cycles on Service Notes p. 11–12 scope photos so the range steps down smoothly across zero crossings!).
- **Comparator Threshold Ladder (`IC6, IC7: TDB0119`, `R110–R117` 1% MF on ±15 V)**:
  - Total divider per rail: $1500 + 120 + 180 + 68 = 1868\,\Omega$.
  - **Threshold 1 (Range 3 ↔ Range 2):** $15 \times \frac{68}{1868} = \mathbf{\pm 0.5460\,\text{V}}$ (Service Notes table: `±0.55 V`).
  - **Threshold 2 (Range 2 ↔ Range 1):** $15 \times \frac{68 + 180}{1868} = \mathbf{\pm 1.9914\,\text{V}}$ (Service Notes table: `±1.99 V`).
- **Attenuator Ladder (`IC10: HI-303`, `R166=1200 Ω`, `R167=300 Ω`, `R165=120 Ω` 1% MF, total = 1620 Ω)**:

| Companding Range | Input Peak `|Vin|` | `IC10` Pin 6, 9 | Attenuator Gain | Gain (dB) | Headroom over Threshold | Effective Step (at ±9.5 V) |
|---|---|---|---|---|---|---|
| **Range 1 (Full)** | `> 1.991 V` | `H, H` | `1620 / 1620 = 1.00000` | `0.00 dB` | Full scale `±9.5 V` | `4.639 mV` (12-bit) |
| **Range 2 (Mid)** | `0.546 – 1.991 V` | `H, L` | `420 / 1620 = 0.25926` | `−11.73 dB` | `±2.46 V` (+24% margin) | `1.203 mV` (13.95-bit eq.) |
| **Range 3 (Low)** | `< 0.546 V` | `L, H` | `120 / 1620 = 0.07407` | `−22.61 dB` | `±0.70 V` (+29% margin) | `0.344 mV` (**15.75-bit eq.**) |

- **Effective Dynamic Range**: $12 + \log_2(13.5) = \mathbf{15.75\text{ bits}}$ → `96.6 dB` unweighted, matching Roland's **`100 dB typ` (IHF-A)** specification `[MAN]`!
- **Sonic Artifacts of Companding**:
  1. **Signal-dependent quantization noise modulation ("breathing" of 12-bit grain):** Loud signals have 12-bit quantization noise (`−74 dB` relative to full scale, i.e., ~`−52 dB` relative to a `-22 dB` signal if held in Range 1 during the Peak Hold decay tail!).
  2. **Range-switching micro-glitches:** Slight resistor/switch-impedance/DC-offset mismatch across `HI-303` (`IC10`) when crossing `±0.546 V` and `±1.991 V` (even twice per low-frequency waveform cycle, visible on Service Notes p. 12 `TP-1` scope trace).
  3. **AM6012 Differential Nonlinearity (±0.025% / ~±1 LSB)** and **3-bit MSB segment boundaries** add subtle odd/even low-level grain (`0.03% THD typ` at 1 kHz `[MAN]`).

### 3.6 Clocking, DRAM Ring Buffer & Analog LC-Varicap VCO `[SCH][MAN]`
- **Timing Divider (`IC31: MB63H101`)**:
  - Exactly **64 `MSCK` cycles per `SAH` sample** in `TIME ×1` (`128` in `TIME ×2`) `[SCH p. 10]`.
  - Factory VCO calibration (Service Notes p. 23, Step 3): Adjust `L1` for **`3010 ± 1 ms`** at max delay in `TIME ×2` (`65,536` DRAM samples):
    $$f_{s,\times 2} = \frac{65536}{3.010\,\text{s}} = \mathbf{21,772.76\,\text{Hz}} \quad (T_{s2} = 45.93\,\mu\text{s})$$
    $$f_{s,\times 1} = \frac{65536}{1.505\,\text{s}} = \mathbf{43,545.51\,\text{Hz}} \quad (T_{s1} = 22.96\,\mu\text{s})$$
    $$f_{\text{MSCK,nom}} = 64 \times f_{s,\times 1} = \mathbf{2.7869\,\text{MHz}} \quad (\text{Service Notes p. 10/12: } 358\,\text{ns} / 2.8\,\text{MHz})$$
- **Delay Time Addressing**:
  - Changing Delay Time via front-panel buttons updates the **16-bit DRAM wrap-around length $N \in [0..65535]$** (`DATA/SHIFT` serial load to `MB63H101` — muted during change, no pitch shift!).
  - Changing **`TIME ×1–×1.5` rear knob (`VR8`)** OR **`MODULATION` (LFO / CV IN)** continuously sweeps the **analog VCO frequency $f_{\text{MSCK}}$** while keeping DRAM length $N$ fixed — producing true **variable-sample-rate (VSR) pitch shifting** with zero digital interpolation!
- **Analog VCO Operating Range (`CV Linearizer` table, Service Notes p. 12) `[SCH][MAN]`**:

| Mode | `IC49A` Pin 1 | VCO `MSCK` | `fs` (`×1`) | `fs` (`×2`) | Delay Multiplier |
|---|---:|---:|---:|---:|---:|
| `MOD OFF, ×1` | `0.0 V` | `2.80 MHz` | `43.75 kHz` | `21.88 kHz` | `1.00×` (0–1500 / 3000 ms) |
| `MOD ON (DEPTH=99), ×1` | `0.0 V to −6.0 V` | `2.80 → 4.20 MHz` | `43.75 → 65.63 kHz` | `21.88 → 32.81 kHz` | **`1.00× → 0.667×`** (**UNIPOLAR SHORTENING!**) |
| `MOD OFF, ×1.5` | `+2.8 V` | `1.84 MHz` | `28.75 kHz` | **`14.38 kHz`** | `1.52×` (0–2250 / 4500 ms; aliases above 7.2 kHz in ×2!) |

- **CRITICAL MODULATION DISCOVERY `[SCH][MAN]`**:
  - The SDE-3000 modulation is **UNIPOLAR DOWNWARD IN DELAY TIME (UPWARD IN CLOCK FREQUENCY)**! At `DEPTH = 99`, `IC49A` outputs a **0 V to −6 V unipolar triangle**, sweeping `MSCK` from `2.8 MHz` up to `4.2 MHz` (`1.5:1` ratio = delay sweeps from `100%` down to `66.7%` of set time!).
  - **CV Linearizer (`IC49A/B` + `D38–D41`) `[SCH]`**: Four silicon diode breakpoints (`D39` at `+1.66 V`, `D41` at `+4.53 V`, `D40` at `+9.13 V`, `D38` at `+13.39 V` at `IC49B` pin 7) form a piecewise-linear shaper compensating the `KV1226` varicap $f \propto (1 + V/V_j)^{\gamma/2}$ curve, leaving slight organic residual curvature between breakpoints.
  - **Unintentional VCO Drift `[ART][MAN]`**: Because the LC-varicap VCO has no crystal PLL, thermal/supply drift slowly shifts `MSCK` by ~0.1–0.4% (explicitly noted by Yoshi Ikegami `[ART]` and Owner's Manual p. 6; CPU `T1` measures `HDCK = MSCK / 2^16 ≈ 42.7 Hz` to update the display when MOD is OFF!).

### 3.7 LFO (`0.05–10 Hz`) & Control Law Anchors `[SCH][MAN][INFER]`
- **LFO Core (`IC47: BA662A` + `IC37B: NJM082` + `TR96` + `C167 = 0.047 µF`)**:
  - Pure **analog triangle-wave oscillator** (`0 V to 12 V` inverted output at `JK11 INV OUT` for dual-unit stereo "seesaw" modulation!).
  - **Exponential Rate Converter (`TR94, TR95` + `ERS-B33G561` 560 Ω Posistor)** driven by `RM-9` (`0 V @ RATE 0` → `5 V @ RATE 99`), calibrated at `VR7` for **`100 ms/cycle = 10.0 Hz` at `RATE = 99`** and **`0.05 Hz` at `RATE = 0`** (`200:1` exponential span: $f_{\text{LFO}}(r) \approx 0.05 \cdot 200^{r/99}$ `[INFER]`, initial estimate superseded in the DSP by [measured lamp periods](CALIBRATION.md)).
- **Mod Depth (`IC48: BA662A`)**: Linear OTA VCA driven by `RM-8` (`0..+5 V`), smoothed by `C150 = 1 µF` + `R345/R316` (`DEPTH = 50` gives `0 to −3 V`, `DEPTH = 99` gives `0 to −6 V` → linear in `DEPTH` `[SCH p. 12]`).
- **Feedback Level (`RM-2` 7-bit R-2R + `4053`)**:
  - **Calibrated Unity Anchor `[MAN p. 23]`**: **`FEEDBACK = 80`** = exact unity loop gain (`1.000`, infinite sustain threshold); `81–99` > unity (runaway self-oscillation); `0` = off (single delay).
- **Delay Output Level (`RM-1` 7-bit R-2R + `4053`)**:
  - **Calibrated Unity Anchor `[MAN p. 6]`**: **`OUT = 60`** = exact `1:1` unity gain (`Direct : Delay = 1:1`); `61–99` boosts delay above direct!
- **Phase Switches (`TR78` Delay Phase, `TR43` Feedback Phase) `[SCH]`**:
  - Both switch discrete `2SC1583F` stages (`TR128`, `TR126`) between non-inverting (`0°`) and inverting (`180°`).
  - Note BOSS `[ART]` observation: the discrete switching network (`C114 10µF BP`, `C17 0.01µF`, `R227 680Ω` / `C83 10µF BP`, `C82 0.01µF`, `R138 330Ω`) introduces tiny phase/LF-pole asymmetry between `0°` and `180°` modes when mixed with dry!

---

## 4. Hardware IR Grading (`impulse_response/gearspace/*.wav`) `[MEASURED]`

Per `arqueologia-de-audio/references/medir.md`, all four WAV files in `impulse_response/gearspace/` were audited before use:
- **Origin**: Gearspace thread *"Roland SDE 3000 A in this age of plug-ins?"* (post #14 by `eugtone`, 2018-05-11): profiled via white noise on a hardware SDE-3000 (`OUT = 50`, `MOD = 0`, `FEEDBACK = 0`), converted to `44.1 kHz / 24-bit / 1.000 s` mono WAVs via *"mean-phase-transform"*.
- **Measured Verification**:
  - Hilbert minimum-phase cross-correlation: **`0.99947` to `0.99971` at lag 0** across all 4 files.
  - Peak normalized to `−0.42 dBFS` (`0.952381`); absolute latency and gain are stripped.
- **Grade**: **Tier-1 `[MEASURED]` magnitude reference (20 Hz – 20 kHz)** for linear steady-state transfer function of all 4 switch combinations (`FILTER OFF/ON × TIME ×1/×2`). **NOT valid** for nonlinear THD, ferrite saturation, companding noise floor, excess group delay, or feedback-loop HPF (`TR44/C84`, because `FEEDBACK = 0`).

---

## 5. Factory Presets (8 Memories) `[MAN]`

Transcribed from Roland SDE-3000 Owner's Manual pp. 13–14 (*"The Panel Settings 1 to 8 are pre-programmed in Memory from the manufacturer"*):

| Slot | Name | TIME (ms) | FB | OUT | RATE | DEPTH | FILTER | ×2 | D.PHASE | MOD | FB.PHASE |
|---|---|---:|---:|---:|---:|---:|:---:|:---:|:---:|:---:|:---:|
| A-1 | Echo | 250 | 35 | 30 | 40 | 05 | ON | OFF | ON | ON | OFF |
| A-2 | Echo Slow Attack | 300 | 55 | 45 | 00 | 00 | ON | OFF | OFF | OFF | OFF |
| A-3 | Weak Echo | 160 | 55 | 10 | 34 | 12 | ON | OFF | OFF | ON | OFF |
| A-4 | Doubling | 70 | 12 | 50 | 68 | 00 | OFF | OFF | ON | ON | ON |
| B-1 | Chorus 1 | 26 | 00 | 60 | 40 | 99 | ON | OFF | ON | ON | OFF |
| B-2 | Chorus 2 | 25 | 40 | 60 | 75 | 30 | ON | ON | ON | ON | ON |
| B-3 | Flanger | 2.5 | 68 | 60 | 35 | 99 | ON | OFF | ON | ON | ON |
| B-4 | Sound On Sound | 3000 | 00 | 45 | 00 | 00 | OFF | ON | OFF | ON | ON |

TIME shows the panel reading at nominal VR8. B-2 stores 12.5 ms and B-4 stores 1500 ms before doubling. See [calibration data](CALIBRATION.md) for the current DSP and the panel controls.

---

## 6. Refuted Myths & Discrepancies

1. **Myth: "The SDE-3000 uses an NE570 analog compander" (Syntaur parts catalog, forum posts).**
   - **Refuted `[SCH][BOM]`:** `NE570N` is **SDE-1000 ONLY** (`IC15` in SDE-1000). The SDE-3000 has **zero** analog compander chips; it uses a 3-range digital gain-ranging floating-point PCM scheme (`IC2/3` Peak Hold + `IC6/7 TDB0119` + `IC10 HI-303` + `IC41/43` Companding RAMs).
2. **Myth: "The `FILTER` button is a simple low-pass filter (or steep HPF + LPF)."**
   - **Refuted `[SCH][MEASURED]`:** It switches **three JFETs** (`TR23`, `TR76`, `TR44`): a **−15.1 dB HF shelf** (`fp = 5.96 kHz`) inside the loop, a **−9.9 dB LF low-shelf** (`fp = 60.5 Hz, fz = 19.3 Hz`) on the delay output (`0.11 dB RMS` match vs hardware!), and a **loop HPF** (`C84 = 0.47 µF`) on the feedback return.
3. **Myth: "LFO Rate goes from 0.05 Hz to 10 kHz" (Owner's Manual p. 6).**
   - **Refuted `[SCH][MAN p. 23]`:** Typo in the Owner's Manual. Schematic (`p. 19`) explicitly prints **`0.05–10Hz`**, and Service Notes calibration (`p. 23`) sets `RATE = 99` to **`100 ms/cycle = 10.0 Hz`**.
4. **Myth: "Modulation sweeps delay time symmetrically ± around the set time."**
   - **Refuted `[SCH p. 12]`:** `IC49A` outputs a **unipolar negative triangle (`0 V` to `−6 V`)**, sweeping VCO clock **upward only** (`2.8 → 4.2 MHz`), so delay time only **shortens** from `100%` down to `66.7%` of the displayed value.
5. **Myth: "The SDE-3000A added the rear `×1–×1.5` delay expanding knob" (Japanese blog posts).**
   - **Refuted `[SCH][MAN]`:** The original 1983/1984 SDE-3000 already had `VR8` (`50KB DTx1.5`) on the rear panel. SDE-3000A is electrically equivalent in audio path (minor production/cosmetic revision; no public SDE-3000A service addendum exists).

---

## 7. Sources Searched That Do Not Exist Publicly

Documented per `jardimsonoro/references/dsp-modeling.md`:
- **`MSM80C49-44RS` Mask ROM dump:** Searched VCFed, EEVblog, GitHub, SynthDIY, Japanese repair blogs. Not publicly dumped (Oki CMOS MCS-48 mask ROMs do not respond to standard Intel 8749 readout protocols).
- **Internal L/C schematic of potted filters `LPF S097623` & `LPF S097624`:** Searched Roland service notes, Japanese blogs, DIYstompboxes, GroupDIY. Potted custom modules; no X-ray or de-potted schematic exists publicly.
- **Roland US/JP Patents specifically detailing SDE-3000 floating-point companding PCM / `MB63H101`:** Searched Google Patents, Justia, JP patent queries (`特開昭58/59 ローランド ディレイ`). No digitized English/JP patent text matched the SDE-3000 circuit specifically (note: 1982–1984 Japanese utility models / *Jitsuyo Shinan* are largely unindexed on Google Patents).
- **Roland SDE-3000A separate Service Notes addendum:** Not found publicly; authoritative Guitar World / studio reports confirm identical audio architecture to SDE-3000.
- **Raw time-domain hardware recordings (sine sweeps at multiple levels, impulse trains with Feedback > 0, LFO modulation captures):** Not yet present in `delayland/`; required to close `[INFER]` items (see `docs/ROADMAP.md`).
