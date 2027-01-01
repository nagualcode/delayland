//! Double-precision Transposed Direct Form II (TDF-II) biquad and 1st-order
//! filter primitives with exact s-plane bilinear discretization.

use core::f64::consts::PI;

use crate::denormals::sanitize_f64;

/// A single `f64` TDF-II second-order section (also handles first-order when
/// `b2 = 0, a2 = 0`).
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Default for Biquad {
    fn default() -> Self {
        Self::bypass()
    }
}

impl Biquad {
    /// Identity (unity passthrough) section.
    #[must_use]
    pub const fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Clear delay states to zero.
    #[inline]
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Copy coefficients from another biquad while preserving internal state.
    #[inline]
    pub fn set_coeffs_from(&mut self, other: &Self) {
        self.b0 = other.b0;
        self.b1 = other.b1;
        self.b2 = other.b2;
        self.a1 = other.a1;
        self.a2 = other.a2;
    }

    /// Process a single `f64` sample in TDF-II with NaN/denormal guard.
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        let z1 = self.b1 * x - self.a1 * y + self.z2;
        let z2 = self.b2 * x - self.a2 * y;
        self.z1 = sanitize_f64(z1);
        self.z2 = sanitize_f64(z2);
        sanitize_f64(y)
    }

    /// Exact bilinear transform of an analog 1st-order shelf / pole-zero section:
    ///
    /// `H(s) = dc_gain * (1 + s / wz) / (1 + s / wp)`
    ///
    /// When `fz <= 0.0` (no finite zero, pure 1-pole low-pass), `1/wz = 0`.
    /// When `fp <= 0.0` (no finite pole), `1/wp = 0`.
    #[must_use]
    pub fn from_analog_1st_pole_zero(
        sr: f64,
        fz_hz: f64,
        fp_hz: f64,
        dc_gain: f64,
        prewarp: bool,
    ) -> Self {
        let fs = sr.max(1000.0);
        let k = 2.0 * fs;
        let warp = |f: f64| -> f64 {
            if f <= 0.0 {
                0.0
            } else if prewarp {
                let f_clamped = f.min(fs * 0.48);
                k * (PI * f_clamped / fs).tan()
            } else {
                2.0 * PI * f
            }
        };

        let inv_wz = if fz_hz > 0.0 { 1.0 / warp(fz_hz) } else { 0.0 };
        let inv_wp = if fp_hz > 0.0 { 1.0 / warp(fp_hz) } else { 0.0 };

        // H(z) = dc_gain * [(1 + k*inv_wz) + (1 - k*inv_wz) z^-1] / [(1 + k*inv_wp) + (1 - k*inv_wp) z^-1]
        let a0 = 1.0 + k * inv_wp;
        let a1 = (1.0 - k * inv_wp) / a0;
        let b0 = dc_gain * (1.0 + k * inv_wz) / a0;
        let b1 = dc_gain * (1.0 - k * inv_wz) / a0;

        Self {
            b0,
            b1,
            b2: 0.0,
            a1,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Exact bilinear transform of a 1st-order analog high-pass filter:
    ///
    /// `H(s) = s / (s + wc)`
    #[must_use]
    pub fn from_analog_1st_hpf(sr: f64, fc_hz: f64) -> Self {
        let fs = sr.max(1000.0);
        let fc = fc_hz.clamp(0.5, fs * 0.48);
        let k = 2.0 * fs;
        let wc = k * (PI * fc / fs).tan();
        let a0 = k + wc;
        Self {
            b0: k / a0,
            b1: -k / a0,
            b2: 0.0,
            a1: (wc - k) / a0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Exact bilinear transform of an analog 1st-order real pole at `s = sigma`
    /// (`sigma < 0` in rad/s), normalized to unity gain at DC:
    ///
    /// `H(s) = (-sigma) / (s - sigma)`
    #[must_use]
    pub fn from_real_pole_lp(sr: f64, sigma_rad_s: f64, prewarp_hz: Option<f64>) -> Self {
        let fs = sr.max(1000.0);
        let k = match prewarp_hz {
            Some(f0) if f0 > 1.0 && f0 < fs * 0.48 => {
                let w0 = 2.0 * PI * f0;
                w0 / (PI * f0 / fs).tan()
            }
            _ => 2.0 * fs,
        };
        let p = (-sigma_rad_s).max(1.0);
        let a0 = k + p;
        Self {
            b0: p / a0,
            b1: p / a0,
            b2: 0.0,
            a1: (p - k) / a0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Exact bilinear transform of a conjugate complex pole pair
    /// `s = sigma ± j * omega` (`sigma < 0`, `omega > 0`, in rad/s),
    /// normalized to unity DC gain:
    ///
    /// `H(s) = w0^2 / (s^2 - 2*sigma*s + w0^2)` where `w0^2 = sigma^2 + omega^2`.
    #[must_use]
    pub fn from_complex_pole_pair_lp(
        sr: f64,
        sigma_rad_s: f64,
        omega_rad_s: f64,
        prewarp_hz: Option<f64>,
    ) -> Self {
        let fs = sr.max(1000.0);
        let k = match prewarp_hz {
            Some(f0) if f0 > 1.0 && f0 < fs * 0.48 => {
                let w0 = 2.0 * PI * f0;
                w0 / (PI * f0 / fs).tan()
            }
            _ => 2.0 * fs,
        };
        let w0_sq = sigma_rad_s * sigma_rad_s + omega_rad_s * omega_rad_s;
        let two_zeta_w0 = (-2.0 * sigma_rad_s).max(1.0e-6);

        let k2 = k * k;
        let a0 = k2 + two_zeta_w0 * k + w0_sq;
        let a1 = (2.0 * w0_sq - 2.0 * k2) / a0;
        let a2 = (k2 - two_zeta_w0 * k + w0_sq) / a0;
        let b0 = w0_sq / a0;

        Self {
            b0,
            b1: 2.0 * b0,
            b2: b0,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Matched-Z transform of an analog 1st-order real pole `s = sigma` (`sigma < 0`)
    /// with optional real zero `(1 + zero_coeff * z^-1)`, normalized to unity DC gain.
    ///
    /// Eliminates bilinear Nyquist-zero cramping near 15–20 kHz at 2× oversampling.
    #[must_use]
    pub fn from_matched_z_real_pole(sr: f64, sigma_rad_s: f64, zero_coeff: f64) -> Self {
        let fs = sr.max(1000.0);
        let r = (sigma_rad_s / fs).exp().clamp(0.0, 0.999999);
        let dc_num = (1.0 - r) / (1.0 + zero_coeff);
        Self {
            b0: dc_num,
            b1: dc_num * zero_coeff,
            b2: 0.0,
            a1: -r,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Matched-Z transform of a conjugate complex pole pair `s = sigma ± j*omega`
    /// (`sigma < 0`, `omega > 0`) with optional single real zero `(1 + zero_coeff * z^-1)`
    /// (zero_coeff = 0.0 for all-pole, 1.0 for one Nyquist zero), normalized to unity DC gain.
    #[must_use]
    pub fn from_matched_z_complex_pair(
        sr: f64,
        sigma_rad_s: f64,
        omega_rad_s: f64,
        zero_coeff: f64,
    ) -> Self {
        let fs = sr.max(1000.0);
        let r = (sigma_rad_s / fs).exp().clamp(0.0, 0.999999);
        let theta = (omega_rad_s / fs).clamp(0.0, PI * 0.98);
        let a1 = -2.0 * r * theta.cos();
        let a2 = r * r;
        let dc_den = 1.0 + a1 + a2;
        let dc_num = dc_den / (1.0 + zero_coeff);
        Self {
            b0: dc_num,
            b1: dc_num * zero_coeff,
            b2: 0.0,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Matched-Z transform of a conjugate complex pole pair `s = sigma ± j*omega`
    /// (`sigma < 0`, `omega > 0`) with a conjugate pair of `jω`-axis transmission
    /// zeros `s = ±j*omega_zero` (for Cauer/elliptic LC ladder sections), normalized
    /// to unity DC gain.
    #[must_use]
    pub fn from_matched_z_pole_zero_pair(
        sr: f64,
        sigma_rad_s: f64,
        omega_rad_s: f64,
        omega_zero_rad_s: f64,
    ) -> Self {
        let fs = sr.max(1000.0);
        let r = (sigma_rad_s / fs).exp().clamp(0.0, 0.999999);
        let theta_p = (omega_rad_s / fs).clamp(0.0, PI * 0.98);
        let a1 = -2.0 * r * theta_p.cos();
        let a2 = r * r;
        let dc_den = 1.0 + a1 + a2;

        // If the transmission zero lies above Nyquist, clamp it smoothly to Nyquist
        // (1 + z^-1)^2 so the discrete section stays strictly passive and monotonic.
        let theta_z = (omega_zero_rad_s / fs).clamp(0.01, PI);
        let c_z = theta_z.cos();
        let dc_zero = (2.0 - 2.0 * c_z).max(1.0e-9);
        let g = dc_den / dc_zero;

        Self {
            b0: g,
            b1: -2.0 * g * c_z,
            b2: g,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// RBJ audio-EQ peaking filter (matching `VR4`/`VR5` aperture peaking).
    #[must_use]
    pub fn peaking_eq(sr: f64, fc_hz: f64, q: f64, gain_db: f64) -> Self {
        if gain_db.abs() < 1.0e-5 {
            return Self::bypass();
        }
        let fs = sr.max(1000.0);
        let fc = fc_hz.clamp(10.0, fs * 0.48);
        let q = q.max(0.05);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * fc / fs;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);

        let a0 = 1.0 + alpha / a;
        let b0 = (1.0 + alpha * a) / a0;
        let b1 = (-2.0 * cos_w0) / a0;
        let b2 = (1.0 - alpha * a) / a0;
        let a1 = (-2.0 * cos_w0) / a0;
        let a2 = (1.0 - alpha / a) / a0;

        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }
}
