#!/usr/bin/env python3
"""Render matched one-tap proxy presets and compare their impulse/burst envelopes."""

import argparse
import math
import pathlib
import subprocess
import xml.etree.ElementTree as ET

import numpy as np
from pedalboard import load_plugin
from scipy.io import wavfile


PRESETS = [
    ("REF-1", "Vintage Mono.xml"),
    ("REF-2", "Mono Space Echo.xml"),
    ("REF-3", "Slapback Delay 01.xml"),
    ("REF-4", "Slapback Delay 02.xml"),
]
SAMPLE_RATE = 48_000
SECONDS = 4.0
IMPULSE_LEVEL_DBFS = -20.0
BURST_LEVELS_DBFS = (-30.0, -18.0, -6.0)
INPUT_FRAME = 64


def stored_value(root, parameter):
    node = root.find(f"./PARAM[@id='{parameter}']")
    if node is None or node.get("value") is None:
        return None
    return float(node.get("value"))


def read_preset_state(path, plugin):
    root = ET.parse(path).getroot()
    kind = stored_value(root, "Type")
    pattern = stored_value(root, "Pattern")
    if kind != 0.0 or pattern != 0.0:
        raise ValueError(f"{path.name} is not a one-tap vintage preset")

    time_value = stored_value(root, "Time")
    feedback = stored_value(root, "FeedBack")
    if time_value is not None:
        plugin.time_ms = time_value
    if feedback is not None:
        plugin.feedback = feedback

    for name, value in {
        "type": "Vintage",
        "host_sync": False,
        "pattern": "Off",
        "offset": 0.0,
        "mix": 100.0,
        "hold": False,
        "grit": 0.0,
        "smear": 0.0,
        "high_pass": "off",
        "modulation_power": False,
        "ducking_power": False,
        "filter_power": False,
        "power": True,
        "bypass": False,
    }.items():
        setattr(plugin, name, value)

    return float(plugin.time_ms), float(plugin.feedback)


def test_signal(kind, level_dbfs, frames):
    data = np.zeros((2, frames), dtype=np.float32)
    amplitude = 10.0 ** (level_dbfs / 20.0)
    if kind == "impulse":
        data[:, INPUT_FRAME] = amplitude
        return data

    duration = round(0.1 * SAMPLE_RATE)
    positions = np.arange(duration)
    window = 0.5 - 0.5 * np.cos(2.0 * math.pi * positions / duration)
    burst = amplitude * window * np.sin(
        2.0 * math.pi * 1_000.0 * positions / SAMPLE_RATE
    )
    data[:, INPUT_FRAME : INPUT_FRAME + duration] = burst.astype(np.float32)
    return data


def write_float_wav(path, audio, sample_rate):
    wavfile.write(path, sample_rate, np.asarray(audio.T, dtype="<f4"))


def read_float_wav(path):
    sample_rate, data = wavfile.read(path)
    if data.dtype != np.dtype("<f4"):
        raise ValueError(f"{path} is not a float32 WAV")
    return sample_rate, data.T


def warm_and_process(plugin, signal):
    warmup = np.zeros((2, 2 * SAMPLE_RATE), dtype=np.float32)
    plugin.process(warmup, sample_rate=SAMPLE_RATE, reset=True)
    return plugin.process(signal, sample_rate=SAMPLE_RATE, reset=False)


def first_echo(audio, delay_ms):
    expected = INPUT_FRAME + round(delay_ms * SAMPLE_RATE / 1_000.0)
    radius = max(256, round(delay_ms * SAMPLE_RATE / 20_000.0))
    start = max(0, expected - radius)
    stop = min(audio.shape[1], expected + radius + 1)
    index = start + int(np.argmax(np.abs(audio[0, start:stop])))
    return index, float(abs(audio[0, index]))


def repeat_measurements(audio, delay_ms, first_index, first_peak):
    peaks = [(first_index, first_peak)]
    delay_frames = round(delay_ms * SAMPLE_RATE / 1_000.0)
    for _ in range(3):
        start = peaks[-1][0] + round(0.75 * delay_frames)
        stop = min(audio.shape[1], peaks[-1][0] + round(1.95 * delay_frames))
        if stop <= start:
            break
        index = start + int(np.argmax(np.abs(audio[0, start:stop])))
        peak = float(abs(audio[0, index]))
        if peak < first_peak * 1e-3:
            break
        peaks.append((index, peak))
    return peaks


def db(value):
    return 20.0 * math.log10(max(value, 1e-15))


def report_impulse(label, audio, delay_ms):
    index, peak = first_echo(audio, delay_ms)
    peaks = repeat_measurements(audio, delay_ms, index, peak)
    first_ms = (index - INPUT_FRAME) * 1_000.0 / SAMPLE_RATE
    if len(peaks) > 1:
        repeat_ms = (peaks[1][0] - peaks[0][0]) * 1_000.0 / SAMPLE_RATE
        loop_gain = peaks[1][1] / peaks[0][1]
        tail = f"repeat={repeat_ms:.3f} ms, loop={loop_gain:.3f}"
    else:
        tail = "no repeat above -60 dB"
    print(f"  {label}: first={first_ms:.3f} ms, peak={db(peak):.2f} dBFS, {tail}")
    return index


