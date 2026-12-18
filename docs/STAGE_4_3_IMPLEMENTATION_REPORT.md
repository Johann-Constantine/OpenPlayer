# Stage 4.3 implementation report

Based on [fe5858d7](https://github.com/Johann-Constantine/OpenPlayer/tree/fe5858d7). Development targets Windows 11 x64. This pass covers enhancement reliability and Motion. No Stage 5 work or new lighting research.

[Technology audit](STAGE_4_3_TECHNOLOGY_AUDIT.md) · [Compatibility](STAGE_4_3_COMPATIBILITY_MATRIX.md) · [Settings](STAGE_4_3_SETTINGS_AUDIT.md) · [Performance](STAGE_4_3_PERFORMANCE_REPORT.md) · [Hardware acceptance](STAGE_4_3_HARDWARE_TESTING.md) · [Notices](../THIRD_PARTY_NOTICES.md)

## Findings and changes

1. **False comparison errors.** A derived `Filter::default()` set the scene threshold to zero while `Filter::OFF` used ten. Equality checks could classify an empty filter as active. The HUD also consulted a saved provider before the renderer had accepted it. Default now returns the canonical Off value. The desktop and HUD track generation and settings tickets. [Comparison](../crates/playback/src/compare.rs) derives its reference from the installed presentation and checks actual HDR output, failed negotiation, seek state and available adjustments separately. The same paused temporal frame is retained for spatial comparisons. A change of scaler requires seekability and exact positioning. The player restores the active configuration after readback and rejects changes in media, position, PNG size or geometry. The adjustable divider uses two stills from one pipeline. Hold B remains the live whole-stack control.
2. **Coordination.** [Shared contracts](../crates/playback/src/compatibility.rs) cover surfaces, vendor, duplicate stages, evidence states and interaction classification. [Guard](../crates/playback/src/enhancement.rs) combines measured input, display, local budget and per-stage decisions. Backend-specific checks remain in the provider planners. Saved, negotiated and observed settings are distinct. Available means prerequisites are met, Requested means a selection is pending, Initialized means installed without proof of activity, Active requires stage evidence, Suspended describes a pause or unmet condition, Failed reports a rejection or terminal stop, and Bypassed indicates intentional omission. Accepted vendor extensions remain unconfirmed. The matrix documents 26 individual features and 325 pair decisions under stated assumptions, plus multi-stage examples. It is a generated policy inventory, separate from executable regression coverage.
3. **Picture processing.** Removed blanket exclusions on Smart plus adaptive sharpen and FSRCNNX plus KrigBilateral. Warn about halos and account for larger intermediate planes. Reuse the verified asset list while updating uniforms. Direct D3D11 scaling replaces redundant neural enlargement. P010 SDR scaling checks precision and tags. Experimental RTX HDR accepts eligible NV12 or P010 input, checks acknowledgements and requires 10-bit PQ/BT.2020 conversion. Combined SR + HDR requires both acknowledgements. Native HDR retains display mapping. SDR-only hooks stay out of PQ. A PNG capture cannot verify physical HDR.
4. **Motion.** Replaced default full-resolution CPU estimation with bounded working size and balanced FFmpeg search. Added an explicit NV12 transfer route, retained software decode, expanded AMF input and quality handling, and unified external RIFE, MVTools and NVIDIA Optical Flow on a fixed VS4 graph. Driver work and device identity are unverified for external plugins. [GPU Motion](../crates/playback/src/display_motion.rs) uses public mpv controls, readback, display sync and motion-pass evidence only. The pinned DLL lacks that public mode. Forcing raw libplacebo options risks a process abort. No runtime upgrade or unverified fallback is forced. [Frame Generation](frame-generation.md) lists requirements.
5. **Recovery.** The fixed-rate scheduler checks speed, source timing, target, refresh and available memory. A matching input can change target without waiting for post-filter FPS to return to source rate. Feedback distinguishes startup and trailing FPS averages from drops, slow progress, A/V drift and missed rendering deadlines. Pressure reduces eligible size, quality and opt-in target, then stops the unstable stage. There is no automatic promotion in the same request. A decoder or compute backend switch can require different surfaces or trusted native code, so it remains explicit. Supported lightweight effects can stay on. See [recovery details](enhancement-stacking.md).
6. **Diagnostics.** Renderer selection retains startup DXGI resolution and runtime identity checks. Direct decode attribution is inferred. External Vulkan/CUDA ordinals are independent requests. The HUD reports working size, engine, conversion cost, evidence and temporary reductions. Opt-in traces record requests, position, processing state and timings through a bounded writer. [GPU management](gpu-management.md) covers hybrid devices.

## Validation record

| Environment | Result |
|---|---|
| Host Rust workspace | 43 passed. Three opt-in playback cases exercised separately with media or a renderer. Rustfmt and host Clippy with warnings denied passed. |
| Windows x64 GNU custom protocol | Workspace test build, desktop debug build and all-target Clippy with warnings denied passed. Wine with the pinned Windows DLL passed 9 hardware, 35 playback and 4 desktop tests. Includes selection evidence, Win32 child video, lifecycle, motion timing, filter replacement, cleanup and bounded trace behavior. |
| Linux libmpv 0.40 and Mesa software OpenGL | Live playback with audio, SDR/PQ changes and separate paired GPU comparison fixture. 31 original/processed pairs, one identical original across the fixture and 31 distinct processed files. Both newly admitted shader pairs rendered. All 12 single-uniform changes affected decoded pixels. |
| TypeScript, Vite and Playwright | Type check and production build passed. 33 Chromium tests passed using simulated Tauri IPC, including stale tickets, profile changes, GPU preference, saved rates, bypass, reload and comparison. |
| Offline | FFmpeg translation, scene cuts, holds, fractional timestamps, swatches and 12 simulated external graph contracts passed. Five-trial medians recorded in the performance report. |

Reproduce standard checks from the checkout with the [build instructions](../README.md#verify-phase-1) and [opt-in fixture guide](stage-4-2.md). Run timing tests separately from builds. Use a fresh output directory for captures.

```text
cargo fmt --all --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked --target x86_64-pc-windows-gnu --workspace --all-targets --features openplayer/custom-protocol -- -D warnings
cargo test --locked --target x86_64-pc-windows-gnu --workspace --features openplayer/custom-protocol --no-run
cargo build --locked --target x86_64-pc-windows-gnu -p openplayer --features custom-protocol
npm --prefix apps/desktop/ui run check
npm --prefix apps/desktop/ui run build
npm --prefix apps/desktop/ui run test:ui
python scripts/check-motion.py
python scripts/check-motion-graphs.py
python scripts/compatibility-matrix.py
python scripts/benchmark-motion.py --repeats 5
```

For native Windows use the MSVC toolchain in the README. The GNU commands record the cross-build here. For software GL use the opt-in `gpu_comparison` test with OPENPLAYER_TEST_MEDIA, OPENPLAYER_TEST_EFFECTS, OPENPLAYER_TEST_AUDIT=1 and OPENPLAYER_TEST_PRESETS=1. Run `python scripts/check-smart.py --audit <capture-directory>`. For the separate swatch run create the input using `python scripts/check-smart.py --fixture swatches.mp4`, capture with OPENPLAYER_TEST_SMART=1 and check with `python scripts/check-smart.py --check <swatch-directory>`.

## Remaining scope

Native MSVC/WebView2 operation, physical adapters, display switching, driver quality and signal validation, external plugin execution, working GPU Motion on newer mpv, thermal behavior, Windows collector and matched benchmarks remain open. Fixed Motion can soften output or miss deadlines and does not guarantee arbitrary VFR fidelity. A positive extension response cannot confirm AI processing. Commercial reference sites that the proxy blocked are listed in the audit. No installer from the owner is needed for the code and automated checks above.
