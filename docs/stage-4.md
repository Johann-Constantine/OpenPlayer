# Stage 4 • Video enhancements

Windows 11 x64 is the target. The Stage 3 display policy and launcher remain in place. This is an **implementation checkpoint**. Physical acceptance is open. [Research and vendor gates](stage-4-research.md) · [Source inventory and licenses](../crates/playback/shaders/README.md) · [Master checklist](../CHECKLIST.md).

The [provider update](stage-4-providers.md) records the owner’s acceptance of the earlier work, the independent OpenPlayer Smart Enhance pass and the opt-in D3D11 and motion tests. The original benchmark tables below cover the earlier preset implementation.

## Using the player

Press **E**, click the layers pill, or right-click and choose **Video & shader profile**. The drawer stops above the timeline. **Original** starts with the existing display profile and no Stage 4 processing. Selecting another preset applies it locally. Turning off the master switch preserves that selection. Hold **B** for a temporary bypass, release to restore. Both shortcuts can be remapped.

| Preset | Efficient | Balanced |
|---|---|---|
| Anime | Anime4K CNN x2 S, native deband threshold 20 | Official Fast B chain with native threshold 32 |
| Cinema | Spline36, bicubic chroma | EWA Lanczos, spline36 chroma, 0.30 scaler antiring |
| Low-bitrate | Native deband 32 | Native deband 48, Anime4K bilateral mean and EWA LanczosSharp |
| Custom | Start from the current choices and edit supported stages independently | No synthetic quality or global strength setting |

Cinema adds no denoising or artificial grain. Effective differences depend on scaling and content. On native-size animation prefer Original if gradients are clean. For enlargement try S first. Use Fast A on blurry SD line art, B on mildly degraded 720p and C for downsampled material needing denoise. Inspect ringing, softened texture and changed fine lines. Fast uses M and S models with upstream conditional pre-downscalers. These internal passes form one upscaler. Higher-cost VL chains are outside this checkpoint.

**Only for this file** creates a local override from the current selection. Unchecking it deletes the override. Keys are SHA-256 of the local queue path, so moves or different path spellings can change the match. Streams have no file key. At most 128 overrides and 50 named profiles are retained. **Saved profiles** saves the current state or applies a saved snapshot. Select one and enter a distinct name to duplicate or rename it. Reset current restores Original in the current scope. Reset all requires confirmation and clears saved enhancements, leaving display and playback settings intact.

**Compare paused frame** captures the same paused SDR frame twice with the same player, decoder and display settings. mpv renders one window PNG with Original and another with the effective configuration. The app checks generation, timestamp, pause, geometry and PNG dimensions, monitors errors and rejects reported software fallback. A unique temporary directory holds the captures during the request. The app deletes the files after reading, clips the actual images in WebView2 and revokes their URLs on exit. Frames are local and may remain in temp storage after a hard crash. Drag across the middle of the picture or use the arrow keys. Double-click to center, use Escape to dismiss. Resume, seek, resize or opening a menu dismisses the split. The live comparison is sequential B bypass. A continuous dual live render would add work to every frame. Unsupported GPU readback leaves B available. Window captures are limited to 8,847,360 pixels. Hard subtitles are part of source imagery. Separate tracks stay in mpv composition. The Tauri HUD is outside both captures.

## Registry and compatibility

The Rust registry in [effects.rs](../crates/playback/src/effects.rs) maps closed enum IDs and bounded controls to native properties and reviewed shader sources. [Admission and measurement](../crates/playback/src/enhancement.rs) precede the [presentation transaction](../crates/playback/src/presentation.rs). No user paths, shader source, external runtimes, extra engines or general-purpose plugin interface enter via IPC. There are no new Cargo or npm dependencies. Selected GLSL sources are extracted on demand, checked against compiled source bytes and reused by path. The only shader tuning substitution is the upstream curve_height constant. Rebuilding with replacement source is supported.

