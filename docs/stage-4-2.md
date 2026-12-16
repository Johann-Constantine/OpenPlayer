# OpenPlayer Stage 4.2 engineering report

Baseline [b24d479](https://github.com/Johann-Constantine/OpenPlayer/commit/b24d4795a31bf51c376191103a53c5740435f35e). Windows 11 x64 remains the primary target. The owner validated the prior Smart Enhance and playback implementation. This report separates that feedback from testing of the new work. Stage 5 has not started.

## 1. Summary

The desktop can request a GPU, distinguish renderer evidence from monitor attachment, admit 10-bit SDR scaling, run compatible processor and shader stages together, and configure real motion interpolation. FFmpeg is the directly exercised interpolation path. RIFE is an opt-in external Vulkan integration awaiting runtime validation. Physical RTX operation and genuine DLSS 5 lighting isolation remain open.

## 2–5. GPU recognition, management, RTX Video SR and precision

**🟡 Implemented, physical verification pending.** The previous code required a single exact renderer log line and categorically rejected the owner's P010 Main10 input. This explains a deterministic format failure on such input. Without an original diagnostic trace it does not establish whether Intel rendered, the device match failed, the image was too small on screen, or the extension was rejected.

[GPU Management](gpu-management.md) independently reports inventory, requested preference, renderer evidence, direct decode inference and display. DXGI priority or manual selection applies to the next launch. The current session remains untouched. No Windows graphics preference, driver configuration or display mode is changed. On a hybrid system an Intel-connected panel can display an NVIDIA-rendered video.

D3D11 scaling retains NV12 or requests P010 for compatible 10-bit SDR. The planner checks the actual decoded surface, independent of HEVC Main10, AV1 10-bit or VP9 Profile 2 labels. After negotiation it checks P010 and transfer, primaries, matrix and range, with fallback on mismatch. No forced NV12 conversion. Native HDR10 and HLG retain their previous mapping. RTX HDR conversion and the combined SR/HDR experiment accept NV12 SDR only. No user-facing vendor quality control is invented.

**Evidence levels.** Requested, Available and Initializing describe negotiation. Standard D3D11 dimensions can be confirmed. Driver acceptance, changed dimensions or a measured rate alone leave vendor processing or generated image identity unconfirmed. Unsupported input, unavailable device/runtime, failure, temporary reduction, automatic disable and bypass have separate paths. An accepted extension does not establish that the driver used its neural implementation.

## 6–9. Combinations, motion providers and research

* [Compatibility matrix and protection](enhancement-stacking.md) covers surface ordering, HDR separation, high-load confirmation, manual override, memory limits and latched recovery. Smart Enhance keeps the original shader, 12 controls and persistence. Standard scaling comparisons preserve the other hooks. The Smart-only comparison preserves the selected scaler.
* [Frame Generation](frame-generation.md) covers Original, 2–6×, custom and display cadence, maximum FPS, FFmpeg cut sensitivity and adaptive compensation, AMD AMF and explicit RIFE. An unsupported combination leaves a reason. Auto never silently substitutes another technology under a vendor name.
* [Direct upstream comparison, release checksums and provider evaluation](stage-4-2-research.md) documents all three histories and the two supplied ZIP comparisons. SM86 ships a game proxy and restricted kernel packs. Its public tree lacks the advertised C++/CUDA backend. No standalone video API was verified.
* **🔒 NvOFFRUC integration blocked.** Dedicated optical flow is promising on Ampere. The current SDK package, redistribution rights and a pre-subtitle texture interface remain unverified. The existing embedded player cannot directly register decoded frames with FRUC. No game interception was installed.

## 10–11. Genuine lighting and color

**🔬 Inconclusive.** [Graph and interface findings](dlss5-lighting-research.md) trace controls into shared features and a single RGB residual in an independent single-frame reconstruction. This evidence cannot settle all proprietary temporal architectures. No authorized separate lighting, shading or color transform was found. No model weights were extracted. A transformation estimated from aligned output would require separate owner approval.

## 12–15. Implementation and release boundaries

| Status | Scope |
|---|---|
| ✅ Implemented and verified within test scope | Typed scheduling, profile and shortcut behavior, hybrid selection simulations, real FFmpeg output and timing, shader comparison, Windows cross-build and Wine playback |
| 🟡 Physical verification pending | Windows DXGI device selection, hybrid handoff, P010 processor output, vendor SR, HDR, combined RTX negotiation, AMF and actual display behavior |
| 🧪 Experimental | External RIFE graph with user-provided VapourSynth, Vulkan plugin and weights. Graph wiring simulated. Native execution and quality unknown. |
| 🔒 Blocked | Direct SM86 reuse, FRUC and genuine NR extraction require missing source, approved interfaces or runtime permissions |
| ❌ Unsupported in this implementation | HDR through SDR hooks, dual enlargement, simultaneous independent motion and D3D11 processing graphs, cross-adapter compute selection and arbitrary filter scripts |

No new bundled binary dependency. Upstream wrapper, model and binary rights are independent. Review [licenses and source pins](stage-4-2-research.md) before distribution. No vendor runtimes, private media, archives, APKs, personal images or machine configuration committed.

## 16–17. Automated evidence and measurements

The cloud host is Linux. Wine used the existing Windows DLL v0.42.0-269-gafd386480. Its software D3D11 environment does not validate a physical NVIDIA GPU. All videos and rendered comparisons below used synthetic fixtures.

| Check | Result |
|---|---|
| Cargo workspace, locked and offline | 34 passed, three opt-in playback tests exercised separately. Includes hybrid, missing, ambiguous, remote and software identity, format gates, requested enlargement pairs, dual acknowledgements, workload override, pressure, presentation rollback and fractional scheduling. |
| Formatting and lint | cargo fmt check, host and x86_64-pc-windows-gnu workspace Clippy with all targets and warnings denied passed. |
| Desktop | TypeScript and Vite production build passed. Windows x64 GNU debug build with custom-protocol linked. MSVC and WebView2 still require native testing. |
| Browser with simulated Tauri boundary | 31 Playwright passes. Includes fullscreen, file changes, keyboard bypass after a checkbox, storage, Smart + motion/scaling, combined RTX controls and privacy-safe diagnostics. |
| Host libmpv 0.40.0 | Two isolated runs of 26 passes each with real playback and local/loopback lifecycle. GPU comparison ran separately. |
| Wine | 9 hardware, 26 playback and 3 desktop passes. A Win32 child window, explicit adapter selection and LUID/PCI match, rescan, decoder switch, pause, PNG, deband + motion and bypass were exercised. |
| Software OpenGL gpu-next | 17 paired captures. All 17 enhanced images differed from Original. All restored Original PNGs were byte-identical. No change to the Smart shader source. |
| RIFE | Simulated Python graph calls for 8- and 10-bit input, 24000/1001 → 60000/1001 timestamps, scene threshold and output format. No installed Vulkan device or trusted external RIFE runtime available for inference. |

**Live timing.** A 24 fps eight-second YUV420P fixture ran at 48.000 and 59.940 estimated filter fps. Windows DLL under Wine sampled absolute A/V offsets of 0.004 ms and 9.405 ms respectively. The latter used adaptive compensation at 60000/1001 and a 12% cut threshold after a file switch. Duration stayed eight seconds. One host test run overlapping other builds and browser tests measured 266.6 ms at the higher rate and failed the 100 ms assertion. The next two isolated host runs passed unchanged with absolute offsets below 0.01 ms at both sample points. These are point samples with null audio output. Real-time headroom and end-to-end latency remain hardware-dependent.

**Image and workload evidence.** The moving patch midpoint in the FFmpeg fixture had zero mean absolute luma error against expected translation, versus 6.044 for a blend. Hard cuts and holds passed at 48, 60000/1001, 60, 72, 96, 120 and 144 fps. This does not establish natural-scene accuracy. One Wine run measured initial inventory and topology at 427.09 ms, repeated topology scans averaging 34.96 µs and a paused scaler change at 7.58 ms. No physical VRAM, power, thermals, generated/repeated count, scanout or vendor throughput claims.

For reproduction see [workspace test setup](../README.md#verify-phase-1) and [fixture instructions](stage-4.md). Run `python scripts/check-motion.py` separately. Use a short 320×180 24 fps YUV420P clip with audio for live_motion, a silent equivalent for windows_smoke and a separate PQ sample for local_playback_lifecycle. Set OPENPLAYER_TEST_ADAPTER=1 for the explicit first local adapter test, OPENPLAYER_TEST_MOTION=1 for the short bypass check and OPENPLAYER_TEST_PRESETS=1 for the renderer fixture. Avoid overlapping timing tests with builds.

## 18. Remaining physical tests

Use AC power and short clips. Start with standard scaling and one effect. Check Windows 11 internal SDR, Optimus, then an external display and hot-plug. For vendor scaling test 480p → 720p/1080p, 720p → 1080p/1440p, 1080p → 1440p/1600p panel/4K. Fitted 16:9 output on a 2560×1600 display is about 2560×1440. Check NV12 first and then P010. Confirm color, clock, recovery and driver activity independently. Leave combined HDR, full-resolution neural processing and extended load tests for suitable hardware. Do not enable multiple costly providers automatically.

## 19. Windows PowerShell 5.1 update and launch

Close OpenPlayer. These commands use the checkout path previously shown on the owner's PC, preserve local changes and stop on build errors. See [prerequisites](../README.md#build-on-windows-11-x64).

```powershell
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $env:USERPROFILE 'OpenPlayer\OpenPlayer')
git switch main
if ($LASTEXITCODE) { throw 'Cannot switch to main' }
git pull --ff-only origin main
if ($LASTEXITCODE) { throw 'Fast-forward failed. Keep local work and inspect git status.' }
git log -1 --oneline
rustup toolchain install stable-x86_64-pc-windows-msvc
if ($LASTEXITCODE) { throw 'Rust toolchain installation failed' }
npm.cmd --prefix apps/desktop/ui ci
if ($LASTEXITCODE) { throw 'Dependency installation failed' }
npm.cmd --prefix apps/desktop/ui run build
if ($LASTEXITCODE) { throw 'UI build failed' }
cargo +stable-x86_64-pc-windows-msvc build --locked --release -p openplayer --features custom-protocol
if ($LASTEXITCODE) { throw 'Windows build failed' }
.\Start-OpenPlayer.cmd
```

The existing launcher reuses a configured DLL or provisions its pinned, checked archive if needed. RIFE is optional and disabled by default.

## 20. Short owner acceptance checklist

- [ ] Open a short SDR sample. Check installed GPUs and active renderer in Hardware. If needed choose RTX 3060 and relaunch normally. Confirm selection and actual renderer independently.
- [ ] Enlarge a 720p NV12 clip and try standard scaling then RTX SR. Pause for the standard divider. Record the reason and driver indicator if available.
- [ ] Repeat with a short Main10 SDR file. Verify P010, unchanged transfer and range, then toggle Smart and hold B. Ensure audio and tracks stay intact.
- [ ] Select Software and a tiny 24 fps clip. Try FFmpeg 2×, pause, seek, resume and return to Original. Watch drops and A/V offset. Restore the preferred decoder.
- [ ] If a request fails, use Advanced → Diagnostics → Copy diagnostics. No private media required.
