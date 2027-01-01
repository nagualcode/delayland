"""Blind stimulus check of built VST3 vs local NA, including host parameter conversion."""

import argparse
import tomllib
from compare_reference_proxy import (
    PRESETS,
    np,
    pathlib,
    load_plugin,
    read_preset_state,
    db,
)

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument(
    "--export", type=pathlib.Path, help="write matching local NA .vstpreset files"
)
parser.add_argument(
    "--parameter-sweep",
    action="store_true",
    help=(
        "also compare delay-time and feedback settings outside the four factory presets"
    ),
)
args = parser.parse_args()
root = pathlib.Path("/Applications/Nembrini Audio/Presets/NA Delay3000")
model = load_plugin("target/bundles/Delayland.vst3")
proxy = load_plugin("/Library/Audio/Plug-Ins/VST3/NA Delay3000.vst3")
template = proxy.preset_data if args.export else None
bank = {}
for path in pathlib.Path("presets/BlackBox-Reference").glob("*.preset"):
    state = tomllib.loads(path.read_text())
    bank[state["name"]] = state["params"]

rng = np.random.default_rng(3000)
for slot, filename in PRESETS:
    time, fb = read_preset_state(root / filename, proxy)
    params = bank[pathlib.Path(filename).stem]
    assert (params["delay_time_ms"], params["feedback"]) == (time, fb)
    model.parameters["delay_time_ms"].raw_value = (time / 1500) ** 0.35
    for key in (
        "feedback",
        "delay_out",
        "mod_rate",
        "mod_depth",
        "filter",
        "delay_phase",
        "feedback_phase",
        "time_x2",
        "hold",
        "tempo_sync",
        "vintage_reference",
        "bypass",
    ):
        setattr(model, key, params[key])
    model.modulation = params["mod_on"]
    model.parameters["stereo_time_offset_ms"].raw_value = 0.5
    model.output_mode = "Mix Out"
    proxy.mix = 50
    if args.export:
        folder = args.export
        folder.mkdir(parents=True, exist_ok=True)
        dest = folder / f"{slot} {pathlib.Path(filename).stem}.vstpreset"
        proxy.process(np.zeros((2, 48000), np.float32), 48000, buffer_size=128)
        data = template
        # NA 1.2.9 can serialize stale defaults in a headless host. Update
        # the XML fields in place, preserving VST chunk sizes and offsets.
        for key, value in dict(
            Time=time, FeedBack=fb, Pattern=0, Sync=0, Mix=50
        ).items():
            prefix = f'<PARAM id="{key}" value="'.encode()
            pos = data.index(prefix) + len(prefix)
            end = data.index(b"/>", pos)
            field = f'{value:g}"'.encode()
            if len(field) > end - pos:
                raise ValueError(f"Unexpected NA state field {key}")
            data = data[:pos] + field.ljust(end - pos) + data[end:]
        dest.write_bytes(data)
        before = {k: v.string_value for k, v in proxy.parameters.items()}
        proxy = load_plugin("/Library/Audio/Plug-Ins/VST3/NA Delay3000.vst3")
        proxy.load_preset(str(dest))
        proxy.process(np.zeros((2, 48000), np.float32), 48000, buffer_size=128)
        after = {k: v.string_value for k, v in proxy.parameters.items()}
        if before != after:
            raise ValueError(
                (
                    dest,
                    [(k, v, after[k]) for k, v in before.items() if v != after[k]],
                )
            )
    assert float(model.delay_time_ms) == time and float(model.feedback) == fb
    for sr, block in [
        (44100, 512),
        (48000, 128),
        (48000, 8192),
        (88200, 256),
        (96000, 512),
        (176400, 256),
        (192000, 1024),
    ]:
        frames = ((2 * sr + block - 1) // block) * block
        x = np.zeros((2, frames), np.float32)
        x[:, 64 : 64 + sr // 4] = rng.normal(0, 0.13, (2, sr // 4))
        for wet in (True, False):
            proxy.mix = 100 if wet else 50
            model.output_mode = "Delay Only" if wet else "Mix Out"

            def render(p):
                p.process(np.zeros_like(x), sr, buffer_size=block)
                return p.process(x, sr, buffer_size=block, reset=False)

            a, b = render(proxy), render(model)
            assert np.isfinite(b).all() and np.max(abs(a)) > 0.001
            errors = [
                db(np.linalg.norm(u - v) / np.linalg.norm(u)) for u, v in zip(a, b)
            ]
            if max(errors) > (-48 if wet else -64):
                raise RuntimeError(
                    f"{slot} {sr} Hz block {block} wet={wet} residuals {errors}"
                )
            print(
                slot, sr, block, "wet" if wet else "mix", *(round(e, 2) for e in errors)
            )

if args.parameter_sweep:
    sr, block = 48000, 128
    for time in (97, 283, 500, 1000):
        for feedback in (0, 25, 45, 60, 80):
            frames = 3 * sr
            x = np.zeros((2, frames), np.float32)
            x[:, 64 : 64 + sr // 4] = rng.normal(0, 0.13, (2, sr // 4))

            proxy.parameters["time_ms"].raw_value = time / 3000
            proxy.feedback = feedback
            proxy.mix = 100
            if float(proxy.time_ms) != time or float(proxy.feedback) != feedback:
                raise RuntimeError(
                    f"NA parameter readback failed at {time} ms, FB={feedback}"
                )

            model.parameters["delay_time_ms"].raw_value = (time / 1500) ** 0.35
            model.feedback = feedback
            if (
                float(model.delay_time_ms) != time
                or float(model.feedback) != feedback
            ):
                raise RuntimeError(
                    f"Delayland parameter readback failed at {time} ms, FB={feedback}"
                )
            model.delay_out = 60
            model.modulation = False
            model.mod_depth = 0
            model.filter = False
            model.delay_phase = False
            model.feedback_phase = False
            model.time_x2 = False
            model.hold = False
            model.tempo_sync = False
            model.vintage_reference = True
            model.bypass = False
            model.output_mode = "Delay Only"
            model.parameters["stereo_time_offset_ms"].raw_value = 0.5

            def render(p):
                p.process(np.zeros_like(x), sr, buffer_size=block, reset=True)
                return p.process(x, sr, buffer_size=block, reset=False)

            a, b = render(proxy), render(model)
            errors = [
                db(np.linalg.norm(u - v) / np.linalg.norm(u)) for u, v in zip(a, b)
            ]
            if max(errors) > -48:
                raise RuntimeError(
                    f"parameter sweep {time} ms FB={feedback} residuals {errors}"
                )
            print(
                "sweep",
                f"{time} ms",
                f"FB={feedback}",
                *(round(e, 2) for e in errors),
            )
