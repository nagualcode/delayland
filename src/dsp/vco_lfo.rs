//! Modulation LFO (`IC47 BA662A`), Depth VCA (`IC48`), 4-Diode CV Linearizer
//! (`IC49` + `D38–D41`), and `KV1226` Varicap VCO (`MSCK`).
//!
//! Reference: Roland SDE-3000 Service Notes (Feb 5, 1984), pp. 18, 22, 26 (`[SCH][MAN]`):
//! - Nominal VCO master clock: `MSCK = 2.786912 MHz` (factory calibrated to
//!   `3010 ms` in `TIME ×2` across 65,536 DRAM samples):
//!   - `TIME ×1` (`64 MSCK/sample`):  `f_s1 = 43,545.51 Hz` (max `1,505.0 ms`)
//!   - `TIME ×2` (`128 MSCK/sample`): `f_s2 = 21,772.76 Hz` (max `3,010.0 ms`)
//! - Rear `TIME ×1.0–×1.5` (`VR8`): slows VCO down to `1.858 MHz`
//!   (`f_s1 = 29,030.3 Hz`, `f_s2 = 14,515.2 Hz`, max `4,515 ms` -> real VSR aliasing!).
//! - LFO (`IC47 BA662A`): triangle with calibrated RATE law `0.05 Hz .. 10.0 Hz` (`RATE 0..99`).
//! - **Unipolar Modulation (`IC49A`):** `0 V to -6 V` (`DEPTH 0..99`), sweeping the
//!   VCO **upward only** (`1.0x .. 1.5x` clock frequency), which shortens delay time
//!   from `100%` down to `66.7%` (at `DEPTH = 99`).
//! - **Dual Stereo `INV CV`:** Channel B receives the inverted LFO triangle (`1 - u`),
//!   recreating the iconic studio / EVH rack trick of cabling Unit A `INV OUT` into
//!   Unit B `CV IN` for lush stereo seesaw chorus/widening!

/// Nominal factory-calibrated `TIME ×1` sampling frequency (`[SCH][MAN]` 3010 ms in ×2).
pub const NOMINAL_FS_X1: f64 = 65_536.0 / 1.505; // 43,545.51495 Hz

/// Nominal factory-calibrated `TIME ×2` sampling frequency (`[SCH][MAN]`).
pub const NOMINAL_FS_X2: f64 = 65_536.0 / 3.010; // 21,772.75748 Hz

/// Hardware ablation flag: enable measured clock curvature and ultra-slow analog LC VCO thermal wander.
pub const ENABLE_VCO_ANALOG_NONLINEARITY: bool = true;

#[derive(Clone, Debug)]
pub struct VcoLfo {
    /// Triangle oscillator phase in `[0.0, 1.0)`.
    lfo_phase: f64,
    /// Ultra-slow analog LC VCO thermal drift phase (`~0.07 Hz`).
    drift_phase: f64,
    wander_phase: f64,
    wander_from: f64,
    wander_to: f64,
    seed: u32,
    /// Smoothed effective clock multiplier to guarantee zero-click `MOD` / `VR8` changes.
    smoothed_mod_cv: f64,
    smoothed_expand: f64,
    cv_alpha: f64,
    cv_sr: f64,
    /// Cached LFO frequency to avoid per-sample `powf`.
    cached_rate: f64,
    cached_lfo_hz: f64,
}

impl Default for VcoLfo {
    fn default() -> Self {
        Self::new(96_000.0, 0.0)
    }
}

impl VcoLfo {
    #[must_use]
    pub fn new(internal_sr: f64, initial_drift_phase: f64) -> Self {
        let mut s = Self {
            lfo_phase: 0.0,
            drift_phase: initial_drift_phase,
            wander_phase: 0.,
            wander_from: 0.,
            wander_to: 0.,
            seed: 1,
            smoothed_mod_cv: 0.0,
            smoothed_expand: 1.0,
            cv_alpha: 0.002,
            cv_sr: internal_sr,
            cached_rate: -1.0,
            cached_lfo_hz: 0.05,
        };
        s.reset(internal_sr, initial_drift_phase);
        s
    }

    pub fn reset(&mut self, internal_sr: f64, initial_drift_phase: f64) {
        self.lfo_phase = 0.0;
        self.drift_phase = initial_drift_phase;
        self.wander_phase = 0.;
        self.wander_from = 0.;
        self.wander_to = 0.;
        self.seed = 0x31415926 ^ (initial_drift_phase * 1e6) as u32;
        self.smoothed_mod_cv = 0.0;
        self.smoothed_expand = 1.0;
        self.cached_rate = -1.0;
        // ~4 ms smoothing on CV rail (matches RC de-click around IC48/IC49)
        self.cv_sr = internal_sr;
        self.cv_alpha = 1.0 - (-1.0 / (0.004 * internal_sr.max(1000.0))).exp();
    }

    /// Log interpolation between RATE lamp periods in the two SDE-3000 clips.
    /// The low end differs between units. Retain the manual endpoints.
    /// Called only when the panel value changes.
    #[inline]
    #[must_use]
    pub fn rate_to_hz(rate: f64) -> f64 {
        const POINTS: [(f64, f64); 9] = [
            (0.0, 0.05),
            (9.0, 1.0 / 17.1),
            (12.0, 1.0 / 13.3),
            (16.0, 1.0 / 10.3),
            (22.0, 1.0 / 8.26),
            (38.0, 1.0 / 3.17),
            (45.0, 1.0 / 2.11),
            (87.0, 4.87),
            (99.0, 10.0),
        ];
        let r = rate.clamp(0.0, 99.0);
        let mut prev = POINTS[0];
        for &(key, hz) in &POINTS[1..] {
            if r <= key {
                return prev.1 * (hz / prev.1).powf((r - prev.0) / (key - prev.0));
            }
            prev = (key, hz);
        }
        prev.1
    }

