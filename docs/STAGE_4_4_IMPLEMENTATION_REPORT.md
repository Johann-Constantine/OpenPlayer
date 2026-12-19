# OpenPlayer Stage 4.4 implementation record

Baseline [88b5f2f](https://github.com/Johann-Constantine/OpenPlayer/commit/88b5f2f731645dcade8ef2c4cfbdde5ea08845ee) was owner-tested. This pass keeps the Windows 11 x64 player, existing media clock, HUD and nine-stage roadmap. Stage 5 has not started.

## Try it

Use the [Windows update and acceptance steps](STAGE_4_4_HARDWARE_TESTING.md). The original playback library remains available. Open **Settings → Video**, pause, run **Optimize for my PC**, then play ordinary SDR video with **Performance** and **Smooth**. Compare with bypass. Consult Processing details for the actual route and quality cost. Review the optional playback update when GPU Motion is desired. No special low-resolution file is needed.

## Delivered and qualified

| Area | Implementation and evidence | Remaining boundary |
|---|---|---|
| [Hardware discovery](STAGE_4_4_HARDWARE_DISCOVERY.md) | Windows CPU features, per-adapter D3D11/D3D12, Vulkan, CUDA and optical-flow entry point, existing memory and display scans, local signature and invalidation | Independent decoder identity, VRR and GPU engine utilization remain unknown where no evidence exists |
| [Planner](STAGE_4_4_PROCESSING_PLANNER.md) | Typed automatic intents, decoder and Motion route, format conversion, shader admission, memory protection, preflight and compatible rollback | Some switches require live decoder or renderer renegotiation. Automatic GPU choice relies on Windows/mpv. No arbitrary adapter sharing |
| Settings | Simple intent maps to saved Advanced profiles. Manual adjustments detach automatic mode. Per-display output includes tone curve and HDR peak. Expandable diagnostics and recovery actions | Algorithms, intermediate formats and buffering remain constrained by engine interfaces |
| [Optional components](STAGE_4_4_DEPENDENCY_MANAGER.md) | Explicit per-user playback library and NVOF plugin installation, verification, repair, disable, rollback and removal | Full download UX on Windows pending. Python, VS4, model and driver dependencies remain separate |
| [Motion](STAGE_4_4_MOTION_REPORT.md) | Optional native GPU controls, existing vendor and plugin routes, lighter CPU graph, 10-bit SDR conversion and ordinary HD fixtures | CPU interpolation reduces all frames. GPU passes and sustained visible targets require hardware |
| [HDR](STAGE_4_4_HDR_INVESTIGATION.md) | Separate display support, user preference, active signal, renderer output and conversion evidence. Hybrid monitor matching, legacy fallback and automatic peak handling | Internal panel needs a native trace. Physical scanout is unverified |
| [Full neural research](STAGE_4_4_DLSS5_RESEARCH.md) | Both supplied archives inspected. A user-confirmed external NR file export adapter runs only in exclusive mode with saved preferences preserved | Isolated lighting output is inaccessible. No licensed worker or model was executed. Full processing is experimental |

## Automated verification

- Host workspace tests passed (51 regular tests). Rustfmt and Clippy with warnings denied passed for host and the Windows target. Built x86_64-pc-windows-gnu with custom protocol in debug and release. This is a cross-build. Native MSVC and WebView2 are pending.
- Windows executables under Wine/Xvfb passed 12 hardware, 41 playback and 6 desktop tests per library with the opt-in fixtures. Checked the launcher library `afd386480` and optional `af46702b0`. D3D11 embedding, adapter selection, calibration, live MCI, A/V timing, filter transitions, HDR options and tone curve readback were exercised. The staged library probe accepted the pinned DLL and rejected a missing candidate.
- TypeScript, Vite production build and 36 Playwright tests passed. Native command responses in these browser tests are simulated. Covered display override reset, stale tickets, Smart Enhance, Simple/Advanced synchronization, local profile invalidation, hybrid HDR, install consent, exclusive bypass and restoration.
- The [performance report](STAGE_4_4_PERFORMANCE_REPORT.md) separates offline FFmpeg rates from generated H.264/AAC Windows libmpv measurements and drops. The initial end-of-stream calibration check occasionally sampled a 47.5 fps tail. The final sampler uses multiple advancing timestamps before drain. Both libraries measured 48 fps on the 720p calibration fixture.
- Verified the external script's twelve graph contracts with a recording API, FFmpeg motion midpoints, cuts, timing and software 10-bit conversion. The software OpenGL comparison and Smart Enhance image audit passed. These tests do not establish native vendor or plugin execution.

See the [compatibility matrix](STAGE_4_4_COMPATIBILITY_MATRIX.md) and [open tasks](../CHECKLIST.md#44-hardware-aware-processing-and-internal-display-hdr). No demanding workload ran on the owner's laptop. No third-party neural binary, model, user media or benchmark fixture is included in the commit.
