# Stage 4.3 settings audit

## From a click to a frame

[Enhance](../apps/desktop/ui/src/Enhance.tsx) and [Processing](../apps/desktop/ui/src/Processing.tsx) edit the [profile library](../apps/desktop/ui/src/enhancements.ts). An enabled profile creates typed effects and processing requests. The desktop checks media generation and tracks the command ticket. Native validation, display state and the installed filter determine effective processing. A delayed response for another file or older ticket cannot supply comparison state. Pending, failed and unconfirmed states have their own explanations. Snapshot details belong to a particular request.

Global, per-file (SHA-256 of the local path, up to 128 entries) and named profiles (up to 50) use `openplayer.enhancements.v1`. File settings take precedence. Old Motion records merge with defaults. Invalid settings are filtered or return to Original. Built-in effects are reconstructed, custom values retained. Reset current restores Original in that scope. Reset all clears the library after confirmation. Protection and startup GPU are separate preferences. Workload confirmation is transient. The applying marker enables recovery after interrupted application. Holding B temporarily bypasses processing without changing saved levels.

## Picture settings

[Effects](../crates/playback/src/effects.rs) validates ranges and builds the ordered asset list, renderer option map and Smart parameter string. [Presentation](../crates/playback/src/presentation.rs) owns display defaults. The original path restores managed options. Verified shader files can remain cached for the session. Removing a hook stops its processing. Immediate release of driver and shader compiler caches is outside the API.

| Setting | Effective behavior | Evidence and limits |
|---|---|---|
| Original, Anime, Cinema, Low-bitrate, Custom, efficiency choice | Rebuild the selected preset, edit individual stages in Custom. Original disables processing. | Browser profile tests and paired preset renders. Source size and output fit affect visible changes. |
| Upscaler | Off, Anime4K S, Fast A/B/C or FSRCNNX. One neural expansion stage. | Paired S, A, B, C and FSRCNNX renders. Fitted enlargement controls admission. |
| Restore and denoise | Separate MAIN passes. Fast profiles own restoration and Fast C owns denoising. | Preset and isolated denoise captures, duplicate stage guards. |
| Final scale, chroma | Display default, bicubic, spline36, EWA Lanczos or LanczosSharp. Chroma automatic, bicubic, spline36 or Krig. | Resampling only where needed. FSRCNNX + Krig rendered together on software GL. Inspect native chroma alignment separately. |
| Deband 0–96, grain 0–64 | Nonzero threshold enables mpv debanding. Grain belongs to that stage. | Preset and deband captures. Grain without deband rejected. |
| Antiring 0–100 | Normalized `scale-antiring` where the chosen kernel supports it. | Option and Cinema preset coverage. A 1:1 image can be unchanged. |
| Dither | Automatic, ordered or fruit | Quantization depends on source, renderer and target precision. Ordered capture. Native output precision pending. |
| Adaptive sharpen 0–100 | Zero removes the OUTPUT hook. Nonzero sets curve height divided by 100. | Captured alone and with Smart. Combined sharpening can create halos. Existing Wine guard retained. |
| Provider and HDR | Off, Standard, RTX SR, Intel VSR, RTX HDR, RTX SR + HDR, fixed Motion. HDR suspends SDR stages. | Filter strings, surface admission, dimensions, metadata and extension evidence have separate tests. Vendor effect and scanout pending. |
| GPU preference and decoder | Resolve automatic, power or explicit device at startup. Software and D3D11VA change the eligible surface paths. | Adapter resolver and Windows smoke tests under Wine. Physical multi-GPU test pending. |

## Smart Enhance

The playback switch recalls the existing values. Zero intensity omits the hook. [Smart](../crates/playback/src/smart.rs) maps each integer to `ops_<name>` in the [single MAIN shader](../crates/playback/shaders/OpenPlayer_Smart_Enhance.glsl). All ranges are 0–100 except luminance (−50 to +50). Positive detail is gated by texture and edge strength, so a flat area need not change. Increasing threshold suppresses small detail. Higher protection reduces adjustment near an endpoint.