    /// Unipolar triangle LFO value in `[0.0, 1.0]` for current phase.
    #[inline]
    #[must_use]
    pub fn triangle_unipolar(&self) -> f64 {
        if self.lfo_phase < 0.5 {
            self.lfo_phase * 2.0
        } else {
            (1.0 - self.lfo_phase) * 2.0
        }
    }

    /// Advance LFO and compute the instantaneous VCO sample rate (in Hz) for one
    /// internal oversampled tick.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        rate: f64,
        depth: f64,
        mod_on: bool,
        invert_cv: bool,
        time_x2: bool,
        time_expand: f64,
        internal_sr: f64,
    ) -> (f64, f64) {
        let sr = internal_sr.max(1000.0);
        // Idle runs at host rate. Preserve the RC time when resuming 2x.
        if sr != self.cv_sr {
            self.cv_sr = sr;
            self.cv_alpha = 1.0 - (-1.0 / (0.004 * sr)).exp();
        }
        if (rate - self.cached_rate).abs() > 1.0e-5 {
            self.cached_rate = rate;
            self.cached_lfo_hz = Self::rate_to_hz(rate);
        }
        let inv_sr = 1.0 / sr;
        self.lfo_phase += self.cached_lfo_hz * inv_sr;
        if self.lfo_phase >= 1.0 {
            self.lfo_phase -= 1.0;
        }

        // Ultra-slow analog LC tank thermal drift (~0.067 Hz, ±0.01%)
        self.drift_phase += 0.067 * inv_sr;
        if self.drift_phase >= 1.0 {
            self.drift_phase -= 1.0;
        }

        let raw_tri = self.triangle_unipolar();
        let tri = if invert_cv { 1.0 - raw_tri } else { raw_tri };

        // Linear depth law (`[SCH p. 12]` IC48 BA662A + RM-8):
        // DEPTH = 50 -> 0..-3 V, DEPTH = 99 -> 0..-6 V (1.50x VCO).
        let d_norm = depth.clamp(0.0, 99.0) * (1.0 / 99.0);

        let target_cv = if mod_on { d_norm * tri } else { 0.0 };
        self.smoothed_mod_cv += self.cv_alpha * (target_cv - self.smoothed_mod_cv);

        let target_expand = time_expand.clamp(1.0, 1.5);
        self.smoothed_expand += self.cv_alpha * (target_expand - self.smoothed_expand);

        // 4-diode piecewise linearizer (D38-D41) + KV1226 hyperabrupt varicap:
        // Unipolar 0..1 CV sweeps VCO UPWARD from 1.0x to 1.5x (shortening delay
        // from 100% down to 66.7%!).
        let cv = self.smoothed_mod_cv;
        let vco_mod_ratio = if ENABLE_VCO_ANALOG_NONLINEARITY {
            // Fit to echo lag vs. triangle phase at TIME 120, RATE 12.
            // Normalize the excursion to 1/3 at full CV (service limit).
            const CURVATURE: f64 = 0.17;
            let shortened = cv * (1.0 + CURVATURE) / (3.0 * (1.0 + CURVATURE * cv));
            // Fast parabolic sine approximation on drift_phase in [0, 1) (zero trig calls!)
            let dp = self.drift_phase;
            let drift_wave = if dp < 0.5 {
                let u = dp * 2.0;
                4.0 * u * (1.0 - u)
            } else {
                let u = (dp - 0.5) * 2.0;
                -4.0 * u * (1.0 - u)
            };
            // Smooth deterministic clock wander at 3.7 control points/s.
            // Each rack has its own seed. Keep total deviation below 100 ppm.
            self.wander_phase += 3.7 * inv_sr;
            if self.wander_phase >= 1. {
                self.wander_phase -= 1.;
                self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                self.wander_from = self.wander_to;
                self.wander_to = f64::from(self.seed) * (2. / f64::from(u32::MAX)) - 1.;
            }
            let t = self.wander_phase;
            let wander =
                self.wander_from + (self.wander_to - self.wander_from) * t * t * (3. - 2. * t);
            let drift = 1.0 + 0.00008 * drift_wave + 0.00002 * wander;
            drift / (1.0 - shortened)
        } else {
            1.0 + 0.5 * cv
        };

        let base_fs = if time_x2 {
            NOMINAL_FS_X2
        } else {
            NOMINAL_FS_X1
        };
        let vco_fs = (base_fs / self.smoothed_expand) * vco_mod_ratio;

        // LED pulse tracks the primary (non-inverted) LFO triangle
        (vco_fs, raw_tri)
    }

    /// The RATE lamp is driven by the oscillator square wave, even with MOD off.
    pub fn lamp_on(&self) -> bool {
        self.lfo_phase < 0.5
    }

    /// Synchronize LFO phase from another unit (used in `Dual Stereo (INV CV)`
    /// so Unit A and Unit B stay phase-locked at exact 180° opposition, just like
    /// hardwiring `INV OUT -> CV IN`).
    #[inline]
    pub fn sync_phase_from(&mut self, other: &Self) {
        self.lfo_phase = other.lfo_phase;
    }
}