def report_burst(label, audio, delay_ms):
    start = INPUT_FRAME + round(delay_ms * SAMPLE_RATE / 1_000.0)
    stop = min(audio.shape[1], start + round(0.1 * SAMPLE_RATE))
    segment = audio[0, start:stop]
    rms = float(np.sqrt(np.mean(np.square(segment)))) if segment.size else 0.0
    peak = float(np.max(np.abs(segment))) if segment.size else 0.0
    print(f"  {label}: first-repeat 100 ms RMS={db(rms):.2f} dBFS, peak={db(peak):.2f} dBFS")
    return rms


def report_spectrum(label, audio, first_index):
    start = max(0, first_index - 32)
    stop = min(audio.shape[1], first_index + round(0.1 * SAMPLE_RATE))
    segment = audio[0, start:stop]
    spectrum = np.abs(np.fft.rfft(segment * np.hanning(len(segment)), n=32_768))
    freqs = np.fft.rfftfreq(32_768, 1.0 / SAMPLE_RATE)
    reference = spectrum[np.argmin(np.abs(freqs - 1_000.0))]
    points = {}
    for hz in (100, 500, 1_000, 2_000, 5_000, 8_000, 12_000, 16_000):
        magnitude = spectrum[np.argmin(np.abs(freqs - hz))]
        points[hz] = db(magnitude / max(reference, 1e-15))
    print(f"  {label} impulse spectrum relative to 1 kHz: {points}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--plugin",
        default="/Library/Audio/Plug-Ins/VST3/NA Delay3000.vst3",
        help="installed proxy VST3 bundle",
    )
    parser.add_argument(
        "--preset-dir",
        default="/Applications/Nembrini Audio/Presets/NA Delay3000",
        help="directory containing the proxy's installed XML presets",
    )
    parser.add_argument(
        "--renderer",
        default="target/release/delayland-render",
        help="path to the Delayland offline renderer",
    )
    parser.add_argument(
        "--output-dir",
        default="target/reference-captures",
        help="directory for generated WAV captures",
    )
    args = parser.parse_args()

    plugin_path = pathlib.Path(args.plugin)
    preset_dir = pathlib.Path(args.preset_dir)
    renderer = pathlib.Path(args.renderer)
    output_dir = pathlib.Path(args.output_dir)
    if not plugin_path.exists():
        parser.error(f"reference plugin not found: {plugin_path}")
    if not renderer.exists():
        parser.error(f"renderer not found; build it with cargo build --release --bin delayland-render")
    output_dir.mkdir(parents=True, exist_ok=True)

    frames = round(SECONDS * SAMPLE_RATE)
    for slot, filename in PRESETS:
        preset_path = preset_dir / filename
        if not preset_path.exists():
            parser.error(f"reference preset not found: {preset_path}")

        plugin = load_plugin(str(plugin_path))
        time_ms, feedback = read_preset_state(preset_path, plugin)
        print(
            f"{slot} {filename}: accepted time={time_ms:g} ms, "
            f"feedback={feedback:g} (source controls read back after setting)"
        )

        for mix_mode, mix_value in (("wet", 100.0), ("mix", 50.0)):
            plugin.mix = mix_value
            levels_by_signal = (
                ("impulse", (IMPULSE_LEVEL_DBFS,)),
                ("burst", BURST_LEVELS_DBFS),
            )
            for kind, levels in levels_by_signal:
                for level in levels:
                    signal = test_signal(kind, level, frames)
                    reference = warm_and_process(plugin, signal)
                    capture_name = f"{slot.lower()}_{mix_mode}_{kind}_{level:g}dbfs"
                    model_path = output_dir / f"{capture_name}_delayland.wav"
                    reference_path = output_dir / f"{capture_name}_reference.wav"
                    model_signal = f"{mix_mode}-{kind}"
                    subprocess.run(
                        [
                            str(renderer),
                            str(model_path),
                            slot.lower(),
                            str(SECONDS),
                            str(SAMPLE_RATE),
                            model_signal,
                            str(level),
                        ],
                        check=True,
                        stdout=subprocess.DEVNULL,
                    )
                    write_float_wav(reference_path, reference, SAMPLE_RATE)
                    _, model = read_float_wav(model_path)
                    if kind == "impulse":
                        print(f"  {mix_mode} impulse:")
                        reference_index = report_impulse("proxy", reference, time_ms)
                        model_index = report_impulse("Delayland", model, time_ms)
                        if mix_mode == "wet":
                            report_spectrum("proxy", reference, reference_index)
                            report_spectrum("Delayland", model, model_index)
                    else:
                        print(f"  {mix_mode} {level:g} dBFS burst:")
                        reference_rms = report_burst("proxy", reference, time_ms)
                        model_rms = report_burst("Delayland", model, time_ms)
                        print(f"  model-proxy first-repeat RMS delta={db(model_rms / reference_rms):+.2f} dB")

    print(f"Captures written to {output_dir}")


if __name__ == "__main__":
    main()