| IDs | Stage and contract | Compatibility and cost |
|---|---|---|
| scale.bicubic, spline36, lanczos, sharp | Native final resampling to the fitted video area. Antiring 0–100 maps to 0–1 | Compatible with native deband, chroma and an upstream prescaler. EWA Sharp plus adaptive sharpen can be redundant and increase halos. Equal sizes and some kernels skip operations. |
| chroma.bicubic, spline36, krig | Native or KrigBilateral chroma reconstruction on horizontally subsampled YUV, including NV12 and P010 | Krig plus EWA is compatible but costs extra passes. Full chroma or RGB bypasses this choice. |
| deband, grain | Native iterative artifact reduction on decoded planes. Threshold 1–96 and grain 0–64. Zero threshold restores prior defaults | Compatible with Anime4K. Grain requires deband. Thresholds can remove intentional texture. |
| denoise, restore | Anime4K bilateral mean or highlight clamp and CNN Soft M at MAIN | Spatial only. Expensive at high resolution. Fast A/B/C and separate restoration conflict. Fast C already denoises. |
| upscale.small, fastA, fastB, fastC | MAIN RGB, both dimensions over 1.2×. Fast modes use more intermediates | Compatible with native cleanup. Only one upscaler slot. 1080p fitted to 2560×1440 qualifies, 1920×1080 output does not. |
| upscale.fsrcnn | FSRCNNX 8-0-4-1 at LUMA, both dimensions over 1.3× | Expensive. Requires YUV. Incompatible with KrigBilateral in this registry. |
| sharpen | Adaptive sharpen at OUTPUT after resize, strength 1–100 sets 0.01–1.00 | Experimental, default off, excluded on Wine. Never selected by a built-in preset. |
| dither.fruit, ordered | Native output quantization | Compatible. Actual use depends on bit depth. Automatic restores mpv defaults. |
| OpenPlayer Smart Enhance | MAIN detail and tone pass, 12 bounded controls | Compatible with SDR presets. Avoid a second sharpener. |
| D3D11 scaling, RTX Video HDR, Motion 2× | One optional filter before the renderer | Isolated opt-ins. See [admission and results](stage-4-providers.md). |
| MX proprietary implementation, DLSS 5 LIGHTING MODE | Unavailable | See [research](stage-4-research.md). |

Actual hook execution and fusion are controlled by gpu-next. The conceptual order is decode and deinterlacing, plane cleanup and reconstruction, MAIN restoration and prescaling, final resize, Stage 3 display conversion, optional OUTPUT sharpen, dithering and overlay composition. The order shown in Advanced is configuration intent. Only sampled pass descriptions provide execution evidence. In particular, conditional helpers may not execute. **Configured** records verified option writes. **Active** requires matching fresh pass evidence for selected shaders or a detected native deband/scaler. It does not certify pixel quality. **Automatically reduced**, **Unsupported** and **Failed** distinguish a partial stack, unmet requirements and renderer failure. The HUD uses Original when nothing optional is applied. A stale, unconfirmed or zero timer is not a speed guarantee.

## Hardware protection and recovery

* Original remains available on any Stage 3 path. The shader presets require a local hardware adapter from the Stage 3 inventory, gpu-next and a D3D11 context, known SDR transfer and non-BT.2020 primaries. HDR and unknown transfers keep Stage 3 handling. No forced adapter. The display adapter does not prove decoder or renderer identity. Thermal sensors, decoder utilization and GPU identity are unknown unless separately established. Hardware inventory includes dedicated and shared capacity. The discovery worker samples IDXGIAdapter3 local process usage and budget on node zero. With uncertain GPU attribution it uses the tightest measured remaining budget.
* The admission estimate counts RGBA16F source and fitted output planes, two of each plus extra equivalents for denoise (2), chroma (3), restoration (8), S (10), FSRCNNX (18), Fast (32) and sharpen (2 output). This heuristic excludes other process allocations. At most half the measured remainder is allocated to the estimate, or a conservative 256 MiB when no reading exists. This is a policy limit, not actual measured shader allocation. Large estimates reduce or bypass. Battery or unknown cadence removes CNN work. Unknown memory or less than 20 ms per source frame reduces heavier networks.
* The source budget uses 1000 divided by the greater available nominal or estimated filtered FPS times playback speed. At 23.976 fps and 1× the interval is 41.71 ms. At 60 fps and 2× it is 8.33 ms. Presentation refresh alone does not define source cadence. Once per second during playback, sum positive last-pass times from a single fresh VO sample, excluding repeated redraws. Nearest-rank p50/p95/p99 cover up to 120 complete samples. These sparse GPU timings do not measure the full decode-to-present interval. The player also checks new decoder and VO drops and absolute A/V drift. No sustained benchmarks run automatically.
* Three consecutive pressured samples (over 80% of interval, at least two new drops per sample, or drift over 100 ms) step down Fast → S → no neural upscale, then standalone restoration, Krig → bicubic, detail/noise filters and finally Original. Pausing, buffering and seeking break the streak. Memory and pressure reductions latch until retry, a new selection or media change. Size, cadence, power, display and source color are reassessed during snapshots. A missing mandatory shader marker across three fresh samples or a reported VO error disables optional processing. The settings transaction attempts a previous compatible state and bounded software fallback. It never restores an enhancement after a bypass failure.
* A local marker protects the first eight seconds of activation. After an interrupted activation the next startup uses Original until re-enabled. For persistent problems set `$env:OPENPLAYER_SAFE_MODE = '1'` before launch. Use `Remove-Item Env:OPENPLAYER_SAFE_MODE` to return to normal in that terminal. An in-process driver crash cannot be caught by property rollback. The guard limits repeat exposure, without providing process isolation.

