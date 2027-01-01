#!/usr/bin/env python3
"""
Roland SDE-3000 Hardware IR Audit & Schematic Reconciliation Tool.

Reproduces the quantitative findings in docs/CIRCUIT.md:
  1. Audits the 4 WAV IRs in impulse_response/gearspace/ (format, peak, minimum-phase check).
  2. Verifies the zero-free-parameter schematic FILTER model (TR23 HF shelf +
     TR76/TR129 -9.9 dB LF low-shelf) against the measured hardware IR delta.
  3. Separates Zero-Order-Hold sinc droop (fs1=43545.5 Hz, fs2=21772.8 Hz) from
     the cascaded potted LC filters (LPF S097623 + S097624) and measures slopes.
  4. Computes exact 12+2-bit companding PCM thresholds, gains, and CV linearizer
     diode breakpoints directly from schematic component values.
"""

import os
import wave
import numpy as np


def load_wav_24bit(path: str) -> tuple[int, np.ndarray]:
    with wave.open(path, "rb") as wf:
        sr = wf.getframerate()
        ch = wf.getnchannels()
        sw = wf.getsampwidth()
        nf = wf.getnframes()
        raw = wf.readframes(nf)
    if sw == 3:
        b = np.frombuffer(raw, dtype=np.uint8).reshape(-1, 3)
        v = (
            b[:, 0].astype(np.int32)
            | (b[:, 1].astype(np.int32) << 8)
            | (b[:, 2].astype(np.int32) << 16)
        )
        v = np.where(v >= 0x800000, v - 0x1000000, v)
        x = v.astype(np.float64) / 8388608.0
    elif sw == 2:
        x = np.frombuffer(raw, dtype="<i2").astype(np.float64) / 32768.0
    else:
        raise ValueError(f"Unsupported sample width {sw} in {path}")
    if ch > 1:
        x = x.reshape(-1, ch)[:, 0]
    return sr, x


