# Stage 4.5 measurements

All numbers below are controlled Cloud measurements. They cannot predict the owner's CPU, laptop power limits, GPU, driver or screen.

## Spatial quality and throughput

Run `python scripts/measure-motion-quality.py` and repeat with `--height 1080` using FFmpeg and NumPy. The script generates 12 testsrc2 frames at 24 Hz, runs single-filter-thread HEXBS/OBMC minterpolate at 48 Hz and measures 11 matching original timestamps, using alternating output frames starting at zero. Reduced-size cases use fast bilinear input and spline return to the reference dimensions. Each run emitted 21 frames due to finite lookahead.

| Input | Working height | Y PSNR dB | Y SSIM | Gradient ratio | Local deviation ratio | Output frames/s |
|---|---:|---:|---:|---:|---:|---:|
| 720p | 180 | 26.29 | 0.92012 | 0.703 | 1.096 | 42.23 |
| 720p | 270 | 28.84 | 0.94305 | 0.746 | 1.160 | 37.20 |
| 720p | 720 | ∞ | 1.00000 | 1.000 | 1.000 | 5.95 |
| 1080p | 180 | 25.56 | 0.91544 | 0.618 | 1.414 | 43.76 |
| 1080p | 270 | 27.69 | 0.93087 | 0.649 | 1.571 | 38.48 |
| 1080p | 1080 | ∞ | 1.00000 | 1.000 | 1.000 | 3.26 |

PSNR uses full 8-bit luma range. SSIM uses non-overlapping 8 × 8 blocks. Ratios divide mean absolute horizontal difference and mean block standard deviation by the corresponding reference measurement. Local deviation above one can reflect aliasing or spread edges. It does not mean extra authentic texture. All six runs had zero exact adjacent luma duplicates out of 20 pairs. Full-size originals matched every tested luma byte. These measurements exclude chroma, scanout and fidelity of synthesized frames. Rates include process startup, synthetic source and output pipes. **Full-size CPU Motion missed real time by a wide margin.** The default prioritizes spatial fidelity and allows the protection system to decline or stop processing.

`python scripts/check-motion.py` measured midpoint luma MAE 0.554 against known translation geometry, versus 6.044 for blending. Holds, a hard cut and fractional and higher timing targets passed. This does not establish natural motion quality around occlusion, scrolling credits or rapid cuts.

## Analysis and playback

- Release Rust measurement on one uniform and three staircase 320 × 180 BGR0 buffers took 953 μs total inside the sampler. This excludes asynchronous request latency, decode, GPU readback, pixel conversion, IPC and UI. The same patch count is used for HD. A 1080p BGR0 readback alone is roughly 7.9 MiB. Measure its cost on the actual GPU.
- Real libmpv with a software OpenGL renderer and generated media returned an accepted frame and passed the paused image audit. Twelve Smart Enhance controls produced distinct changes. No GPU utilization or human preference score is inferred.
- Under Wine with the optional Windows DLL, the existing reduced calibration delivered 1.917 seconds in 2.066 seconds with zero reported drops and a 48 fps filter rate. Its 180p estimate no longer caps playback. Separate small-fixture FFmpeg output measured 48.000 and 59.940 fps. Both Windows DLLs passed the portable MVTools 320 × 180 timing and size check.
- No physical NVIDIA, AMD or Intel enhancement benchmark was run. A filter timestamp rate and driver extension acknowledgement do not establish display delivery. See [hardware checks](STAGE_4_5_HARDWARE_TESTING.md).