## Verification record

Tested from the dbe12f3 baseline on a Linux cloud host, Node 24.22.3, Cargo 1.100.1. No physical GPU or laptop benchmark. The Windows launcher DLL matched SHA-256 `0cdea144d82472c0fa7b74e6184d30cbea123d2bcad9f4f8dec9bded4fccb62a` (mpv v0.42.0-269-gafd386480). No launcher changes.

| Check | Observed result |
|---|---|
| Rust | cargo fmt --all --check, locked workspace tests (21 ordinary tests), Clippy all targets with warnings denied on host and Windows, Windows target check and debug PE32+ x64 build with custom-protocol passed. Cross toolchain x86_64-pc-windows-gnu. Native MSVC release remains pending. |
| Frontend | TypeScript, production Vite build, 24 Chromium Playwright tests passed. Simulated IPC covers keyboard, profiles, conflict prevention, recovery, split behavior and small-screen timeline clearance. No actual WebView2 session. |
| Real libmpv | Host 0.40.0 and Windows DLL under Wine passed lifecycle tests including local media, HTTP loopback and PQ metadata. Wine passed 8 hardware, 13 playback and 3 desktop tests, including a Win32 child window, software decode, pause, scaler switch, PNG and display discovery. PQ metadata is not physical HDR presentation. |
| GPU output | Below, 12 configurations on software OpenGL gpu-next with real renderer window screenshots. D3D11 pass names and timing sampled separately under Wine. |

### Aligned picture comparison

FFmpeg testsrc2 H.264 320×180, 24 fps, 1.000 s, YUV420P, synthetic diagonal, gradients, saturated areas, noise, fine detail and [separate subtitles](stage-4/fixture.srt). Fixture SHA-256 `aa1d3ce95922ae4871628cbdf405b0d243264901a18bc2f45085b6b1cd2da78a`. Captured 640×360 through libmpv gpu-next on the cloud X11 OpenGL software renderer. All 12 restored Original PNGs were byte-identical within the run. The Fast B pair reproduced on a second run. These are renderer captures, with matching geometry and legible subtitles. The colored diagonal becomes smoother and noisy blocks change visibly. Fine texture changes merit review. No evidence here establishes identity preservation, improved taste, temporal stability or HDR quality.

| Original | Anime Balanced |
|---|---|
| ![Original](stage-4/fast-b-original.png) | ![Fast B](stage-4/fast-b-enhanced.png) |

For each pair decode the PNGs with FFmpeg to rgb24. Count unequal channel samples out of 691,200 and average absolute channel differences on 0–255. Differences establish processing, not superiority.

| Selection | Changed channels | Mean absolute difference |
|---|---:|---:|
| Deband 42 + Lanczos + 0.25 antiring + ordered | 160741 | 0.4773 |
| Adaptive sharpen 0.35 | 76436 | 0.4729 |
| KrigBilateral | 123223 | 2.7263 |
| Anime4K S | 134735 | 1.2551 |
| FSRCNNX | 135209 | 1.0282 |
| Bilateral mean | 80189 | 0.2446 |
| Anime Efficient | 139976 | 1.2630 |
| Fast A | 158040 | 1.5577 |
| Anime Balanced (Fast B) | 152451 | 1.2444 |
| Fast C | 133134 | 1.1922 |
| Cinema Balanced | 63782 | 0.1854 |
| Low-bitrate Balanced | 108280 | 0.4420 |

