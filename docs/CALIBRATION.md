# SDE-3000 calibration

![Yoshidelay 3000 factory A-1](rack.png)

## Panel and listening

The alloy face, rockers and key surfaces use the supplied photos 5793206 and 5793209 in `design/`. The plugin embeds PNG copies in `assets/rack/`. The display, lamps, level meter and knob follow the running instance. The lower strip provides rear-panel and DAW controls.

- Select bank A (red) or B (green), then tap 1–4. Hold the number for two seconds to write the panel. A flash confirms the write. The five displayed values and five switches belong to the memory. Input, routing and rear controls stay put. Sync is captured as a free time at the current tempo. The eight memories travel with the instance in host state.
- Use the lower arrows for the complete 24-preset library. Click the title to open the grid. Close or Esc exits without loading a patch. The library remains available after writing a panel memory.
- Hold either end of a rocker to repeat. Shift steps by ten. TIME has 0.1 ms resolution below 10 ms. With MOD active, moving the rear multiplier changes the sound while the free-time display retains its previous clock reading (owner's manual p. 9).
- HOLD requires at least 20 ms. The original sample words loop without further quantization. Release continues from the current position. BYPASS keeps the engine running. POWER fades to latency-aligned dry audio and clears the delay line. Dry passthrough on power-off is a studio adaptation.
- The [panel table](CIRCUIT.md#5-factory-presets-8-memories-man) follows the owner's manual pp. 13–14. B-2 has all five switches on and displays 25 ms at nominal expansion. A-4 and B-4 have MOD on at zero depth. A-1 is the initial state.

The local listening file `target/Delayland-1983.wav` uses two guitar excerpts from the first video during BYPASS. Each ten-second block starts with the same input and a fresh engine. The order is bypass, A-1 through A-4, then B-1 through B-4. The mono render uses a single gain adjustment for the entire file. This compares patches on recorded material. The room and recording chain are already in the input.

## Video observations

Run `python3 tools/measure_video.py` with FFmpeg, NumPy and SciPy installed and the original MP4s in `video_test/`. The script reads lamp changes in a 14-pixel square at the native frame rate. It estimates static delay by high-passed autocorrelation and follows the moving echo using 16 ms Hann windows, weighted cross-correlation and a robust triangle fit.

| Local video ID | Time in seconds | Observation |
|---|---:|---|
| cW2VDLDs4Wc | 0–36 | RATE 22 cycles every 8.26 s, including with MOD off. TIME 332 gives a 332.11 ms peak at 14.5–26 s. |
| cW2VDLDs4Wc | 42–65 | RATE 9 takes about 17.1 s. Holding TIME down takes 332 to 263 in about 5.3 s. DEPTH 43 reaches approximately 224 ms. |
| qgCDHJFTby8 | 6–13 | TIME 228 gives a 227.91 ms peak. |
| qgCDHJFTby8 | 34.8–100.35 | RATE 87, 38, 45 and 16 give periods of about 0.205, 3.18, 2.11 and 10.1 s. |
| qgCDHJFTby8 | 104–120 | RATE 12 gives 13.18 s by lamp and about 13.37 s by audio. TIME 120, DEPTH 99 sweeps approximately 77–120 ms. |
| 8Mq2WssYAE8 | 1422–1451, 1602–1630, 1733–1763 | The SDE-3000A demonstration provides a secondary check of expansion, feedback and memory operation. |

RATE uses log interpolation between lamp observations with 0.05 and 10 Hz endpoints. At normalized triangle voltage u, the fractional time reduction is `1.17u / (3 × (1 + 0.17u))`. The fit is approximate, particularly at low RATE where few cycles are visible. The service calibration limits the frequency multiplier to 1.5, giving an 80 ms minimum at 120 ms. The field recording suggests a slightly wider sweep. Room audio cannot establish an absolute input or feedback gain law.

## Frequency response

Build the renderer as described in the [README](../README.md), then run `python3 tools/verify_plugin_irs.py` with NumPy, SciPy and Matplotlib. The four Gearspace profiles in `impulse_response/gearspace/` and simulated wet impulses use 44.1 kHz, normalized at 1 kHz. The renderer uses a 0.25 impulse, zero feedback and no modulation. RMS error is measured in dB at 400 logarithmically spaced frequencies, excluding reference values below −55 dB. The baseline uses the earlier renderer with the same analyzer.

| TIME | FILTER | Band | Previous RMS | New RMS | New max absolute error |
|---|---|---|---:|---:|---:|
| ×1 | Off | 30 Hz–20 kHz | 1.89 dB | 0.29 dB | 1.69 dB |
| ×1 | On | 30 Hz–20 kHz | 2.12 dB | 0.38 dB | 3.08 dB |
| ×2 | Off | 30 Hz–12 kHz | 5.69 dB | 0.94 dB | 9.80 dB |
| ×2 | On | 30 Hz–12 kHz | 5.63 dB | 0.41 dB | 3.07 dB |

![Hardware and plugin magnitude responses](ir_verification.png)

The two fitted seventh-order sections share a 2:1 frequency scale. Both ×2 references show an extra dip near 8.8 kHz. A loss term in the ×2 reconstruction path approximates it. Its physical location is uncertain. The largest residual is near the ×2 clock's Nyquist frequency, around 10.9 kHz with FILTER off. Converted Convology E3000 first taps roll off more steeply in the transition band. They served as a cross-check and were kept separate from the Gearspace fit.

These are in-sample magnitude errors. The minimum-phase profiles cannot establish absolute latency, original phase, clipping, noise or high-feedback decay. Those comparisons require level-matched dry and processed line recordings of the same stimulus.

## Build checks on Apple Silicon

The release build passed 33 library tests with allocation auditing enabled. The separate screenshot test rendered the panel above. The CLAP validator passed 37 checks and skipped seven. The local truce-clap patch requests a parameter-value rescan after session restore. AU and VST3 passed pluginval at level 5. An independent in-process check loaded the new AU binary and confirmed 20 samples of reported latency at 44.1 kHz. Validation did not include an interactive DAW session.

```sh
cargo truce build --clap --vst3 --au2
clap-validator validate "$PWD/target/bundles/Yoshidelay 3000.clap"
for ext in vst3 component; do
    /Applications/pluginval.app/Contents/MacOS/pluginval --strictness-level 5 --validate "$PWD/target/bundles/Yoshidelay 3000.$ext"
done
```
