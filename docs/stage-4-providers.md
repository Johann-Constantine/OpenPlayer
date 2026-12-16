# Stage 4 follow-up · OpenPlayer Smart Enhance and video processing

The owner reported the previous work through `66fe019` checked and passed. The results here concern the subsequent implementation. Windows 11 x64 remains the target. These changes leave the launcher and nine-stage plan intact. New processing starts off and requires no account, remote service or new runtime installation.

## Use Smart Enhance

Click **Smart Enhance** in the playback header. Click again to remove the entire pass. The button never opens Settings. On smaller windows look for the sparkles icon. Hover or check the status in **E** to distinguish a saved request from running processing. A pending or unavailable request has a warning-colored outline.

Open **Settings → Advanced → Video enhancements → OpenPlayer Smart Enhance** or choose **E → Adjust Smart Enhance**. Changes are local. Edits while off stay off. Reset restores the following levels without changing the switch.

| Control | Default | Effect |
|---|---:|---|
| Overall intensity | 78 | Mix amount. Zero removes the hook. |
| Sharpening | 38 | Local detail gain |
| Detail threshold | 18 | Suppress small residuals |
| Sampling radius | 45 | Diagonal reach before edge adaptation |
| Texture sensitivity | 55 | Variance-based suppression in flat areas |
| Edge protection | 74 | Reduce radius and gain near strong gradients |
| Dark detail | 40 | Increase detail gain in dim textures |
| Adaptive saturation | 32 | Prefer less saturated colors |
| Midtone contrast | 42 | Strength of the S-curve |
| Luminance | −4 | Signed midtone adjustment, −50 to 50 |
| Shadow protection | 75 | Taper near black |
| Highlight protection | 85 | Taper near white |

All other levels run from 0 to 100. The levels are specific to this independent implementation. The [research record](stage-4-research.md) documents the Android version difference, mathematical choices, upstream evidence and licensing.

**Only for this file** takes priority over global settings. **E → Saved profiles** includes the saved levels and enabled state. Selecting Original turns processing off while retaining the Smart levels. Turning Smart off leaves an active compatible preset in place. Hold **B** to bypass the entire stack temporarily. In the paused SDR drawer **Compare Smart Enhance** preserves the other stages on both sides. **Compare paused frame** compares the whole stack against Original. The divider uses two captured GPU window images. Software fallback and changed frames are rejected.

Smart runs on progressive or deinterlaced SDR through the existing shader guard. It follows plane cleanup and optional bilateral denoising and precedes Anime4K MAIN scaling. Use it alone first. It can accompany native scaling, debanding, chroma, dither and the existing SDR presets. Detail-heavy combinations need visual review. Stacking the other adaptive sharpener is rejected. HDR, unknown transfer and wide gamut retain Stage 3 mapping. The guard reserves two additional source-sized RGBA16F planes for admission and can remove Smart under pressure. The HUD retains the request after a reduction.

## Current processor support

[Stage 4.2](stage-4-2.md) supersedes the isolation, NV12-only, 2× and 640×360 restrictions described below. See [current combinations](enhancement-stacking.md), [GPU Management](gpu-management.md) and [Frame Generation](frame-generation.md). Smart Enhance settings above remain applicable.

## Experimental processors at b24d479

**E → Video processing** offers separate upscaling, HDR and motion choices. Test one at a time. Turn off Smart first. The isolated path suspends the shader preset and restores it when the provider is turned off. There is no automatic RTX, AMD or CPU fallback chain. Use **E → Advanced → Live signal** for the currently loaded build, device match, decoded size, post-filter size and color, fitted area, display transfer and cadence.

