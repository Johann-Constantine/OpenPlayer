# Stage 5 performance evidence

## Accelerated clock and follower simulation

Run `cargo test --locked -p openplayer-watch simulated_30_minutes -- --nocapture`. The test advances a host and two guest observations through 30 minutes of virtual time at 60 ms intervals. Observations are quantized to 24 and 60 fps with different processing delay assumptions (15 and 41 ms), a 75 s clock offset and oscillator errors of +83 and −120 ppm. A synthetic exchange every 420 ms uses 150 ms each way plus up to 10 ms extra return delay. The model discards one in 50 scheduled observations outside a 30 s outage at minute 15, starting with the first observation. This discarded 85 updates per guest in the recorded run.

| Observation | Peak steady-state skew | First sample within 150 ms after fresh state |
|---|---:|---:|
| Host and 24 fps guest | 58.33 ms | 60 ms |
| Including 60 fps guest and guest-to-guest comparisons | 141.67 ms | 60 ms |

The test measures the sampled frame before correction. It excludes the initial three seconds, the outage and recovery until the first qualifying sample, with a separate three-second recovery assertion. Recovery begins on receipt of a fresh snapshot. The simulated seek applies at the next sample. No real decoder, disk stall, packet retransmission, clock asymmetry beyond the configured delay, or display scan-out is modeled. Snapshot loss is an application-level stressor. It does not establish 2% IP packet-loss behavior on a physical QUIC route.

## Local observations

- Independent iroh endpoints exercised a three-person direct room and a second isolated room. A two-person test interrupted the stream, redialed with the same endpoint, and checked identity, revalidation, fresh state and clean leave.
- The headless integration test opened two actual libmpv clients using the same local clip, distinct volume values of 35 and 70, a guest-originated seek, 1.25× play and guest pause. A Linux run stopped at 3.208 and 3.250 s, a 42 ms difference. This single observation does not estimate worst-case skew. Null audio and video outputs test the real media clocks without measuring physical presentation.
- Per active scanner the read buffer is 1 MiB. A full pass over the video is required. The host has one stream per guest and at most 15 guests. There is no Watch Together task before explicit creation or joining. No benchmark of WAN bandwidth, sustained CPU, memory or thermal cost on physical Windows machines was performed.

**Acceptance remains open.** Use the [physical matrix](STAGE_5_TESTING.md) to measure presented frames on independent networks, direct and relayed routes, real packet impairment and recovery.

## Independent offline regression

Under Wine the optional Windows mpv build reported the expected 59.940 fps but an A/V offset of **854.8 ms** in the first full playback run. This failed the existing 100 ms assertion. An isolated rerun measured 0.005 ms at the same rate and passed. Watch Together was inactive in this test. The evidence does not establish the cause of the outlier or guarantee physical Motion stability. The [previous report](STAGE_4_6_PERFORMANCE_REPORT.md) also documented timing sensitivity. The test and threshold remain unchanged.

In a subsequent full run the optional DLL passed all 47 playback checks, with a 0.003 ms fractional-rate sample. The launcher DLL had a separate **174.6 ms** failure at 59.94 fps. The launcher playback rerun passed all 47 with **93.9 ms**, near the same 100 ms limit. Both sets of 12 hardware and 13 desktop checks passed under Wine. These are individual samples from a small synthetic clip. The outliers remain relevant even though the reruns passed.
