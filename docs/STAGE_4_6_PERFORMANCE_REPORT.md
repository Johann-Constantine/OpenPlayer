# Stage 4.6 measurement record

These tests ran on a Linux cloud computer. Windows builds used x86_64-pc-windows-gnu, Wine and Xvfb. A virtual display and null or PCM output cannot qualify an RTX laptop, Windows audio session, physical display, battery usage or driver.

## Audio

All 14 fixtures passed independently on the host library and both x64 Windows DLLs. RMS comparison uses decoded FFmpeg reference × intended cubic gain, with stereo presentation including downmix. The 100 ms window check considers both channels and skips the first and last windows of each 3 s fixture. Values below are from the updated Windows runtime.

| Signal | Observed RMS error in dB |
|---|---:|
| 50% tone | +0.00183 |
| 75% tone | −0.00072 |
| 80% tone | −0.00435 |
| 125% low-level tone | +0.000003 |
| Pink noise and 5.1 downmix | within ±0.00002 |
| Stepped levels | −0.00022 to −0.00004, silence passed |
| H.264 with pause, analysis request and profile change | within ±0.00002 |
| Largest absolute difference, MKV/AAC windows | 0.02828 |

A deliberate 0.1 → 0.3 level change survived. These results bound measured application-level gain error on the synthetic cases only. No physical output, long-run drift, endpoint reinitialization or session ducking claim follows. The system meter math passed silence and half-scale checks. The WASAPI capture itself awaits Windows.

## Motion and timing

| Windows DLL under Wine | FFmpeg filter FPS | A/V offset at sampled 48 fps | Alternative rate | Display Motion option round trip |
|---|---:|---:|---:|---|
| Launcher afd386480 | 48.00 | 10.64 ms | 59.940 | absent |
| Optional af46702b0 | 48.00 | 0.005 ms | 59.940 | passed |

A competing optimized Rust build and Chromium suite coincided with a failed 48 fps test at **282 ms** A/V offset. The 100 ms assertion stayed unchanged. Isolated runs passed. Cadence can look correct during an overload. This is a real limitation of timestamp-only diagnostics. No laptop throughput was measured.

The separate FFmpeg motion patch test measured midpoint mean absolute error 0.554 versus 6.044 for blending. Holds, cuts, fractional timing and targets through 144 passed. Twelve VS graph contracts passed with a recording API. The native portable test produced an MVTools frame and the playback child verified 320×180 at 48 fps with each DLL. Registration of the NVIDIA plugin was exercised without hardware synthesis.

## Cost controls

- Existing playback polls remain at 200/500 ms. Animation is confined to the visible timeline. Commands coalesce separately per property. No poll is added for animation.
- Optional diagnostics use one serialized one-second loop. Only the media drawer requests container and embedded fields. Track facts reuse the cache. Rate history holds up to 15 position/rate pairs. No second decoder, user-directory traversal, media uploads or full-file loudness scans.
- The trace holds 120 changes. Installer error retention is bounded. Host verification runs in the existing worker. The production Vite build emitted about 410 kB JavaScript and 31.5 kB CSS before gzip.
- No before/after physical GPU utilization, thermal or startup-latency measurements are available. The [Windows procedure](STAGE_4_6_HARDWARE_TESTING.md) is the remaining gate.