| Selection | Admission and behavior | Verification |
|---|---|---|
| Standard D3D11, RTX Video SR, Intel VSR | Progressive 8-bit SDR, matching active D3D11 adapter, direct D3D11VA NV12, explicit enlargement | Integrated. Native vendor activity and paired scaling capture pending |
| RTX Video HDR | Separate NVIDIA request on a confirmed active HDR output with Windows HDR on, no mirroring and Stage 3 permission for PQ | Integrated. Physical HDR verification pending |
| Motion → 2× on AMD | Matching AMD renderer, direct D3D11VA NV12, mpv AMF FRC, up to 1920×1080 | Conditional integration. Native AMF output pending |
| Motion → 2× with Software decoder | FFmpeg motion compensation, progressive YUV420P from 32×32 to 640×360 | Live cadence verified on a small fixture. A generated midpoint verified separately |
| NVIDIA FRUC, DLSS 5 lighting and color | No compatible verified interface here | Blocked. [Requirements and evidence](stage-4-research.md) |

All experimental paths require gpu-next/D3D11, known progressive 8-bit SDR, power and budget checks. They preserve Main 10 and native HDR by declining incompatible inputs. Memory admission reserves decoded, processing and fitted surfaces against half of remaining local budget or 256 MiB if unknown. These are estimates. No device selection, driver toggle or Windows HDR toggle is changed.

### Evidence and recovery

* The runtime checks `option-info/vf/choices`. The actual renderer LUID from mpv's D3D11 initialization must match a non-remote hardware adapter from DXGI for GPU providers. A display vendor alone cannot establish the match. Missing data leaves those requests unavailable.
* Only `@openplayer-v4` is owned. An unknown existing user filter list blocks activation because it may hide a second scaler or rate conversion. Other entries and deinterlacing remain untouched. Bypass, stop, file replacement and recovery remove the owned entry. The Stage 3 reconciliation handles synchronous rejection. Delayed failures are latched until Retry or a changed selection or file.
* Scaling uses pre-filter decoded dimensions, visible crop, rotation and the aspect-fitted rectangle from OSD margins. The minimum axis ratio is truncated to thousandths and limited to 4× and 8192 pixels per axis. A 640×360 frame fitted to 1280×720 requests 2×. No enlargement runs at or below 1×. Resizing requires 300 ms of stable request. A display change drops processing for re-evaluation.
* The first three seconds of startup and filter negotiation use verbose logging, coordinated with screenshot diagnostics. The player keeps only typed provider evidence and returns to warning level on the event pump. **Requested** is provisional. **Driver accepted** requires the matching positive extension message. **Unknown** covers inconclusive activity, including successful size change without a positive message. **Failed** covers driver rejection, disabled filter, invalid output or repeated timing misses. No automatic Verified badge is awarded.
* Vendor comparisons offer **Compare with standard scaling**. Both passes require the same source, paused timestamp, exact-seek playback restart, equal calculated processor dimensions and unchanged geometry. A failed synchronization or GPU readback cancels the pair. The control path attempts restoration even on failure. A difference alone cannot certify the vendor algorithm.
* The HDR experiment keeps source policy separate from the post-filter signal. PQ requires the accepted extension plus PQ/BT.2020 output. The display peak comes only from the existing Stage 3 policy. Missing confirmation times out. Repeated explicit SDR target readings trigger recovery. The PNG divider is unavailable for HDR and temporal processing.

### Motion timing

Original is the default. Exact supported doubles include 24000/1001 → 48000/1001, 24 → 48, 25 → 50, 30000/1001 → 60000/1001 and 30 → 60. Require 1× playback, sufficient display refresh and at least 800 ms of stable measured cadence. There is no 24 → 60 conversion. Playback speed, pitch, audio and subtitle timing settings are unchanged. Subtitles are composited downstream. No export or disk cache is involved.

FFmpeg uses MCI with frame-difference cut detection. Its two-frame lookahead represents about 83 ms at 24 fps before processing cost. mpv flushes filter history on seek. Detected seeking, buffering, format changes and device loss trigger re-evaluation or removal. The monitor checks position progress, A/V offset, drops and post-filter cadence separately. Two consecutive bad half-second samples disable the filter. Cadence gets three seconds of playing time to clear mpv's 100-frame average. A stable average cannot rule out all VFR segments, repeated frames or telecine. No per-frame generation counter or end-to-end latency is inferred. Hard cuts and flat holds were tested. Mixed-cadence animation, long discontinuities, subtitle sync and difficult cuts need further review.

