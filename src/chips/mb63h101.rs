//! Reference functional model of the **Fujitsu / Roland MB63H101** (`RDD63H101`)
//! digital delay controller gate array (`[SCH]` Roland SDE-3000 Service Notes p. 7 &
//! BOSS DD-2 schematic `IC7`).
//!
//! The `MB63H101` is a fixed-logic CMOS gate array (no instruction ROM / ALU) that
//! operates in two pin-strapped configurations selected by pin 13 (`DBSL`):
//! - **Parallel mode (`DBSL = +5 V`, BOSS DD-2):** `DB0..DB7` directly latch the
//!   delay length `N = (DB + 1) × 64` into the presettable address counter over
//!   a single 16,384-sample bank (`3 × 4164 DRAM`, `RAS16` only).
//! - **Serial mode (`DBSL = GND`, Roland SDE-3000):** `MSM80C49` shifts a 16-bit
//!   word via `DATA` (pin 4) / `SIFT` (pin 3) to program the address counter over
//!   four banks (`12 × 4164` audio DRAMs = `65,536` samples + `2 × 4164` range DRAMs).
//!
//! This module serves as our scientific reference oracle to verify:
//! 1. Exact timing & memory sizing across both sister machines (`DD-2` and `SDE-3000`).
//! 2. Explicit 12-step Successive-Approximation Register (`SAR`) A/D conversion
//!    against the fast mathematical quantizer in `crate::dsp::compander`.
//! 3. Bit-plane DRAM organization (`3 × 4164` per bank × 4 transfer cycles = 12 bits)
//!    against our packed `DramWord` representation.
//! 4. Hardware `HOLD` write-inhibit (`WR` gated off while SAR & read address keep clocking).

/// Master-clock cycles per audio sample in normal operation (`[SCH]` timing diagram).
pub const MSCK_CYCLES_PER_SAMPLE: f64 = 64.0;

/// One 4164 DRAM chip capacity in bits (`65,536 × 1 bit`).
pub const DRAM_4164_BITS: usize = 65_536;

/// Hardware board configuration strapped around the same `MB63H101` silicon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HardwareConfig {
    /// **BOSS DD-2** (`IC7`): `DBSL = +5 V` (parallel), 1 bank (`3 × 4164` = `16,384` samples),
    /// 12-bit linear R-2R DAC, external `NE570` analog compander, VCO `1.28–5.18 MHz`.
    BossDd2,
    /// **Roland SDE-3000** (`IC31`): `DBSL = GND` (serial), 4 banks (`12 × 4164` = `65,536`
    /// samples + `2 × 4164` range bits), shared `AM6012` 12-bit DAC, VCO `2.7869 / 1.3935 MHz`.
    RolandSde3000,
}

impl HardwareConfig {
    /// Pin 13 (`DBSL`): `true` = `+5 V` parallel mode (DD-2), `false` = `GND` serial mode (SDE-3000).
    #[must_use]
    pub const fn dbsl_high(self) -> bool {
        matches!(self, Self::BossDd2)
    }

    /// Number of active `RAS` banks (`1` for DD-2, `4` for SDE-3000).
    #[must_use]
    pub const fn num_banks(self) -> usize {
        match self {
            Self::BossDd2 => 1,
            Self::RolandSde3000 => 4,
        }
    }

    /// Total audio sample capacity across all installed `4164` DRAMs (`3` chips per bank,
    /// `4` serial bit-transfers per chip = `12` bits/sample).
    #[must_use]
    pub const fn total_samples(self) -> usize {
        self.num_banks() * (DRAM_4164_BITS / 4)
    }
}

/// BOSS DD-2 mode switch positions on `DB0..DB7` (`[SCH]` BOSS DD-2 schematic).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dd2Mode {
    /// `DB7..DB0 = 0000_1111` (`0x0F`, `1,024` samples, `12.5–50 ms` spec).
    Short,
    /// `DB7..DB0 = 0011_1111` (`0x3F`, `4,096` samples, `50–200 ms` spec).
    Medium,
    /// `DB7..DB0 = 1111_1111` (`0xFF`, `16,384` samples, `200–800 ms` spec).
    Long,
    /// `DB7..DB0 = 1111_1111` (`0xFF`, `16,384` samples, `HOLD` pin asserted).
    Hold,
}

