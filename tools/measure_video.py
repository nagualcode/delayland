#!/usr/bin/env python3
"""Recheck panel lamp periods and echo timings in the original 1080p test clips.

Requires ffmpeg, numpy and scipy. Frame coordinates, frame rates, time windows
and search ranges are specific to the local files. See docs/CALIBRATION.md.
"""
from pathlib import Path
from subprocess import check_output

import numpy as np
from scipy import signal
from scipy.optimize import least_squares

VIDEOS = Path(__file__).resolve().parents[1] / "video_test"
SR = 44100


def decode(path, *args):
    return check_output(["ffmpeg", "-v", "error", "-i", path, *args, "-"])


def lamps(path, x, y, fps, windows):
    pixels = decode(path, "-an", "-vf", f"format=rgb24,crop=14:14:{x-7}:{y-7}",
                    "-f", "rawvideo")
    red = np.frombuffer(pixels, np.uint8).reshape(-1, 14, 14, 3)[..., 0].mean((1, 2))
    changes = (np.flatnonzero(np.diff((red > 110).astype(int))) + 1) / fps
    for rate, start, stop in windows:
        edges = changes[(start <= changes) & (changes <= stop)]
        if len(edges) < 2:
            print(f"RATE {rate:2}   too few visible edges")
            continue
        period = 2 * np.polyfit(np.arange(len(edges)), edges, 1)[0]
        print(f"RATE {rate:2}   {len(edges):2} edges   {period:.3f} s   {1/period:.3f} Hz")


def audio(path):
    return np.frombuffer(decode(path, "-vn", "-ac", "1", "-ar", str(SR), "-f", "f32le"),
                         dtype="<f4")


def static_echo(x, start, stop, ms):
    high = signal.butter(2, 1100, fs=SR, btype="highpass", output="sos")
    y = signal.sosfilt(high, x[round(start*SR):round(stop*SR)])
    corr = signal.correlate(y, y)[len(y)-1:]
    lo, hi = (round(SR*(ms+d)/1000) for d in (-8, 8))
    lag = lo + abs(corr[lo:hi]).argmax()
    print(f"TIME {ms}   strongest nearby echo {1000 * lag / SR:.2f} ms")


def sweep(x):
    # TIME 120, RATE 12, DEPTH 99. Search near the visible timing using
    # generalized cross-correlation with partial phase weighting.
    band = signal.butter(2, [300, 13000], fs=SR, btype="bandpass", output="sos")
    y = signal.sosfilt(band, x)
    times = np.arange(104.7, 119.95, .01)
    window = np.hanning(round(SR * .016))

    def peak(t, lag, radius):
        n = int(SR * t)
        i, j = (int(SR*(lag+d)/1000) for d in (-radius, radius))
        a = y[n:n+len(window)] * window
        b = y[n+i:n+j+len(window)]
        size = 1 << (len(b)-1).bit_length()
        cross = np.fft.rfft(b, size) * np.conj(np.fft.rfft(a, size))
        corr = np.fft.irfft(cross / (abs(cross)+1e-9)**.89, size)[:j-i]
        k = np.argmax(abs(corr))
        return (i+k)*1000/SR, abs(corr[k])/max(np.std(corr), 1e-9)

    def prediction(params):
        origin, half, base, span, curvature = params
        u = abs((times-origin+half) % (2*half) / half - 1)
        return base - span*u*(1+curvature)/(1+curvature*u)

    params = [109.65, 6.6, 120, 43, .1]
    for radius in [4, 2, .8, .5]:
        lag, strength = np.array([peak(t, d, radius)
                                  for t, d in zip(times, prediction(params))]).T
        keep = strength > 4.5
        params = least_squares(lambda p: (prediction(p)-lag)[keep], params,
                               loss="cauchy", f_scale=radius/5).x
    _, half, base, span, curvature = params
    print(f"TIME 120   fitted {base-span:.1f}–{base:.1f} ms over {2*half:.2f} s"
          f"   curvature {curvature:.3f}   {keep.sum()} accepted windows")


if __name__ == "__main__":
    first = next(VIDEOS.glob("*cW2VDLDs4Wc*.mp4"))
    second = next(VIDEOS.glob("*qgCDHJFTby8*.mp4"))
    lamps(first, 904, 774, 30, [(22, 0, 36), (9, 42, 65)])
    lamps(second, 808, 622, 24000/1001,
          [(87, 34.8, 48.2), (38, 55.5, 63.55), (45, 84.6, 87.86),
           (16, 90.1, 100.35), (12, 104, 120)])
    static_echo(audio(first), 14.5, 26, 332)
    clip = audio(second)
    static_echo(clip, 6, 13, 228)
    sweep(clip)
