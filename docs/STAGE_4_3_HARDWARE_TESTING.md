# Stage 4.3 Windows 11 x64 acceptance

**Pending on physical devices.** Automated checks ran on a cloud CPU with synthetic media, Mesa and Wine. No workload was run on the owner's RTX 3060 Laptop GPU.

## Limits and setup

1. Record commit, Windows build, AC/battery, driver versions, GPU inventory, display owner, renderer evidence, decoder, DLL hash, target resolution, refresh, Windows HDR and output bit depth. Use the [Windows build](../README.md#build-on-windows-11-x64). Keep driver overrides and other players closed during a run.
2. On the hybrid i9-11900H / 16 GB / RTX 3060 laptop, use Automatic protection and the internal 2560×1600 165 Hz SDR panel first. Start with Original and a small window. Check the Samsung TV at its reported 4K refresh separately. No workload override, heavy stacked processing, maximum-rate experiments, repeated stress runs or external inference on this laptop.
3. Start with a 320×180 24 fps SDR sample and a single lightweight control for 5–15 s. Confirm stable base playback before moving up. Stop on unexpected heat, fan escalation, sustained drops, visible stalls, low memory or drift. Disable the feature, close the clip and let the system cool. Do not repeatedly retry. Keep high-load paths on a separate suitably provisioned test machine or in offline tests.
4. Use the [collector](STAGE_4_3_PERFORMANCE_REPORT.md#windows-collection) for short, local traces. Copy diagnostics if needed. Review CSV and any external trace for private data before sharing. No telemetry upload is required.

## Media matrix

Use authorized local material, record SHA-256, timestamps and ffprobe metadata. Keep a pan, cut, still, dark gradient and dialogue marker where possible. Use Original for initial laptop checks. The third column describes isolated follow-ups on appropriately equipped hardware.

| Input | Purpose | Follow-up |
|---|---|---|
| 480p low-bitrate SDR | Blocks and ringing | Deband alone, then Smart alone. Inspect dark lines. |
| 720p anime | Line art and subtitles | Compare Anime4K S and original at the same fit. Check glyph edges. |
| 1080p anime | Fine chroma edges | Compare FSRCNNX and Krig separately before a combined lab test. |
| 1080p live action 23.976/24 | Cadence, motion and lips | Cinema, then isolated Motion. Verify 47.952, 48 and 60 targets on a matching display. |
| 1080p HEVC Main10 SDR | Precision | Confirm direct P010, color range and primaries with Standard and then a single vendor processor. |
| 4K HDR10 | PQ, metadata and display changes | Native mapping only on laptop. Confirm PQ or SDR mapping independently, no unrequested SDR conversion. |
| 1080p60 | Deadlines | Original. Test 120 fps only on dedicated hardware with sufficient refresh. |

## Functional cases and acceptance

- **Comparison** — Launch with no overrides, try Original, enable Smart, pause after seeking, move the divider and resume. Toggle Smart off. Save a Motion profile, select Cinema, switch anime/live-action, reopen and restart. An idle or remembered feature must never cause an HDR or Motion alert. With fixed Motion plus a spatial change on the lab machine, compare spatial detail on the same paused frame. Test hold/release B, focus loss and an interrupted comparison. Check exact restoration of timing, size and settings.
- **Adapters** — Record Automatic, Intel and NVIDIA on separate launches. Verify selected request against current renderer LUID and PCI evidence, then compare the display owner. Confirm direct decoder inference and software fallback separately. Missing adapters must fall back with an explanation. Moving the window and hot-plugging HDMI/DP should update display policy without silently switching GPUs. Check both fullscreen and windowed modes.
- **HDR and video processing** — On supported lab hardware test NV12 then P010 SDR. First compare Standard to unprocessed at fitted enlargement on both axes, then compare vendor SR to Standard. Record vendor control panel settings and status. Check RTX HDR separately with Windows HDR on, then off. Require SDR input, extension acknowledgement, expected dimensions and 10-bit PQ/BT.2020 for conversion. Confirm output using display signal info or capture equipment. Only on a dedicated rig try SR + HDR or SR + Smart. Driver acceptance alone leaves visual effect unconfirmed. Native HDR must resume its own policy on file change.
- **Motion** — Check 25→50 and 30→60 as well as the matrix. Test 1.25×, decline an oversized target and then enable adaptive rate. Switch working size and quality live. Seek, pause, resume, change chapter, buffer, replace file and turn off. Allow the FPS estimator to settle. Inspect unique positions, cuts, occlusions, holds, artifacts and subtitles with a frame-indexed reference. VFR outside the timing tolerance should remain unqualified. Log any clock discontinuity or repeated reactivation without explicit retry.
- **Optional lab paths** — Test trusted VS4 installations individually as described in [Frame Generation](frame-generation.md). Record plugin hash, selected CUDA/Vulkan ordinal and independent device activity. Try opt-in absent, plugin missing and controlled initialization failure. Verify recoverable failure and subsequent Original playback. Use an AMD system for AMF and a compatible newer mpv for GPU Motion. Check both sync evidence and motion pass timing, then disable and verify options restore. Never force unsupported raw interpolation overrides.
- **Resources** — Simulate pressure first. On dedicated hardware monitor a single provider, then stop it. Check for growth across file changes, stale shaders or filters, stuck pause, log spam and recurring overload. Confirm saved settings survive reductions. Use Safe Mode if needed. Do not intentionally exhaust VRAM or reset a driver.

## Comparative runs and record

Use separate checkout/build directories for [Stage 4.2](https://github.com/Johann-Constantine/OpenPlayer/tree/fe5858d7) and 4.3. Keep the player DLL, decoder, geometry, refresh, playback speed, media segment, power state, subtitle state and driver settings constant. Use standalone mpv with the equivalent graph as a control and MPC-BE or MPC-HC with MPC Video Renderer for comparable D3D11 features. Record precise versions. If a product exposes no equivalent control, mark that comparison unavailable. Compare equal sizes first and adaptive size separately. On the lab machine warm up, then alternate order over at least three 15 s steady runs. Keep startup and seek trials separate.

For each row record application and build, clip hash and time span, requested/effective graph, adapter evidence, presentation FPS, p50/p95/p99 intervals, present and decoder drops, CPU %, GPU engine %, local/dedicated and working MiB, A/V error, startup, activation, seek recovery, errors, visual artifacts and pass/fail. Mark absent measurements unknown. Attach a minimal reproducer and expected vs actual result for each regression. A stable FPS counter alone cannot validate frame synthesis.