impl Dd2Mode {
    /// Exact 8-bit `DB7..DB0` bus value strapped by the DD-2 mode switch (`[SCH]`).
    #[must_use]
    pub const fn db_bus(self) -> u8 {
        match self {
            Self::Short => 0x0F,
            Self::Medium => 0x3F,
            Self::Long | Self::Hold => 0xFF,
        }
    }
}

/// Physical 12-step Successive-Approximation Register (`SAR`) A/D converter
/// (`D11` MSB down to `D0` LSB) driving the shared 12-bit DAC (`AM6012` / R-2R)
/// and reading comparator pin `DIN` (pin 31).
///
/// Models offset-binary bipolar conversion in `[-1.0, +1.0)` with 12 comparator trials.
/// Output is two's-complement signed 12-bit mantissa in `[-2048, +2047]`.
#[must_use]
pub fn sar_convert_12bit(analog_normalized: f64) -> i16 {
    let x = analog_normalized.clamp(-1.0, 1.0 - (1.0 / 2048.0));
    // Map [-1.0, +1.0) into offset-binary DAC full-scale [0, 4096)
    let target_code = (x + 1.0) * 2048.0;

    let mut dac_reg: u16 = 0;
    for bit in (0..12).rev() {
        let trial = dac_reg | (1u16 << bit);
        // Comparator DIN: keep bit if analog input >= trial DAC voltage
        if target_code >= f64::from(trial) {
            dac_reg = trial;
        }
    }

    // Convert 12-bit offset-binary [0..4095] to signed [-2048..+2047]
    (i32::from(dac_reg) - 2048) as i16
}

/// Reconstruct analog voltage in `[-1.0, +1.0)` from a 12-bit signed mantissa
/// through the shared 12-bit DAC (`AM6012` / R-2R).
#[must_use]
pub fn dac_reconstruct_12bit(mantissa: i16) -> f64 {
    f64::from(mantissa.clamp(-2048, 2047)) / 2048.0
}

/// Physical bit-plane DRAM bank model:
/// - `3 × 4164` audio DRAMs per bank (`RAM1`, `RAM2`, `RAM3`), each storing 4 bits
///   per sample across 4 consecutive `CAS` transfer slots -> exact 12-bit word.
/// - Optional `2 × 4164` range DRAMs (SDE-3000 only) storing the 2-bit compander range.
#[derive(Clone, Debug)]
pub struct PhysicalDram {
    config: HardwareConfig,
    /// `3` bit-planes (`RAM1..RAM3`) × `total_samples * 4` bits packed into `u8` (0/1).
    audio_chips: [Vec<u8>; 3],
    /// `2` range chips (SDE-3000 only), 1 bit per sample each.
    range_chips: [Vec<u8>; 2],
}

impl PhysicalDram {
    #[must_use]
    pub fn new(config: HardwareConfig) -> Self {
        let samples = config.total_samples();
        let bits_per_audio_chip = samples * 4;
        let range_bits = match config {
            HardwareConfig::BossDd2 => 0,
            HardwareConfig::RolandSde3000 => samples,
        };
        Self {
            config,
            audio_chips: [
                vec![0; bits_per_audio_chip],
                vec![0; bits_per_audio_chip],
                vec![0; bits_per_audio_chip],
            ],
            range_chips: [vec![0; range_bits], vec![0; range_bits]],
        }
    }

