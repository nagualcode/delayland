//! Reference hardware chip models for archaeological verification.
//!
//! These modules model the original discrete/gate-array silicon from schematics
//! (`[SCH]`) and sister machines so we can prove bit-level equivalence against
//! the real-time optimized DSP in `crate::dsp`.

pub mod mb63h101;