## Observed results

The Linux cloud host cross-built a Windows GNU x64 debug executable with the production frontend. Wine ran Win32 tests with the launcher DLL `v0.42.0-269-gafd386480`, SHA-256 `0cdea144d82472c0fa7b74e6184d30cbea123d2bcad9f4f8dec9bded4fccb62a`. The host library was mpv 0.40.0. The browser suite simulates Tauri IPC. No physical Windows laptop, NVIDIA/Intel/AMD video processor, WebView2 session, MSVC release or HDR panel is represented by these measurements.

| Check | Observation |
|---|---|
| Workspace | 29 ordinary Rust tests passed. Formatting and Clippy with warnings denied passed on host and Windows target |
| UI | TypeScript and production Vite build passed. 29 Chromium tests passed, including restore, overrides, named profiles, zero, reset, comparison labels, bypass and failed activation |
| Windows under Wine | 8 hardware, 22 playback and 3 desktop tests passed, with the desktop test repeated for short bypass, sustained motion and Smart pass timing |
| Source and motion | 320×180 24 fps clip with audio and null outputs reached 48 fps, retained 8.0 s duration, and returned to 24 after removal. Sampled absolute A/V offset below 1 ms on both libraries. No wall-clock audio latency claim |
| Win32 motion | Actual software-rendered D3D11 playback admitted CPU motion. Short hold-to-bypass returned to baseline. A sustained run encountered repeated drops, restored baseline and stayed off through three additional checks. Performance varied across runs |
| Midpoint | FFmpeg 7.1.5 produced centers 63.514, 67.514 and 71.514 pixels at 0.166667, 0.187500 and 0.208333 s. Midpoint luma MAE against known motion was 0.000 versus 6.044 for blending. A flat hold and hard cut had no intermediate fade |
| Win32 Smart | Actual D3D11 pass name observed. Ten software renderer samples on a 320×180 fixture fitted to 579×326 gave total fresh pass p50 21.52 ms, p95 and p99 32.00 ms. These include other passes and cannot predict laptop performance |
| D3D11 scale probe | Direct test requests for standard, NVIDIA and Intel scaling were accepted then disabled by mpv after output failed on Wine. Size stayed 320×180. This is negative evidence. The normal hardware gate prevents such a request on an unmatched device |
| SDR window images | 17 real gpu-next OpenGL configurations at the same paused second with subtitles. Original was byte-identical across the set. Smart-only, detail-only, color-only, Cinema and web combinations differed. Isolated bypass retained the other filters. With deband, low-bit output can vary between redraws |

### Visual checks

The [synthetic fixture](../scripts/check-smart.py) tests the direction of change suggested by the owner's images. It contains no owner media. Both images are 640×360 captures of the same 320×180 frame and subtitle. The checks use encoded RGB samples, not calibrated nits.

| Original | OpenPlayer Smart Enhance |
|---|---|
| ![Synthetic original swatches](stage-4/smart-original.png) | ![Enhanced synthetic swatches](stage-4/smart-enhanced.png) |

* The dark blue-gray patch moved from 69.7 to 58.3 in weighted luma. Near-black moved from 20.0 to 17.7 and near-white from 246.7 to 247.0. Neutral gray remained neutral.
* Mean maximum minus minimum RGB channel increased from 165.1 to 173.8 for gold, 136.6 to 151.5 for red and 50.3 to 57.9 for purple. Thresholded line positions matched across six higher-contrast patches.
* On testsrc2, 89,565 of 691,200 RGB samples changed at default levels, mean absolute difference 0.392 on a 0–255 scale. Detail-only and color-only changed 49,591 and 88,783 samples respectively. An earlier version reduced saturation on vivid bars. Limiting luma shift before boosting chroma corrected that behavior.
* A precise match to MX Player 3.7.1 remains unmeasured. It would need an authorized original clip, timestamp, aligned lossless on/off frames, display conditions and a short motion sequence. No transfer of proprietary code, weights or binaries is needed.

## Reproduction and rollback

