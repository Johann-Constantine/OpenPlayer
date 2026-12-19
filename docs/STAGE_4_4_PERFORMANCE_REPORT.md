# Stage 4.4 performance evidence

**Result.** All five HD cases produced the expected filter timestamps. No case has a verified physical display rate. Drops were present even with a null video output. A reduced working size often helped and can make the picture substantially softer.

## Windows libmpv under Wine

The optional `hd_motion` test opens four-second H.264/AAC test patterns, starts a managed CPU filter after 150 ms and samples after 3.25 s of media. Software decode, Windows af46702 library, null audio and video, Linux cloud CPU, no laptop or hardware presentation. Same test process, sequential trials. Counts in parentheses are drops after a 1.25 s warm-up. Filter fps is mpv's estimated-vf-fps. The first separate trial recorded 10–42 total drops per case. This repeat includes both Auto and Performance working sizes.

| Source | Target | Auto working | Filter fps | Media / wall s | Auto drops (later) | 320×180 drops (later) |
|---|---:|---|---:|---|---:|---:|
| 720p24 | 48 | 480×270 | 48.000 | 3.271 / 3.265 | 12 (5) | 2 (0) |
| 720p30 | 60 | 430×242 | 60.000 | 3.250 / 3.251 | 3 (3) | 8 (8) |
| 1080p24 | 48 | 480×270 | 48.000 | 3.271 / 3.289 | 4 (1) | 1 (1) |
| 1080p24 | 60 | 430×242 | 60.000 | 3.267 / 3.283 | 13 (13) | 1 (1) |
| 1080p30 | 60 | 430×242 | 60.000 | 3.250 / 3.254 | 9 (6) | 0 (0) |

All ten post-filter rates matched within 0.5 fps. Sampled absolute A/V offset was below 0.01 ms at the end of these repeat trials. An earlier 1080p24→60 sample reached 41 ms. A single timing sample and a null sink cannot establish smooth viewing. This exercises real decode and filter replacement independently of the D3D11 admission policy.

## Offline throughput

`python scripts/benchmark-hd.py` uses FFmpeg 7.1.5, one filter thread, one second of testsrc2 per trial, three trials per case, auto-sized fast bilinear scaling, scene detection and HEXBS/OBMC. Median throughput includes synthetic input and filter work. These short trials exclude compressed decoding, audio, shaders and the display. Finite input and lookahead reduce the emitted count.

| Source → target | Frames | Median wall s | CPU s | Frames per wall s | Max RSS KiB, median |
|---|---:|---:|---:|---:|---:|
| 720p24 → 48 | 45 | 0.537 | 0.584 | 83.80 | 96,128 |
| 720p30 → 60 | 57 | 0.437 | 0.478 | 130.44 | 88,448 |
| 1080p24 → 48 | 45 | 0.517 | 0.628 | 87.04 | 125,184 |
| 1080p24 → 60 | 56 | 0.650 | 0.738 | 86.15 | 120,320 |
| 1080p30 → 60 | 57 | 0.487 | 0.563 | 117.04 | 120,576 |
| 1440p24 → 48 | 45 | 0.481 | 0.671 | 93.56 | 151,552 |
| 2160p24 → 48 | 45 | 0.770 | 1.061 | 58.44 | 216,320 |

The translating-patch test measured midpoint mean absolute luma error 0.554 against 6.044 for a blend. Holds, hard cut and fractional timing passed. A separate software 720p10 input converted to 8-bit 480×270 and emitted 45 frames at 48 fps timing. This confirms synthesis and conversion on those fixtures only.

## In-app calibration

**Optimize for my PC** writes a temporary 48-frame Y4M with a panning gradient, textured region, moving square, cut and simulated subtitle strokes. It checks 720p24 → 480×270 MCI 48 on a separate headless player at up to double speed with frame dropping off. It takes the median of at least three advancing timestamp samples from 0.75 to 1.85 seconds to exclude end-of-file drain. It requires expected dimensions, timing and ≥1.8 seconds of media and stops polling after six seconds. The fixture is removed at scope exit. The desktop samples normalized process CPU and working set, including other player activity. First position is a latency proxy. GPU utilization, presentation latency and physical sync cannot be measured by this test.

A run on the new DLL took 1,626 ms, first progress at 360 ms, 1.917 media seconds, 48 fps and zero reported drops. A busier run took 1,993 ms. Recommendations are conservative heuristics, 180p over 1.65 s, 270p over 1.12 s, otherwise up to 360p. Only the 270p workload is directly measured. See [reproduction](STAGE_4_4_HARDWARE_TESTING.md).
