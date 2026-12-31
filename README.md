# Delayland

White-box circuit reconstruction of the **1983 Roland SDE-3000 Digital Delay**, built in tribute to lead designer **Yoshi Ikegami**.

## Architecture

Delayland models the complete analog-digital-analog (ADA) signal path from the Roland SDE-3000 Service Notes (Feb 5, 1984) and hardware impulse response measurements:

- **Input & Head Amp (`TR120 2SC1583F`, `TR121 2SA970`):** Rear `UNIGAIN` (`+4 dBm` / `-20 dBm`), `INPUT ATT` (`VR1 100 kΩ` + `C9 = 22 pF` ultrasonic pole, `C8 = 10 µF` / `R6 = 820 Ω` coupling HPF), and smooth Class-A/AB rail saturation (`±9.5 V` TP-1 reference).
- **Pre-emphasis / De-emphasis (`TR122` / `TR125`):** Exact mirror analog shelves (`f_z = 2,567 Hz`, `f_p = 10,610 Hz`, `±12.33 dB`) bracketing the anti-aliasing filter and converters.
- **Custom Encapsulated LC Low-Pass Filters (`LPF-1 S097623`, `LPF-2 S097624`):** Cascaded 7th-order lossy Chebyshev Type I LC ladders in both `TIME ×1` (`18.88 kHz`) and `TIME ×2` (`9.34 kHz`) modes, with `LPF-1` ferrite-core flux saturation and `LPF-2` `VR4`/`VR5` aperture peaking.
- **3-JFET `FILTER` Network (`TR23`, `TR76`, `TR44`):** Loop HF shelf (`TR23`), `-9.9 dB` output low-shelf (`TR76`), and `48 Hz` feedback-return HPF (`TR44`).
- **12+2-Bit Floating-Point Companding PCM (`IC2/3`, `TDB0119`, `HI-303`, `AM6012`):** Peak-hold auto-ranging (`0 dB`, `-11.73 dB`, `-22.61 dB`) with 12-bit signed mantissa stored in a true 65,536-sample DRAM ring buffer.
- **True Variable-Sample-Rate (VSR) VCO & Unipolar Modulation (`BA662A`, `KV1226`, `VR8`):** `43.55 kHz` (`×1`) / `21.77 kHz` (`×2`) variable clock slowed up to `×1.5` (`4500 ms`) via rear `VR8`, swept strictly upward (`1.0×–1.5×`) by unipolar `0 V to −6 V` triangle modulation, plus `HOLD` DRAM write-inhibit and **Dual Stereo (`INV CV`)** twin-unit mode (`INV OUT -> CV IN`).

## Preset Library

The internal browser contains 28 presets: the existing A/B and studio groups, plus four black-box translations of one-tap vintage reference settings. The translations map time and feedback directly, map the reference Mix 50% balance to `INPUT ATT = -2.5 dB` and `DELAY OUT = 32`, and disable reference-only grit, smear, high-pass, modulation, ducking, stereo offset, and tap patterns. This is a proxy-derived listening set, not a claim of hardware identity; see [docs/ROADMAP.md](docs/ROADMAP.md) for measurements and unresolved differences.

## Building & Testing

```bash
# Run full test suite with real-time allocation auditing (rt-paranoid)
cargo test --release --lib --no-default-features --features rt-paranoid --locked

# Build offline renderer and benchmark
cargo build --release --bin delayland-render --no-default-features --locked
./target/release/delayland-render bench

# Verify rendered impulse responses against hardware WAVs
python3 tools/verify_plugin_irs.py
```

See [docs/CIRCUIT.md](docs/CIRCUIT.md) for the complete stage-by-stage circuit archaeology and [docs/ROADMAP.md](docs/ROADMAP.md) for measurement protocols.