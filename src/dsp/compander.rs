//! Roland SDE-3000 12+2-Bit Floating-Point Companding PCM (`IC2/3`, `IC6/7`,
//! `IC10 HI-303`, `AM6012`).
//!
//! Reference: Service Notes (Feb 5, 1984), pp. 21 & 25 (`[SCH]`):
//! - Full-scale at `TP-1` = `±9.5 V` (`x = ±1.0`).
//! - Peak Hold (`IC2/3`): fast attack, exponential release `tau = 10 ms` (`C=10nF`, `R=1MΩ`).
//! - Window Comparators (`IC6/7 TDB0119`):
//!   - Threshold Hi: `±1.9914 V` -> Range 0 (`0 dB`, scale `1.00000`)
//!   - Threshold Lo: `±0.5460 V` -> Range 1 (`-11.73 dB`, scale `0.25926`)
//!   - Below `±0.5460 V`         -> Range 2 (`-22.61 dB`, scale `0.07407`)
//! - 12-bit SAR A/D & D/A (`AM6012`): 12-bit signed mantissa `[-2048..2047]`
//!   stored alongside its 2-bit range exponent in the 65,536-sample DRAM,
//!   yielding `15.75`-bit effective resolution (`96.6 dB` unweighted / `100 dB` IHF-A).

use crate::denormals::safe_clamp_f64;

/// Full-scale peak voltage at `TP-1` (`[SCH]`).
pub const TP1_FULL_SCALE_V: f64 = 9.5;

/// Comparator thresholds in Volts (`[SCH] IC6/7 TDB0119`).
pub const THRESH_HI_V: f64 = 1.9914;
pub const THRESH_LO_V: f64 = 0.5460;

/// Exact `IC10 HI-303` resistor-network gain scales (`[SCH]`).
pub const RANGE_SCALES: [f64; 3] = [1.00000, 0.25926, 0.07407];

/// Hardware ablation flag: enable 12+2-bit companding quantization (false = bypass float).
pub const ENABLE_COMPANDING_PCM: bool = true;

/// Hardware ablation flag: subtle `AM6012` MSB differential nonlinearity (~0.18 LSB)
/// and microscopic `IC10` resistor trim tolerance (~0.025%).
pub const ENABLE_CONVERTER_NONLINEARITY: bool = true;

/// One sample word in the SDE-3000's 65,536-sample DRAM (`12-bit mantissa + 2-bit range`).
#[derive(Clone, Copy, Debug, Default)]
pub struct DramWord {
    pub mantissa: i16,
    pub range: u8,
}

#[derive(Clone, Debug)]
pub struct Compander {
    peak_env_v: f64,
    last_range: u8,
    release_coeff: f64,
    attack_coeff: f64,
    cached_vco_sr: f64,
}

impl Default for Compander {
    fn default() -> Self {
        Self::new(43_545.51)
    }
}

impl Compander {
    #[must_use]
    pub fn new(vco_sr: f64) -> Self {
        let mut s = Self {
            peak_env_v: 0.0,
            last_range: 2,
            release_coeff: 0.9977,
            attack_coeff: 0.,
            cached_vco_sr: 0.0,
        };
        s.update_vco_sr(vco_sr);
        s
    }

    pub fn reset(&mut self, vco_sr: f64) {
        self.peak_env_v = 0.0;
        self.last_range = 2;
        self.cached_vco_sr = 0.0;
        self.update_vco_sr(vco_sr);
    }

    #[inline]
    pub fn update_vco_sr(&mut self, vco_sr: f64) {
        if (vco_sr - self.cached_vco_sr).abs() > 10.0 {
            self.cached_vco_sr = vco_sr.max(1000.0);
            // Peak Hold release: C = 10 nF, R = 1 MOhm -> tau = 10 ms.
            // Estimated 8 us charge time. The overload guard below still
            // promotes the range within the current strobe on hard attacks.
            self.attack_coeff = (-1.0 / (8e-6 * self.cached_vco_sr)).exp();
            self.release_coeff = (-1.0 / (0.010 * self.cached_vco_sr)).exp();
        }
    }

    /// Current active compander range (`0` = 0 dB, `1` = -11.73 dB, `2` = -22.61 dB).
    #[inline]
    #[must_use]
    pub fn current_range(&self) -> u8 {
        self.last_range
    }

