# Yoshidelay 3000 (YD-3000)

White-box circuit reconstruction of the **1983 Roland SDE-3000 Digital Delay**, built in tribute to lead designer **Yoshi Ikegami**.

![Yoshidelay 3000 showing factory A-1](docs/rack.png)

Select **BANK A/B** and tap **1–4** to recall a panel setting. Hold a number for two seconds to save an edit in the session. Hold a rocker to repeat or use Shift for steps of ten. Double-click INPUT for unity. The lower strip provides host sync, routing and the full preset library.

See the [hardware measurements and listening notes](docs/CALIBRATION.md) for the video observations, IR comparison and remaining differences.

## Download and installation

[GitHub releases](https://github.com/nagualcode/yoshidelay/releases) provide CLAP and VST3 for Windows x64, Linux x64 and Apple Silicon. macOS also includes AUv2. Verify the ZIP against SHA256SUMS.txt and copy each complete bundle into the corresponding host scan directory. macOS uses ad hoc signing. The binaries are not notarized.

### Upgrading from Delayland

Version 0.4 introduces a new plugin identity. CLAP uses `com.jardimsonoro.yoshidelay3000`, VST3 derives its class ID from the same string and AUv2 uses `aufx / Yd3K / JdSn`. Old sessions still need the old plugin. Back up the old binaries before replacing same-named bundles. Save previous settings separately for manual recall.

## Architecture

Yoshidelay 3000 models the complete analog-digital-analog (ADA) signal path from the Roland SDE-3000 Service Notes (Feb 5, 1984) and hardware impulse response measurements:

- **Input & Head Amp (`TR120 2SC1583F`, `TR121 2SA970`):** Rear `UNIGAIN` (`+4 dBm` / `-20 dBm`), `INPUT ATT` (`VR1 100 kΩ` + `C9 = 22 pF` ultrasonic pole, effective 1.5 Hz coupling HPF), and smooth Class-A/AB rail saturation (`±9.5 V` TP-1 reference).
- **Pre-emphasis / De-emphasis (`TR122` / `TR125`):** Exact mirror analog shelves (`f_z = 2,567 Hz`, `f_p = 10,610 Hz`, `±12.33 dB`) bracketing the anti-aliasing filter and converters.
- **Custom Encapsulated LC Low-Pass Filters (`LPF-1 S097623`, `LPF-2 S097624`):** Cascaded 7th-order lossy elliptic sections fitted to the `TIME ×1` and `TIME ×2` responses, with `LPF-1` ferrite-core flux saturation and `LPF-2` `VR4`/`VR5` aperture peaking.
- **3-JFET `FILTER` Network (`TR23`, `TR76`, `TR44`):** Loop HF shelf (`TR23`), `-9.9 dB` output low-shelf (`TR76`), and `33.86 Hz` feedback-return HPF (`TR44`).
- **12+2-Bit Floating-Point Companding PCM (`IC2/3`, `TDB0119`, `HI-303`, `AM6012`):** Peak-hold auto-ranging (`0 dB`, `-11.73 dB`, `-22.61 dB`) with 12-bit signed mantissa stored in a true 65,536-sample DRAM ring buffer.
- **True Variable-Sample-Rate (VSR) VCO & Unipolar Modulation (`BA662A`, `KV1226`, `VR8`):** `43.55 kHz` (`×1`) / `21.77 kHz` (`×2`) variable clock slowed up to `×1.5` (`4500 ms`) via rear `VR8`, swept strictly upward (`1.0×–1.5×`) by unipolar `0 V to −6 V` triangle modulation, plus `HOLD` DRAM write-inhibit and **Dual Stereo (`INV CV`)** twin-unit mode (`INV OUT -> CV IN`).

## Preset Library

The library includes eight [1983 memories](docs/CIRCUIT.md#5-factory-presets-8-memories-man), six vintage reference settings, six artist studies, two dual racks, two experimental patches and six Ariwa Dub settings. Use the arrows to browse all 30. Click the preset title to open the library. Select a tile to load that preset and return to the rack. **Close** or **Esc** returns with your edits intact. Release HOLD before recalling a sound.

![YD-3000 preset library](docs/presets.png)

### Ariwa Dub · slots 25–30

The two 303 ms settings take their timing from the repeating chords, snare and skank in Mad Professor’s *A Dub Lesson*. The settings are listening studies. Both run freely with modulation off and matched left and right times. For a centered return, feed Brixton Aux a mono send.

| Slot | Preset | Time | Feedback dial | Output | Try it on |
| --- | --- | --- | --- | --- | --- |
| 25 | Mad Dub Horns | 303 ms | 59 | Mix Out | A single brass stab on an insert |
| 26 | Brixton Aux | 303 ms | 59 | Delay Only | A shared aux for snare and keys |
| 27 | Bruce Road Guitar | 148 ms | 43 | Mix Out | Short filtered guitar chops |
| 28 | Gautrey Road Piano | 227 ms | 62 | Mix Out | Offbeat piano chords |
| 29 | Coco Bass | 404 ms | 65 | Mix Out | A gently drifting bass fill |
| 30 | No Protection Vocal | 606 / 623 ms | 71 | Dual Stereo | A long, wide vocal throw |

For a live throw, put Brixton Aux on a return, start with the send down, open it for one hit and close it again. Leave the return up while the repeats decay. Preset recall changes routing, so check Delay Only when switching patches on an aux.

## Building & Testing

```bash
# Run full test suite with real-time allocation auditing (rt-paranoid)
cargo test --release --lib --no-default-features --features rt-paranoid --locked

# Build offline renderer and benchmark
cargo build --release --bin yoshidelay3000-render --no-default-features --locked
./target/release/yoshidelay3000-render bench

# Verify rendered impulse responses against hardware WAVs
python3 tools/verify_plugin_irs.py
```

See [docs/CIRCUIT.md](docs/CIRCUIT.md) for the complete stage-by-stage circuit archaeology and [docs/ROADMAP.md](docs/ROADMAP.md) for measurement protocols.

## Service bench and fault isolation

Use [the circuit map](docs/CIRCUIT.md) for designators and [the calibration log](docs/CALIBRATION.md) for observations. Schematics establish topology. The transfer functions of the sealed modules, saturation knees, range hysteresis and intermediate panel tapers are estimates. The 1 kHz normalization removes absolute gain information.

| Bench point | Rust source under src/dsp | Invariant to check |
|---|---|---|
| TR120 → direct and TR121 summing node | headamp.rs, channel.rs | TP1 reference ±9.5 V per unit. UNIGAIN sensitivity and the output pad are paired. |
| TR122 → LPF-1 → TR23 | emphasis.rs, lpf.rs | Pre-emphasis precedes saturation. TR23 loss accumulates on every pass. |
| S/H → IC2/3 → IC6/7 → DRAM | compander.rs, channel.rs | One signed 12-bit word and range code per VCO strobe. HOLD recirculates bits without another conversion. |
| DAC → LPF-2 → TR125 | lpf.rs, emphasis.rs | Aperture compensation precedes de-emphasis. Measure the complete chain before tuning a single pole. |
| Return to TR121 | channel.rs | Feedback phase, RM-2 and TR44 are inside the loop. OUT and TR76 must leave the regeneration rate unchanged. |
| Clock, VR8 and IC47 | vco_lfo.rs | Nominal 65536 / 1.505 Hz, half in ×2. Expansion divides clock frequency. Modulation increases it. |

The delay address is in nominal ×1 samples. Changing the clock changes pitch and readout time together. At host rates up to 50 kHz the analog path runs at twice host rate with 20 frames of host latency. Check direct and bypass impulse alignment after modifying oversample.rs. Higher rates use the host clock directly.

Keep allocation, file I/O and panel memory locks outside process(). Reset allocates the ring. The host persists panel settings per instance. Keep parameter identifiers stable and review both src/factory.rs and presets/ when changing the library. Local patches in vendor/ cover Metal window isolation and CLAP state notifications.

### Reproduce a build

Install Rust stable and cargo-truce 6.3.0 with cargo install cargo-truce --version 6.3.0 --locked. Use cargo truce build --clap --vst3 and append --au2 on macOS. Bundles land in target/bundles. IR checks require Python, NumPy, SciPy and Matplotlib. Video analysis additionally uses FFmpeg and local test footage.

## Engineering roadmap

| Stage | Current evidence | Remaining work |
|---|---|---|
| 1. Circuit reconstruction | Topology mapped through the feedback return | Confirm loading at TR44 and the input stage |
| 2. DSP and calibration | VSR, 12+2 PCM, two ranges and three FILTER paths implemented. Four profile fits span 0.29–0.94 dB RMS at 44.1 kHz. | True phase, ± level sweeps, gain tables and peak hold |
| 3. Rack and host integration | Eight writable memories, stereo extensions, AU strict validation and pluginval level 10 on macOS | Cross-platform releases and real DAW session recall |
| 4. Musical validation | Lamp periods and moving echoes extracted from footage | Compare individual returns at FB 60/75/79/80/81, clipping spectra, pitch and stereo motion against line captures |

The [bench plan](docs/ROADMAP.md) contains the proposed measurement sequences. Prioritize simultaneous dry and wet 96 kHz / 24-bit captures with fixed converter trims. Keep a second unit or unseen settings for validation. Retain raw levels and record all switch positions.