Use the [Windows pull, rebuild and launch commands](stage-4.md#windows-11-owner-acceptance). On AC power, start with Original and one small progressive 24 fps SDR clip.

1. Click Smart Enhance, pause, press E and compare Smart off/on. Adjust one setting, resume, toggle twice and hold B. Check tracks and timing. Turn Smart off.
2. For a separate scaling check, use a 640×360 source fitted to 1280×720 on the already active matching device. Try Standard, turn it off, then try one matching vendor. Record Live signal and compare with standard scaling. Skip unavailable paths. Leave driver settings untouched.
3. For a separate motion check, use a 320×180 clip with software decoding. Select Motion 2× and watch the post-filter estimate settle while listening for sync. Stop on drops or drift. Return to Original and restore the prior decoder.
4. Reserve HDR for a confirmed HDR display already configured in Windows. Check the actual output with suitable external equipment. Keep large stacks and neural experiments off the laptop.

**Rollback** — Choose Original in E or disable enhancements. A per-file selection overrides global preferences. Reset current clears that scope. If startup is affected, run `$env:OPENPLAYER_SAFE_MODE = '1'` then `.\Start-OpenPlayer.cmd` in PowerShell. Close the player and use `Remove-Item Env:OPENPLAYER_SAFE_MODE` to clear the override.

### Development checks

Run in the repository root. Cross-target commands require the GNU toolchain. On Windows use the MSVC commands linked above.

```sh
cargo fmt --all --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
npm --prefix apps/desktop/ui run check
npm --prefix apps/desktop/ui run build
npm --prefix apps/desktop/ui run test:ui
cargo clippy --locked --target x86_64-pc-windows-gnu --workspace --all-targets --features openplayer/custom-protocol -- -D warnings
cargo build --locked --target x86_64-pc-windows-gnu -p openplayer --features custom-protocol
cargo test --locked --target x86_64-pc-windows-gnu --no-run --workspace --features openplayer/custom-protocol
python scripts/check-motion.py
```

Use the [native fixture variables](../README.md) for ignored tests. `live_motion` needs a 320×180 24 fps YUV420P file with audio at least eight seconds long. Run `cargo test -p openplayer-playback live_motion -- --ignored --nocapture`. For the Win32 video-only smoke test, set `OPENPLAYER_TEST_MOTION=1` for bypass or `sustained` for deadline and recovery checks. Its test policy supplies 60 Hz. For Smart pass timing use `OPENPLAYER_TEST_EFFECTS` with a temporary directory, `OPENPLAYER_TEST_EFFECT=smart` and `OPENPLAYER_TEST_PASSES=1` instead.

To reproduce the swatches on a disposable X11 test display, set `OPENPLAYER_MPV_DLL` to a trusted local libmpv and use a fresh directory.

```sh
work=$(mktemp -d)
python scripts/check-smart.py --fixture "$work/stripes.mp4"
OPENPLAYER_TEST_MEDIA="$work/stripes.mp4" OPENPLAYER_TEST_SMART=1 \
OPENPLAYER_TEST_SUB="$PWD/docs/stage-4/fixture.srt" OPENPLAYER_TEST_EFFECTS="$work" \
cargo test -p openplayer-playback gpu_comparison -- --ignored --nocapture
python scripts/check-smart.py --check "$work"
```

### Implementation map

* Playback code in `crates/playback/src` covers native messages and lifecycle in `lib.rs`, provider planning and ownership in `providers.rs`, typed options in `effects.rs` and `smart.rs`, admission in `enhancement.rs`, transaction recovery in `presentation.rs` and aligned capture in `compare.rs`. The new GLSL file and provenance are in `crates/playback/shaders`.
* `apps/desktop/src/windows_app.rs` joins the renderer and display policy. The desktop UI uses `main.tsx`, `enhancements.ts`, `Enhance.tsx`, `Settings.tsx`, `SmartEnhance.tsx` and `enhance.css`.
* Checks live in `providers/tests.rs`, the playback module tests, `tests/common/cases.rs`, `windows_smoke.rs`, `hud.spec.js` and the two Python fixture scripts. No new application dependency or licensed vendor redistribution is involved.