    /// Encode one continuous analog sample (where `±1.0` = `±9.5 V` at `TP-1`)
    /// into a 12+2-bit `DramWord`. Called at the exact VCO clock strobe rate.
    #[inline]
    pub fn encode(&mut self, x: f64) -> DramWord {
        let x = safe_clamp_f64(x, -1.5, 1.5);
        let v_abs = (x * TP1_FULL_SCALE_V).abs();

        // Charge toward a rising peak and discharge through the slower RC.
        self.peak_env_v = if v_abs > self.peak_env_v {
            v_abs + self.attack_coeff * (self.peak_env_v - v_abs)
        } else {
            v_abs.max(self.peak_env_v * self.release_coeff)
        };
        if self.peak_env_v < 1.0e-12 {
            self.peak_env_v = 0.0;
        }

        // IC6/7 TDB0119 window comparators with subtle ~2% hysteresis
        let range = match self.last_range {
            0 => {
                if self.peak_env_v < THRESH_HI_V * 0.98 {
                    if self.peak_env_v < THRESH_LO_V * 0.98 {
                        2
                    } else {
                        1
                    }
                } else {
                    0
                }
            }
            1 => {
                if self.peak_env_v > THRESH_HI_V {
                    0
                } else if self.peak_env_v < THRESH_LO_V * 0.98 {
                    2
                } else {
                    1
                }
            }
            _ => {
                if self.peak_env_v > THRESH_HI_V {
                    0
                } else if self.peak_env_v > THRESH_LO_V {
                    1
                } else {
                    2
                }
            }
        };
        // Safety override: if the instantaneous sample would clip the chosen
        // range, immediately promote to a wider range (as the real fast attack
        // diode does before SAR conversion).
        let range = if v_abs > TP1_FULL_SCALE_V * RANGE_SCALES[1] * 0.98 {
            0
        } else if v_abs > TP1_FULL_SCALE_V * RANGE_SCALES[2] * 0.98 && range == 2 {
            1
        } else {
            range
        };
        self.last_range = range;

        let scale = RANGE_SCALES[usize::from(range)];
        let normalized = (x / scale).clamp(-1.0, 1.0 - (1.0 / 2048.0));

        // 12-bit signed SAR quantization (AM6012)
        #[allow(clippy::cast_possible_truncation)]
        let mantissa = (normalized * 2048.0).round().clamp(-2048.0, 2047.0) as i16;

        DramWord { mantissa, range }
    }

    /// Decode a 12+2-bit `DramWord` back through the `AM6012` D/A + `IC10 HI-303`
    /// range attenuator.
    #[inline]
    #[must_use]
    pub fn decode(word: DramWord) -> f64 {
        let r = usize::from(word.range.min(2));
        let mut norm = f64::from(word.mantissa) / 2048.0;

        if ENABLE_CONVERTER_NONLINEARITY {
            // Subtle AM6012 R-2R MSB carry step (~0.18 LSB) for non-zero codes
            // (exact 0 stays 0.0 so digital silence has zero DC offset)
            // plus ~0.025% resistor network tolerance on ranges 1 & 2.
            const MSB_STEP: f64 = 0.18 / 2048.0;
            if word.mantissa > 0 {
                norm += MSB_STEP * 0.5;
            } else if word.mantissa < 0 {
                norm -= MSB_STEP * 0.5;
            }
            const TRIM: [f64; 3] = [1.0, 1.00025, 0.99975];
            return norm * RANGE_SCALES[r] * TRIM[r];
        }

        norm * RANGE_SCALES[r]
    }
}

#[test]
fn overload_promotes_immediately_and_release_follows_wall_time() {
    for sr in [21772., 43545., 65318.] {
        let mut adc = Compander::new(sr);
        assert_eq!(adc.encode(0.8).range, 0);
        assert!(adc.peak_env_v < 0.8 * TP1_FULL_SCALE_V);
        let peak = adc.peak_env_v;
        for _ in 0..(sr * 0.01).round() as usize {
            adc.encode(0.);
        }
        assert!((adc.peak_env_v / peak - (-1_f64).exp()).abs() < 0.001);
        for _ in 0..(sr * 0.04) as usize {
            adc.encode(0.);
        }
        assert_eq!(adc.current_range(), 2);
    }
}