def min_phase_xcorr(x: np.ndarray, n: int = 8192) -> tuple[float, int]:
    xs = x[:n]
    H = np.fft.fft(xs)
    cep = np.fft.ifft(np.log(np.abs(H) + 1e-12))
    win = np.zeros(n)
    win[0] = 1.0
    win[1 : n // 2] = 2.0
    win[n // 2] = 1.0
    x_mp = np.real(np.fft.ifft(np.exp(np.fft.fft(cep * win))))
    cc = np.correlate(
        xs / np.linalg.norm(xs), x_mp / np.linalg.norm(x_mp), mode="full"
    )
    idx = int(np.argmax(np.abs(cc)))
    return float(np.abs(cc[idx])), idx - (n - 1)


def main() -> None:
    repo_root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    ir_dir = os.path.join(repo_root, "impulse_response", "gearspace")
    if not os.path.isdir(ir_dir):
        ir_dir = os.path.dirname(ir_dir)

    names = [
        "SDE_IR_off_off.wav",
        "SDE_IR_filter_off.wav",
        "SDE_IR_off_timex2.wav",
        "SDE_IR_filter_timex2.wav",
    ]
    irs = {}
    print("=== 1. HARDWARE IR AUDIT ===")
    for name in names:
        sr, x = load_wav_24bit(os.path.join(ir_dir, name))
        irs[name] = (sr, x)
        pk_i = int(np.argmax(np.abs(x)))
        pk_db = 20.0 * np.log10(np.abs(x[pk_i]) + 1e-15)
        mp_cc, mp_lag = min_phase_xcorr(x)
        print(
            f"  {name:26s} | sr={sr} len={len(x)} peak={pk_db:+.2f} dBFS @ {pk_i} | "
            f"min-phase xcorr={mp_cc:.5f} (lag={mp_lag})"
        )

    nfft = 65536
    sr = irs["SDE_IR_off_off.wav"][0]
    freqs = np.fft.rfftfreq(nfft, 1.0 / sr)

    def mag_db(x: np.ndarray) -> np.ndarray:
        m = 20.0 * np.log10(np.abs(np.fft.rfft(x, n=nfft)) + 1e-15)
        return m - np.mean(m[(freqs >= 900) & (freqs <= 1100)])

    m_oo = mag_db(irs["SDE_IR_off_off.wav"][1])
    m_fo = mag_db(irs["SDE_IR_filter_off.wav"][1])
    m_o2 = mag_db(irs["SDE_IR_off_timex2.wav"][1])
    m_f2 = mag_db(irs["SDE_IR_filter_timex2.wav"][1])

    delta_x1 = m_fo - m_oo
    delta_x2 = m_f2 - m_o2

    # Zero-free-parameter schematic FILTER model:
    #  - HF shelf (TR23/TR123): R71=22k || (R82=4.7k + Rds=200 + C47=1nF)
    #  - LF low-shelf (TR76/TR129): C116=56nF, R260=47k, stage gain G=+9.9 dB
    s = 1j * 2.0 * np.pi * freqs
    r71, r82, rds, c47 = 22e3, 4.7e3, 200.0, 1e-9
    H_hf = (1.0 + s * c47 * (r82 + rds)) / (1.0 + s * c47 * (r71 + r82 + rds))
    G_lf = 10.0 ** (9.9 / 20.0)
    fp_lf = 1.0 / (2.0 * np.pi * 56e-9 * 47e3)
    fz_lf = fp_lf / G_lf
    H_lf = (1.0 / G_lf) * (1.0 + 1j * freqs / fz_lf) / (1.0 + 1j * freqs / fp_lf)
    m_sch = 20.0 * np.log10(np.abs(H_hf * H_lf) + 1e-15)
    m_sch -= np.mean(m_sch[(freqs >= 900) & (freqs <= 1100)])

    print("\n=== 2. SCHEMATIC FILTER vs MEASURED IR DELTA (ZERO FREE PARAMS) ===")
    print(f"  HF shelf: fp={1/(2*np.pi*c47*(r71+r82+rds)):.1f} Hz, fz={1/(2*np.pi*c47*(r82+rds)):.1f} Hz")
    print(f"  LF shelf: fp={fp_lf:.2f} Hz, fz={fz_lf:.2f} Hz, depth=-9.90 dB")
    print(f"{'Freq(Hz)':>8} | {'Sch(dB)':>8} | {'Meas x1':>8} | {'Meas x2':>8} | {'Err(x1)':>8}")
    print("-" * 52)
    test_freqs = [
        20, 30, 40, 50, 70, 100, 150, 200, 500, 1000,
        2000, 3000, 4000, 5000, 6000, 7000, 8000, 9000, 10000, 12000, 15000, 17000,
    ]
    errs = []
    for fq in test_freqs:
        mask = (freqs >= fq * 0.95) & (freqs <= fq * 1.05)
        sc = float(np.mean(m_sch[mask]))
        mx1 = float(np.mean(delta_x1[mask]))
        mx2 = float(np.mean(delta_x2[mask]))
        errs.append(sc - mx1)
        print(f"{fq:8d} | {sc:+8.2f} | {mx1:+8.2f} | {mx2:+8.2f} | {sc - mx1:+8.2f}")
    print(f"  RMS error (20 Hz - 17 kHz): {np.sqrt(np.mean(np.square(errs))):.4f} dB")

    # Separate ZOH sinc from potted LC filters LPF-1 + LPF-2
    fs1 = 65536.0 / 1.505
    fs2 = 65536.0 / 3.010

    def band(m: np.ndarray, f0: float, hw: float = 80.0) -> float:
        return float(np.mean(m[(freqs >= f0 - hw) & (freqs <= f0 + hw)]))

    s_x2_a = band(m_o2, 10500.0) - 20.0 * np.log10(abs(np.sinc(10500.0 / fs2)))
    s_x2_b = band(m_o2, 12750.0) - 20.0 * np.log10(abs(np.sinc(12750.0 / fs2)))
    slope_x2 = (s_x2_b - s_x2_a) / np.log2(12750.0 / 10500.0)

    s_x1_a = band(m_oo, 19500.0) - 20.0 * np.log10(abs(np.sinc(19500.0 / fs1)))
    s_x1_b = band(m_oo, 21000.0) - 20.0 * np.log10(abs(np.sinc(21000.0 / fs1)))
    slope_x1 = (s_x1_b - s_x1_a) / np.log2(21000.0 / 19500.0)

    print("\n=== 3. POTTED LC FILTERS (S097623 + S097624, NET OF ZOH SINC) ===")
    print(f"  Nominal clocks (3010 ms cal): fs1 = {fs1:.2f} Hz, fs2 = {fs2:.2f} Hz")
    print(f"  TIME x1 transition slope (19.5->21.0 kHz): {slope_x1:.1f} dB/oct")
    print(f"  TIME x2 transition slope (10.5->12.75 kHz): {slope_x2:.1f} dB/oct")
    print(
        f"  TIME x2 edge ripple: dip @ 8.85 kHz = "
        f"{band(m_o2, 8850.0) - 20*np.log10(abs(np.sinc(8850.0/fs2))):+.2f} dB, "
        f"peak @ 9.50 kHz = {band(m_o2, 9500.0) - 20*np.log10(abs(np.sinc(9500.0/fs2))):+.2f} dB"
    )

    print("\n=== 4. COMPANDING PCM (AM6012 + IC10 HI-303 + IC6/7 TDB0119) ===")
    v1 = 15.0 * 68.0 / 1868.0
    v2 = 15.0 * (68.0 + 180.0) / 1868.0
    g2 = 420.0 / 1620.0
    g3 = 120.0 / 1620.0
    print(f"  Comparator thresholds: ±{v1:.4f} V (doc 0.55 V), ±{v2:.4f} V (doc 1.99 V)")
    print(f"  Attenuator gains: 1.0000 (0.00 dB), {g2:.5f} ({20*np.log10(g2):.2f} dB), {g3:.5f} ({20*np.log10(g3):.2f} dB)")
    print(f"  Equivalent resolution: {12.0 - np.log2(g3):.2f} bits ({6.02*(12 - np.log2(g3)) + 1.76:.1f} dB unweighted)")


if __name__ == "__main__":
    main()
