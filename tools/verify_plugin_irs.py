#!/usr/bin/env python3
"""Compare Yoshidelay 3000's rendered impulse responses against the 4 real Roland SDE-3000
hardware impulse responses in `impulse_response/gearspace/SDE_IR_*.wav`.

Generates exact RMS dB error metrics across passband and transition bands, spot
frequency deltas, and a 4-panel comparison PNG in docs/ by default.
"""
import os
import subprocess
import sys
import tempfile
import numpy as np
from scipy.io import wavfile
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RENDER_BIN = os.path.join(REPO, "target", "release", "yoshidelay3000-render")
IR_DIR = os.path.join(REPO, "impulse_response", "gearspace")
if not os.path.isdir(IR_DIR):
    IR_DIR = os.path.dirname(IR_DIR)

CASES = [
    ("TIME x1 / FILTER OFF", "ir-x1-off", "SDE_IR_off_off.wav", (30.0, 20000.0)),
    ("TIME x1 / FILTER ON",  "ir-x1-on",  "SDE_IR_filter_off.wav", (30.0, 20000.0)),
    ("TIME x2 / FILTER OFF", "ir-x2-off", "SDE_IR_off_timex2.wav", (30.0, 12000.0)),
    ("TIME x2 / FILTER ON",  "ir-x2-on",  "SDE_IR_filter_timex2.wav", (30.0, 12000.0)),
]

def load_mono(path):
    sr, data = wavfile.read(path)
    if data.dtype == np.int16:
        x = data.astype(np.float64) / 32768.0
    elif data.dtype == np.int32:
        x = data.astype(np.float64) / 2147483648.0
    else:
        x = data.astype(np.float64)
    if x.ndim > 1:
        x = x[:, 0]
    return sr, x

def mag_db(x, sr, nfft=65536):
    # Window tightly around the main impulse so we measure clean transfer magnitude
    peak_idx = int(np.argmax(np.abs(x)))
    pre = max(0, peak_idx - 256)
    post = min(len(x), peak_idx + 8192)
    seg = x[pre:post]
    spec = np.fft.rfft(seg, n=nfft)
    freqs = np.fft.rfftfreq(nfft, 1.0 / sr)
    mag = 20.0 * np.log10(np.abs(spec) + 1e-12)
    # Normalize to 1 kHz reference (exact hardware passband reference)
    ref_idx = int(np.argmin(np.abs(freqs - 1000.0)))
    mag -= mag[ref_idx]
    return freqs, mag

def main():
    if not os.path.exists(RENDER_BIN):
        print(f"ERROR: {RENDER_BIN} not found. Build with cargo build --release --bin yoshidelay3000-render")
        sys.exit(1)

    fig, axes = plt.subplots(2, 2, figsize=(13, 8), dpi=130)
    axes = axes.flatten()

    with tempfile.TemporaryDirectory() as tmp:
        print(f"{'Mode':<24} | {'Band (Hz)':<13} | {'RMS Err':>8} | {'Max Err':>8} | {'@100Hz':>7} | {'@5kHz':>7} | {'@8.8kHz':>7} | {'@15kHz':>7}")
        print("-" * 102)
        for ax, (label, mode, hw_file, (f_lo, f_hi)) in zip(axes, CASES):
            hw_path = os.path.join(IR_DIR, hw_file)
            hw_sr, hw_x = load_mono(hw_path)

            sim_path = os.path.join(tmp, f"{mode}.wav")
            subprocess.run(
                [RENDER_BIN, sim_path, mode, "0.5", str(hw_sr)],
                check=True,
                stdout=subprocess.DEVNULL,
            )
            sim_sr, sim_x = load_mono(sim_path)
            assert sim_sr == hw_sr

            freqs, hw_db = mag_db(hw_x, hw_sr)
            _, sim_db = mag_db(sim_x, sim_sr)

            # Log-spaced grid inside [f_lo, f_hi] for perceptual & engineering RMS error
            log_f = np.geomspace(f_lo, f_hi, 400)
            hw_i = np.interp(log_f, freqs, hw_db)
            sim_i = np.interp(log_f, freqs, sim_db)
            # Only include bins where hardware is above noise floor (-55 dB)
            valid = hw_i > -55.0
            diff = sim_i[valid] - hw_i[valid]
            rms_err = float(np.sqrt(np.mean(diff ** 2)))
            max_err = float(np.max(np.abs(diff)))

            def spot(f):
                return float(np.interp(f, freqs, sim_db) - np.interp(f, freqs, hw_db))

            print(
                f"{label:<24} | {int(f_lo):>4}-{int(f_hi):<7} | {rms_err:6.2f} dB | {max_err:6.2f} dB |"
                f" {spot(100):+6.2f} | {spot(5000):+6.2f} | {spot(8800):+6.2f} | {spot(15000):+6.2f}"
            )

            ax.semilogx(freqs, hw_db, label="Hardware SDE-3000 IR", lw=1.8, color="#f2994a")
            ax.semilogx(freqs, sim_db, label="Yoshidelay 3000 DSP", lw=1.4, ls="--", color="#006c74")
            ax.set_title(f"{label}  (RMS err: {rms_err:.2f} dB)", fontsize=10.5)
            ax.set_xlim(20, hw_sr / 2)
            ax.set_ylim(-60, 6)
            ax.grid(True, which="both", alpha=0.25)
            ax.set_xlabel("Frequency (Hz)")
            ax.set_ylabel("Magnitude (dB rel. 1 kHz)")
            ax.legend(loc="lower left", fontsize=8.5)

    plt.tight_layout()
    out_png = sys.argv[1] if len(sys.argv) > 1 else os.path.join(REPO, "docs", "ir_verification.png")
    fig.savefig(out_png)
    print(f"\nSaved comparison plot to: {out_png}")

if __name__ == "__main__":
    main()
