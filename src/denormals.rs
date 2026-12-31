//! Denormal flush-to-zero (FTZ/DAZ) RAII guard and NaN/Inf sanitizers.
//!
//! Hardware-level FTZ/DAZ keeps recursive IIR filters (`Biquad`, `HeadAmp`,
//! `Lpf`, `Emphasis`) from hitting 10-100x slowdowns on subnormal tails across
//! both x86-64 (SSE MXCSR) and ARM64 (Apple Silicon / Linux FPCR).

/// RAII guard that enables Flush-To-Zero (and Denormals-Are-Zero on x86-64)
/// for the duration of a `process()` block and restores the host's control
/// register on drop.
pub struct NoDenormals {
    #[cfg(target_arch = "x86_64")]
    prev_mxcsr: u32,
    #[cfg(target_arch = "aarch64")]
    prev_fpcr: u64,
}

impl NoDenormals {
    #[inline]
    pub fn enter() -> Self {
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let mut prev_mxcsr: u32 = 0;
            core::arch::asm!(
                "stmxcsr [{}]",
                in(reg) &mut prev_mxcsr,
                options(nostack, preserves_flags)
            );
            // Bit 15 = FTZ (Flush-To-Zero), Bit 6 = DAZ (Denormals-Are-Zero)
            let next_mxcsr = prev_mxcsr | (1 << 15) | (1 << 6);
            core::arch::asm!(
                "ldmxcsr [{}]",
                in(reg) &next_mxcsr,
                options(nostack, preserves_flags)
            );
            Self { prev_mxcsr }
        }

        #[cfg(target_arch = "aarch64")]
        unsafe {
            let prev_fpcr: u64;
            core::arch::asm!("mrs {}, fpcr", out(reg) prev_fpcr, options(nomem, nostack));
            // Bit 24 = FZ (Flush-to-Zero)
            let next_fpcr = prev_fpcr | (1u64 << 24);
            core::arch::asm!("msr fpcr, {}", in(reg) next_fpcr, options(nomem, nostack));
            Self { prev_fpcr }
        }

        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            Self {}
        }
    }
}

impl Drop for NoDenormals {
    #[inline]
    fn drop(&mut self) {
        #[cfg(target_arch = "x86_64")]
        unsafe {
            core::arch::asm!(
                "ldmxcsr [{}]",
                in(reg) &self.prev_mxcsr,
                options(nostack, preserves_flags)
            );
        }

        #[cfg(target_arch = "aarch64")]
        unsafe {
            core::arch::asm!("msr fpcr, {}", in(reg) self.prev_fpcr, options(nomem, nostack));
        }
    }
}

/// Sanitize a host `f32` sample: replace NaN/Inf with `0.0` and flush subnormals.
#[inline]
#[must_use]
pub fn sanitize_f32(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < 1.0e-30 {
        0.0
    } else {
        x
    }
}

/// Sanitize an internal `f64` sample: replace NaN/Inf with `0.0` and flush subnormals.
#[inline]
#[must_use]
pub fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < 1.0e-30 {
        0.0
    } else {
        x
    }
}

/// ARM NEON-safe clamp that explicitly maps NaN/Inf to `0.0` before bounding.
#[inline]
#[must_use]
pub fn safe_clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if !x.is_finite() {
        0.0
    } else if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}