### Windows pass evidence and limitations

On the same small fixture the pinned Windows DLL reported gpu-next D3D11, fitted 579×326 within a 632×326 window and the selected pass names. The data below are last-pass sums in ms under Wine with software graphics, sparse 65 ms polling after a 300 ms warmup. A zero or missing pass duration invalidates that sample. With at most ten samples p95 and p99 are both the maximum. These figures cannot predict real hardware performance. Fast B ran separately.

| Selection | Complete samples | p50 | p95 | p99 |
|---|---:|---:|---:|---:|
| Native filters | 9 | 11.67 | 30.63 | 30.63 |
| KrigBilateral | 10 | 10.55 | 14.70 | 14.70 |
| Anime4K S | 10 | 13.87 | 19.84 | 19.84 |
| Fast B + deband | 10 | 29.22 | 35.05 | 35.05 |
| FSRCNNX | 9 | 35.41 | 54.40 | 54.40 |
| Bilateral mean | 10 | 12.24 | 13.95 | 13.95 |

Two defects surfaced. D3D11 screenshot creation under Wine logged a target FBO failure, then returned software PNGs of the right dimensions. OpenPlayer rejects this fallback. Native Windows split readback is pending. Adaptive sharpen alone reproduced an unhandled WineD3D fault. The guard now rejects this hook under Wine and the Windows pass test then completed. The native Windows version remains experimental.

### Reproduction

The [small cases](../crates/playback/tests/common/cases.rs) are opt-in. To make a comparable clip use `ffmpeg -f lavfi -i testsrc2=size=320x180:rate=24 -t 8 -c:v libx264 -pix_fmt yuv420p -an clip.mp4`. Different encoders may change exact hashes. On a cloud X11 test desktop with libmpv and software OpenGL set OPENPLAYER_MPV_DLL and OPENPLAYER_TEST_MEDIA to absolute library and fixture paths, OPENPLAYER_TEST_EFFECTS to an empty output directory, OPENPLAYER_TEST_SUB to the fixture.srt path and OPENPLAYER_TEST_PRESETS to 1. Run `cargo test -p openplayer-playback gpu_comparison -- --ignored --nocapture`. Only use expendable output directories. The harness writes predictable PNG names.

On a separate Windows test machine, use the README Win32 smoke test with the tiny fixture. OPENPLAYER_TEST_EFFECTS enables additional cases. Set OPENPLAYER_TEST_PASSES to 1 for VO samples instead of PNG readback. OPENPLAYER_TEST_EFFECT selects a single case by name. Leave these variables unset on the owner's laptop. No ML runtime or vendor package is needed.

## Windows 11 owner acceptance

Close the running app first. From the existing checkout on the owner's Windows machine, use PowerShell with VS 2022 C++ tools, WebView2 and Node 22.12 or newer.

```powershell
Set-Location "$HOME\OpenPlayer\OpenPlayer"
git switch main
git pull --ff-only origin main
npm --prefix apps/desktop/ui ci
npm --prefix apps/desktop/ui run check
npm --prefix apps/desktop/ui run build
cargo +stable-x86_64-pc-windows-msvc test --locked --workspace --features openplayer/custom-protocol
cargo +stable-x86_64-pc-windows-msvc build --locked --release -p openplayer --features custom-protocol
.\Start-OpenPlayer.cmd
```

1. Start on AC power with Original. Check the known 1080p HEVC Main 10 clip, D3D11VA negotiation, High Refresh, sound, A/V offset, dropped frames and seeking with **I**. Verify display switching still works independently of the selected preset.
2. Try Cinema Efficient briefly on SDR, hold B, release and turn the master off. Confirm no seek or decoder reset. Check the timeline with E open. If playback degrades, return to Original. Do not stress the laptop.
3. On a short small SDR fixture, try Anime Efficient alone with more than 1.2× enlargement. Verify the reported output and observed passes. Pause and try the split, center it and dismiss. Report a readback failure if present. Check saved and per-file settings after restart.
4. Reserve larger stacks, heavy models, 4K performance, HDR10 patterns, hardware loss, external GPU traces and demanding motion for appropriate external test hardware. Native D3D11 image readback, WebView2 alignment, panel accessibility, physical PQ/SDR behavior and real content comparisons remain open. No Stage 5 work is included.