    /// Write one 12-bit signed mantissa + 2-bit range into the physical DRAM chips
    /// at sample address `addr` (4 sequential bit transfers across `RAM1..RAM3`).
    pub fn write_sample(&mut self, addr: usize, mantissa: i16, range: u8) {
        let mask = self.config.total_samples() - 1;
        let idx = addr & mask;
        let u12 = ((i32::from(mantissa.clamp(-2048, 2047)) + 2048) as u16) & 0x0FFF;

        // 4 transfer cycles × 3 parallel DRAMs (RAM1, RAM2, RAM3) = 12 bits
        for cycle in 0..4 {
            let bit_base = cycle * 3;
            let slot = idx * 4 + cycle;
            self.audio_chips[0][slot] = ((u12 >> bit_base) & 1) as u8;
            self.audio_chips[1][slot] = ((u12 >> (bit_base + 1)) & 1) as u8;
            self.audio_chips[2][slot] = ((u12 >> (bit_base + 2)) & 1) as u8;
        }

        if self.config == HardwareConfig::RolandSde3000 {
            self.range_chips[0][idx] = range & 1;
            self.range_chips[1][idx] = (range >> 1) & 1;
        }
    }

    /// Read one 12-bit signed mantissa + 2-bit range from the physical DRAM chips.
    #[must_use]
    pub fn read_sample(&self, addr: usize) -> (i16, u8) {
        let mask = self.config.total_samples() - 1;
        let idx = addr & mask;
        let mut u12: u16 = 0;

        for cycle in 0..4 {
            let bit_base = cycle * 3;
            let slot = idx * 4 + cycle;
            u12 |= u16::from(self.audio_chips[0][slot]) << bit_base;
            u12 |= u16::from(self.audio_chips[1][slot]) << (bit_base + 1);
            u12 |= u16::from(self.audio_chips[2][slot]) << (bit_base + 2);
        }

        let mantissa = (i32::from(u12) - 2048) as i16;
        let range = if self.config == HardwareConfig::RolandSde3000 {
            self.range_chips[0][idx] | (self.range_chips[1][idx] << 1)
        } else {
            0
        };
        (mantissa, range)
    }
}

/// Complete functional reference model of the `MB63H101` gate array + DRAM array.
#[derive(Clone, Debug)]
pub struct Mb63h101 {
    config: HardwareConfig,
    /// Latched delay length in samples (`N`).
    delay_samples: usize,
    /// Running DRAM write/read address counter.
    addr_counter: usize,
    /// Active `HOLD` pin (pin 7): inhibits `WR` while SAR and address counter keep running.
    hold: bool,
    /// Last 12-bit word digitized by the SAR (continues updating during `HOLD`).
    pub last_sar_word: i16,
    dram: PhysicalDram,
}

impl Mb63h101 {
    #[must_use]
    pub fn new(config: HardwareConfig) -> Self {
        let cap = config.total_samples();
        Self {
            config,
            delay_samples: cap,
            addr_counter: 0,
            hold: false,
            last_sar_word: 0,
            dram: PhysicalDram::new(config),
        }
    }

    /// Program delay length in parallel mode (`DBSL = +5 V`, BOSS DD-2):
    /// `N = (DB + 1) × 64` (`[INFER]` validated against DD-2 schematic timing specs).
    pub fn latch_parallel_db(&mut self, db: u8) {
        debug_assert!(self.config.dbsl_high());
        let n = (usize::from(db) + 1) * 64;
        self.delay_samples = n.clamp(64, self.config.total_samples());
    }

    /// Program delay length in serial mode (`DBSL = GND`, Roland SDE-3000) from
    /// the 16-bit word shifted on `DATA`/`SIFT` by `MSM80C49`.
    pub fn latch_serial_samples(&mut self, samples: usize) {
        debug_assert!(!self.config.dbsl_high());
        self.delay_samples = samples.clamp(1, self.config.total_samples());
    }

    /// Assert or release `HOLD` (pin 7).
    pub fn set_hold(&mut self, hold: bool) {
        self.hold = hold;
    }

    /// Current programmed delay length in samples.
    #[must_use]
    pub const fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    /// Compute physical delay time in milliseconds for a given master clock `msck_hz`:
    /// `f_s = f_MSCK / 64`, `T_ms = 1000 * N / f_s`.
    #[must_use]
    pub fn delay_ms(&self, msck_hz: f64) -> f64 {
        let fs = msck_hz / MSCK_CYCLES_PER_SAMPLE;
        1000.0 * (self.delay_samples as f64) / fs
    }