The table reports changed RGB channel samples out of 691,200 versus the default Smart frame. Each case changed one parameter. The 640×360 controls decoded identically. Run `python scripts/check-smart.py --audit <capture-directory>` after the GPU comparison test with `OPENPLAYER_TEST_AUDIT=1` on a 320×180 SDR testsrc2 fixture. Counts vary by build, timestamp and driver.

| Parameter | Default → test | Shader operation | Changed samples |
|---|---|---|---:|
| intensity | 78 → 20 | final blend | 78,828 |
| detail | 38 → 90 | Laplacian gain | 43,049 |
| threshold | 18 → 95 | detail dead zone | 26,104 |
| radius | 45 → 95 | diagonal sample spacing | 7,524 |
| texture | 55 → 0 | local variance gate | 2,284 |
| edges | 74 → 5 | gradient-dependent gain and radius | 30,080 |
| dark | 40 → 100 | dark detail adaptation | 5,333 |
| saturation | 32 → 95 | bounded chroma gain | 41,631 |
| contrast | 42 → 0 | midtone S-curve | 90,375 |
| luminance | −4 → 30 | signed midtone shift | 83,763 |
| shadows | 75 → 0 | low-end protection | 7,972 |
| highlights | 85 → 0 | high-end protection | 5,908 |

Separate synthetic swatches passed the line-position checks. Dark and bright endpoint luma moved 20.0 → 17.7 and 246.7 → 247.0. Red channel spread (maximum minus minimum RGB component on the red patch) increased from 136.6 to 151.5. These measurements establish an effect on the fixture. They do not establish perceptual superiority.

## Timing and resources

[Processing validation](../crates/playback/src/motion.rs) → [provider plan and graph](../crates/playback/src/providers.rs) → [optional VS graph](../crates/playback/src/motion.vpy) or [display interpolation](../crates/playback/src/display_motion.rs).

| Setting and default | Consumer and validation |
|---|---|
| Engine Auto | Eligible direct AMD 2× or FFmpeg. Explicit engines use their own dependency and format checks. Missing runtime and fallback tests. |
| 2×, custom 60.000, maximum 120, adaptive rate off | 2–6×, 24.000–360.000 in 0.001 steps or display divided by playback speed. Maximum 24–360. Native rate tests plus live 48 → 59.94 → 48. Explicit AMF enforces 2×. |
| Auto height | 180/270/360/540/720/1080 bounding caps or cadence-aware CPU size and 720 external cap. Filtered dimensions tested live. AMF uses native size. |
| Balanced quality | FFmpeg HEXBS/OBMC or EPZS/AOBMC/VSBMC. AMF search, MVTools block/pel and NVOF flow setup are engine-specific. RIFE uses a fixed model. Graph and argument tests, only FFmpeg executed. |
| Scene threshold 10, range 1–50 | FFmpeg fdiff, RIFE SCDetect divided by 100, MVTools thscd1 multiplied by 40, NVOF scene block limit. AMF manages cuts internally. No separate sensitivity slider without an independent parameter. |
| Vulkan default, CUDA 0 | Explicit 0–15 ordinals passed to RIFE or NVOF. RIFE stores ordinal + 1 to reserve zero for default. Contract tests only. |
| GPU Motion off, scale 50, trace steps 3, strength 0 | Renderer options use 50–100% scale, 0–16 steps and −95 to +100% strength. Interpolation and sync are restored together. Option tests and unsupported-runtime path. No active pass on the pinned DLL. |
| Automatic protection | Warning and manual choices modify confirmation and sustained-pressure windows. Runtime reductions are separate from saved settings. Monotonic recovery tests. |

The browser tests exercise representative edits, toggles, legacy defaults, per-file/profile changes, reset, reload and stale updates using simulated IPC. They do not exercise every range endpoint on every physical backend. [Hardware testing](STAGE_4_3_HARDWARE_TESTING.md) covers remaining cases.