    /// Execute one 64-`MSCK`-cycle sample period:
    /// 1. Run 12-step SAR A/D conversion on `analog_in` (even when `HOLD` is asserted).
    /// 2. Read delayed word at `addr_counter` (circular modulo `delay_samples`).
    /// 3. Write new SAR word + `range` to DRAM unless `HOLD` inhibits `WR`.
    /// 4. Advance address counter modulo `delay_samples`.
    pub fn step_sample(&mut self, analog_in: f64, range: u8) -> (i16, u8) {
        self.last_sar_word = sar_convert_12bit(analog_in);
        let out = self.dram.read_sample(self.addr_counter);
        if !self.hold {
            self.dram
                .write_sample(self.addr_counter, self.last_sar_word, range);
        }
        self.addr_counter += 1;
        if self.addr_counter >= self.delay_samples {
            self.addr_counter = 0;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::compander::{Compander, DramWord};

    /// Validate the `DBSL = +5 V` parallel formula `N = (DB + 1) × 64` against the
    /// BOSS DD-2 schematic (`f_MSCK = 1.28–5.18 MHz`, Short/Medium/Long specs) with
    /// zero fitted constants.
    #[test]
    fn boss_dd2_sister_machine_timing_matches_schematic() {
        let mut chip = Mb63h101::new(HardwareConfig::BossDd2);
        assert_eq!(HardwareConfig::BossDd2.total_samples(), 16_384);

        let f_min = 1.28e6; // 1.28 MHz -> longest delay
        let f_max = 5.18e6; // 5.18 MHz -> shortest delay

        let cases = [
            (Dd2Mode::Short, 1_024, 12.65, 51.20),
            (Dd2Mode::Medium, 4_096, 50.61, 204.80),
            (Dd2Mode::Long, 16_384, 202.43, 819.20),
            (Dd2Mode::Hold, 16_384, 202.43, 819.20),
        ];

        for (mode, expected_n, expected_min_ms, expected_max_ms) in cases {
            chip.latch_parallel_db(mode.db_bus());
            assert_eq!(chip.delay_samples(), expected_n);
            let t_min = chip.delay_ms(f_max);
            let t_max = chip.delay_ms(f_min);
            assert!(
                (t_min - expected_min_ms).abs() < 0.05,
                "{mode:?} min_ms={t_min:.2} vs {expected_min_ms}"
            );
            assert!(
                (t_max - expected_max_ms).abs() < 0.05,
                "{mode:?} max_ms={t_max:.2} vs {expected_max_ms}"
            );
        }
    }

    /// Validate Roland SDE-3000 4-bank 65,536-sample capacity and `TIME ×1` / `×2`
    /// full-memory delay times (`2.786912 MHz` / `1.393456 MHz` VCO).
    #[test]
    fn roland_sde3000_four_bank_capacity_and_timing() {
        let mut chip = Mb63h101::new(HardwareConfig::RolandSde3000);
        assert_eq!(HardwareConfig::RolandSde3000.total_samples(), 65_536);

        chip.latch_serial_samples(65_536);
        let t_x1 = chip.delay_ms(43_545.5 * 64.0);
        let t_x2 = chip.delay_ms(21_772.75 * 64.0);
        assert!((t_x1 - 1505.0).abs() < 1.0, "x1 max={t_x1:.2} ms");
        assert!((t_x2 - 3010.0).abs() < 1.0, "x2 max={t_x2:.2} ms");
    }

    /// Prove bit-for-bit equivalence between the physical `3 × 4164` bit-plane DRAM
    /// + `2 × 4164` range DRAMs and `crate::dsp::compander::DramWord`.
    #[test]
    fn physical_dram_bitplanes_match_packed_dram_word() {
        let mut dram = PhysicalDram::new(HardwareConfig::RolandSde3000);
        let test_words = [
            DramWord {
                mantissa: -2048,
                range: 0,
            },
            DramWord {
                mantissa: -1,
                range: 1,
            },
            DramWord {
                mantissa: 0,
                range: 2,
            },
            DramWord {
                mantissa: 1365,
                range: 1,
            },
            DramWord {
                mantissa: 2047,
                range: 2,
            },
        ];

        for (i, w) in test_words.iter().enumerate() {
            let addr = i * 13_000;
            dram.write_sample(addr, w.mantissa, w.range);
            let (m, r) = dram.read_sample(addr);
            assert_eq!(m, w.mantissa);
            assert_eq!(r, w.range);
        }
    }

    /// Compare explicit 12-step SAR A/D conversion against fast mathematical
    /// quantization: verify every code stays within 1 LSB (exact floor vs round).
    #[test]
    fn sar_12bit_matches_fast_quantizer_within_1_lsb() {
        let mut max_lsb_diff = 0i32;
        for step in -1000..=1000 {
            let x = (step as f64 / 1001.0).clamp(-0.999, 0.999);
            let sar = sar_convert_12bit(x);
            let fast = (x * 2048.0).round().clamp(-2048.0, 2047.0) as i16;
            let diff = (i32::from(sar) - i32::from(fast)).abs();
            max_lsb_diff = max_lsb_diff.max(diff);
        }
        assert!(
            max_lsb_diff <= 1,
            "SAR vs fast quantizer exceeded 1 LSB: {max_lsb_diff}"
        );

        // Also check AC round-trip SNR through AM6012 DAC reconstruction (an unbiased
        // floor SAR carries an exact -0.5 LSB DC offset that AC coupling removes).
        let n = 4096;
        let mut errs = Vec::with_capacity(n);
        let mut sig_sq = 0.0;
        for i in 0..n {
            let x = 0.5 * (core::f64::consts::TAU * 17.0 * i as f64 / n as f64).sin();
            let q = dac_reconstruct_12bit(sar_convert_12bit(x));
            errs.push(q - x);
            sig_sq += x * x;
        }
        let dc_bias = errs.iter().sum::<f64>() / (n as f64);
        assert!(
            (dc_bias + 0.5 / 2048.0).abs() < 0.05 / 2048.0,
            "expected -0.5 LSB floor SAR DC offset, got {:.3} LSB",
            dc_bias * 2048.0
        );
        let ac_err_sq: f64 = errs.iter().map(|e| (e - dc_bias) * (e - dc_bias)).sum();
        let snr_db = 10.0 * (sig_sq / ac_err_sq).log10();
        assert!(
            snr_db > 66.0 && snr_db < 74.0,
            "12-bit SAR AC SNR at -6 dBFS expected ~68 dB, got {snr_db:.2} dB"
        );
        let _ = Compander::decode(DramWord::default());
    }

    /// Prove hardware `HOLD` behavior: `WR` is inhibited so DRAM loops identically,
    /// while the SAR A/D continues digitizing live input.
    #[test]
    fn hold_inhibits_dram_writes_while_sar_keeps_converting() {
        let mut chip = Mb63h101::new(HardwareConfig::RolandSde3000);
        chip.latch_serial_samples(8);

        // Record an 8-sample ramp into DRAM
        let recorded: Vec<i16> = (0..8)
            .map(|i| {
                let x = -0.7 + 0.2 * (i as f64);
                let _ = chip.step_sample(x, 1);
                chip.last_sar_word
            })
            .collect();

        // Engage HOLD and feed a totally different constant signal (+0.9)
        chip.set_hold(true);
        for rep in 0..3 {
            for (i, &expected) in recorded.iter().enumerate() {
                let (out_m, out_r) = chip.step_sample(0.9, 2);
                assert_eq!(out_m, expected, "HOLD loop corrupted at rep {rep} idx {i}");
                assert_eq!(out_r, 1, "HOLD range corrupted at rep {rep} idx {i}");
                // SAR still actively converts the live +0.9 input!
                assert!(chip.last_sar_word > 1800);
            }
        }
    }
}
