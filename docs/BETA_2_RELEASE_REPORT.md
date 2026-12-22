# OpenPlayer 0.2.0 Beta 2 · Windows x64

**Private owner evaluation only.** The installer and portable build are unsigned. Keep Windows security protections enabled. No GitHub release or public binary has been published by this workflow. The complete [Windows acceptance run](BETA_2_TESTING.md), publisher signing and corresponding-source review remain open.

[Installation](WINDOWS_INSTALLATION.md) · [Changes](RELEASE_NOTES.md) · [Known issues](BETA_2_KNOWN_ISSUES.md) · [Checklist](../CHECKLIST.md) · [Performance](PERFORMANCE_AUDIT.md) · [Security](SECURITY_REVIEW.md) · [Build](RELEASE_ENGINEERING.md)

## What to install

Close OpenPlayer and retain your [Beta 1 backup](BETA_1_RELEASE_REPORT.md). Check the SHA-256 of the supplied Setup or ZIP against this record. Stop on a mismatch or security alert. Setup uses a per-user directory and supports upgrade and repair. Microsoft Edge WebView2 Evergreen is required. For portable use, extract the entire folder to a private location. Both editions use the same profile. Do not run both at once. No compiler, Node.js or external media tools are required for normal use.

| Owner file | Bytes | SHA-256 |
| --- | ---: | --- |
| OpenPlayer-Beta-2-Setup-x64.exe | 103566034 | `8a8486730eb6b3e38f8dc21d7abbb5640f89f5d17e06ffafd5bf6e8f4249f70c` |
| OpenPlayer-Beta-2-Portable-x64.zip | 103532306 | `76eed7344e1dc0266ecb83d4b2250459e6fda02c8167f73d692169f85ad72d7c` |
| OpenPlayer-Beta-2-Source-Materials.zip | 92440521 | `2afe0ab83f28bfacdadac6e970e2b718784744868d29c97f9081931c00d7739a` |

The private folder also includes SHA256SUMS.txt, MANIFEST.json, English, Turkish and Persian installation text, notices, testing guide, release notes and known issues. The `0.2.0-beta.2+2` application executable has SHA-256 `a9cb48a5f22bc7761beaa27fddd9ed636274a6c0aee91a07721e76814b638ae5`. The ledger applies to the supplied `x86_64-pc-windows-gnu` artifacts. Expect other builds to produce different hashes.

## Feature matrix

The verification column is scoped to the behavior described. Physical feedback received on the earlier build is distinguished from Beta 2 automation.

| Stage and feature | Status | Evidence and remaining boundary |
| --- | --- | --- |
| 1–2 · Playback, full screen, settings, queue, volume and transport | Implemented, physical verification pending | Retained the owner-tested baseline. PCM, session and HUD regressions passed. Repeat the Windows desktop, touch, audio device, playlist and recovery cases. |
| 3 · DXGI and DisplayConfig | Implemented, physical verification pending | Inventory, display policy and Win32 embedding checks passed. Real HDMI, mixed DPI, SDR/HDR handoff, sleep and decoder selection need device tests. |
| 4 · Smart Enhance, profiles and scaling | Implemented, physical verification pending | Preserved the owner-tested processing path and bypass. Check actual output, latency and shader load by device. No automatic change to Windows HDR. |
| 4 · Optional Motion | Experimental | Rechecked five upstream files, portable Python 3.12.10, VapourSynth R82, MVTools 29 and child probes. Registration alone cannot prove NVIDIA frame synthesis. The earlier laptop error still lacks the exact failing step. [Diagnostics](STAGE_4_6_DEPENDENCY_REPAIR.md) |
| 5 · Matching-file Watch Together | Implemented and automatically tested | Local QUIC admission, verification, controls, reconnection, clocks and two-player libmpv runs. WAN drift and relay acceptance remain open. |
| 5.1 · [Direct Stream](STAGE_5_1_STREAMING.md) | Experimental | Verified original over approved direct-only iroh links with seekable localhost ranges and revocation. Guests can retain the entire file. No transcode, adaptive bitrate or media relay. |
| 5.2 · [Chat and reactions](STAGE_5_2_COMMUNICATION.md) | Implemented and automatically tested | Session-only history, plain text, local mute, reactions and throttling. Trusted participants only. Voice and browser participation are outstanding. |
| 6 · [Local captions](STAGE_6_SUBTITLES.md) | Implemented and automatically tested | Two tracks, independent delays, styles, saved timing, dialogue search, line replay, shift and drift estimates, undo and corrected copies. Synthetic timing and real extraction passed. Test difficult speech, RTL fonts and styled overlap. |
| 6 · Provider search and generated subtitles | Outstanding | No online account or query, local OCR, speech model or translation. Provider credentials, secure downloads and model selection require separate integration. |
| 6 · [Sound](STAGE_6_AUDIO.md) | Implemented and automatically tested | Device and channel requests, EQ, speech and night presets, loudness measurement, dynamic normalization, pitch control and bypass. Physical speakers, hot switching and perceived quality await listening tests. |
| 7 · [Navigation](STAGE_7_NAVIGATION.md) | Partially implemented | Bounded chapter suggestions, correction, undo and audio comparison. No persistent cross-series index or general black-frame detection. |
| 7 · [Capture and export](STAGE_7_EXPORT.md) | Implemented and automatically tested | Clip preview, accurate and copy modes, GIF, burn-in and SDR still conversion. FFmpeg tests cover outputs and cancellation. Native clipboard supplies a file reference. Validate device encoders, HDR appearance and pasting. |
| 8 · [Local plugins](STAGE_8_PLUGINS.md) | Partially implemented | Import, review, consent, run, rollback and uninstall with a small Wasmi numeric ABI. No online catalog, unrestricted host imports, community DSP or general shader execution. |
| 8 · [MCP](STAGE_8_MCP.md) | Implemented and automatically tested | Default-off HTTP on 127.0.0.1 and a stdio adapter, scoped playback and subtitle controls, audit, rotation and revocation. No transcript read, file export or general commands. Native assistant integration remains open. |
| 8.5 · Reliability and performance | Partially implemented | Test media, package, recovery, sync and signal checks completed. Retain the long-run hardware, resource use and fault tests in the [audit](PERFORMANCE_AUDIT.md). |
| 9 · [UI review](UI_UX_REVIEW.md) and [localization](LOCALIZATION.md) | Partially implemented | Compact recovery, feedback, settings search, reset, import and export, Persian direction and Turkish and Persian translations. Native typography, remaining strings and assistive technology need review. |
| 9 · Private installer and portable payload integrity | Completed and verified | Eleven external file hashes checked. Both archives passed integrity checks. Twelve payload files matched the manifest. Wine covered upgrade, repair, uninstall and reinstall. Windows 11 remains a separate gate. |
| 9 · Trusted MSIX | Blocked by external dependency | A real publisher identity, credentials and Windows SDK signing environment are required. The [workflow](RELEASE_ENGINEERING.md) includes a gated packaging and verification path. No MSIX or self-signed substitute was issued. |

## Validation and repairs

- The baseline Chromium suite passed 52 tests. An integrated run exposed ambiguous targets and transient failures during edits. Exact selectors, isolated reruns and a further compact visual check led to 63 passing Playwright tests in 2.5 minutes. React and TypeScript ran against fixture IPC. Fixed stale pause text obscuring drawer titles and engine errors crowding the logo. Recovery separates developer setup from package repair and keeps technical details available. Production TypeScript and Vite passed with a bundle size warning.
- Rust formatting, strict Clippy for Windows GNU distribution targets and the optimized x64 build passed. The portable Rust workspace suite passed 76 tests with eight ignored. Windows test binaries under Wine passed 86 with eight ignored in the default run. Conditional fixture tests can return early without media. Separate explicit runs exercised the relevant native paths. Counts overlap across platforms.
- Real libmpv exercised lifecycle, H.264, PQ HEVC, dual captions, sound filters, six playback speeds, the local room clocks and Win32 embedding. FFmpeg measured −21.8 LUFS and −16.5 dBTP on the test source. A separate normalized tone measured −23.0 LUFS. Both mpv builds passed 14 PCM comparisons each. See [measurements](PERFORMANCE_AUDIT.md) for timing, skew and gain limits.
- Generated fifteen valid sample inputs including a bilingual two-caption, two-audio MKV, long rotated Unicode filename, 4:3 anamorphic, single frame, variable rate, transport stream, legacy AVI and a two-hour file. Linux FFmpeg and the packaged Windows FFmpeg under Wine decoded all fifteen and rejected a truncated MP4. The separate synthetic test archive has SHA-256 `793be1650550aa964870c4ae71752afea09deb062766f2053889737975900b19`. Generation of a long fixture does not constitute a two-hour soak. The Windows export harness initially lacked the test-only FFprobe. Adding FFprobe to the harness let all four paths, two HDR still graphs and cancellation run. FFprobe stays outside the package.
- The first multi-track playback test revealed that Off followed by Toggle could lose an external primary subtitle. Retain its ID until the media changes and exclude the secondary selection on restoration. Repeated Off, bilingual captions, rotated and normal clips passed the applicable cases under Wine. Native Linux libmpv also passed the multi-track lifecycle and studio tests. A 20-cycle repeat of the two playback tests, room playback and the three extension cases passed all 120 invocations. Final paused differences were at most 84 ms in these local sessions. The Windows workflow fixture now includes an embedded subtitle. PowerShell 7 generated a matching test MKV and the three relevant Windows test cases passed separately under Wine.
- Running the Windows watch test executable manually from the workspace root caused a byte mismatch and a timeout because two relative fixtures refer to the crate directory. Running from `crates/watch`, as Cargo does, passed all nine tests three times.
- Tested Wasmi limits, traps, denied access and manifest changes. Exercised MCP on a real local listener. The packaged GUI executable also passed redirected stdio, notification, response and oversized-input checks with a temporary HTTP fixture under Wine.
- Verified missing WebView2 silent exit 2 and observed the native missing-runtime recovery dialog on portable launch. A test registry entry allowed installer testing under Wine without a functioning Evergreen runtime. Tested Beta 1 upgrade, desktop shortcut and quoted Open With, restored missing FFmpeg by running Setup again, retained an unrelated file across uninstall, reinstalled and removed cleanly. The full WebView2 experience requires Windows.
- A separate runtime test exposed a missing Vulkan loader. The packaged copy resolved it. Developer scripts now reuse only matching pinned copies from the installed package. PowerShell 7 on Linux parsed all seven scripts. An isolated offline test checked libmpv caching with the launch mocked, FFmpeg and loader copying, repeat setup and rejection of a mismatched FFmpeg file. Windows PowerShell 5.1, actual account persistence and native launch need verification.

## Source, security and distribution

The private source archive contains the build commit, Khronos Vulkan Loader and Headers 1.4.321, 375 Rust archives and seven frontend archives checked against locks, media base trees and 108 recipe entries including optional targets. The [upstream build](https://github.com/shinchiro/mpv-winbuild-cmake/actions/runs/48435676886) identifies recipe `75033c1e5b207aee88d0c44a5839331ba64dfb5d`, mpv `afd386480c27e8556e9fdef503a9ca82ab754d4f` and FFmpeg `a08586ab61540afbf523538f6896af8969a22483`. The media binaries report a modified libplacebo tree based on `bd819969bc5de677e9ed01bba984d8799a7ea04e`. The recipe substitutes glad and fast_float. The exact modified tree and all linked codec source revisions could not be established. The x64 job log download was denied by its storage endpoint. This is an incomplete GPL corresponding-source set. **Do not redistribute.** Obtain a matching complete build record or replace the binaries with fully traceable builds and retest before wider delivery.

The player code remains MIT licensed. See [third-party notices](../THIRD_PARTY_NOTICES.md) and the expanded notices in the package. No user-supplied models, fonts, proprietary GPU runtimes, signing identity or client credentials are included. Media parsing, local access, token handling, peer privacy, file replacement and unsandboxed native code risks are covered by the [security review](SECURITY_REVIEW.md). Never weaken Windows protections for this build.

## Git history

| Revision | Checkpoint |
| --- | --- |
| `89cadfbd38bad5b7abc519d9cce7f715170b32c5` | Beta 1 baseline |
| `0d88c62c837d5d9ed1a44c6ddbc92a18a20ce2f0` | Beta 2 plan and owner results |
| `220a7b4a9ff60a68ed2be925533109429ecc7fa8` | Direct original delivery and communication |
| `37b397d00c6975a7cb9e400a310879972041e851` | Local WebAssembly tools and MCP |
| `4339e0a58b0c8b1f77ec125721c56c733b1d4044` | Captions, audio, export and UI |
| `b3d3ad002779bc194d4e22f9982f6cd7c74fd98a` | Private installer, portable and MSIX path |
| `568ddda8637b8ee46fb189391b77d00b265981ab` | Windows media checks and source collection |
| `cbecc0c93f28f76760f0e8da000bee6f474d4088` | Compact feedback fix, superseded candidate |
| `9f9eb22693f27e37078cde0afa0d78b1bb3f6eee` | Developer-only offline runtime reuse |
| `a32c7385751f0d64ad0dc2e35b661969c2aac2a2` | Runtime preflight and expanded media tests |
| `c1a4e06e1aae408c070644a96c257e78e36ffb35` | Primary subtitle restoration and exact private binary source |
| `f730c605c5183e59094407b08f41b25a45273e04` | Read-only Windows checks for PRs and main |

## Windows runner evidence

The [automatic Windows checks](https://github.com/Johann-Constantine/OpenPlayer/actions/runs/51192409705) passed on Windows Server 2022 at `f730c605c5183e59094407b08f41b25a45273e04`, including the subtitle fix. These checks cover MSVC formatting, Clippy, workspace tests, distribution frontend build and Playwright. Hardware acceptance on Windows 11 remains separate.

Two earlier manual jobs compiled successfully and stopped at installer packaging. Added dependency preflight and check annotations. The second run identified the Tauri bundle step. The default Windows NSIS ZIP was missing every amd64 target. Revision `589feaf12dd2226dfceba948deb27f6510d307e9` adds the matching pinned amd64 target, a temporary compiler environment and an architecture check. The [Windows packaging run](https://github.com/Johann-Constantine/OpenPlayer/actions/runs/51193643488) completed successfully on Windows Server 2022 x64. It passed preflight, the UI suite and production build, formatting, Clippy, workspace tests, optimized MSVC compilation, packaging, runtime fixture playback, studio controls, transcript and loudness analysis, matching-file and streamed local peer tests and redirected MCP stdio. It also verified the installed payload, shortcuts, Open With, same-build update, uninstall, user-file retention and reinstall. The separate cross-version upgrade from Beta 1 was exercised in Wine. The signing step and artifact upload were skipped. GitHub reported zero uploaded artifacts. The owner deliverables above remain the Wine-tested GNU build. No native Windows 11 or physical GPU conclusion follows from these checks.

## Before 1.0

1. Complete [owner testing](BETA_2_TESTING.md) on Windows 11. Prioritize playback, audio, source and destination integrity, recovery, revocation and unexpected disclosure. Reproduce and correct any regressions before adding load.
2. Exercise WAN synchronization and streaming, GPU and display changes, multi-device audio, WebView2 and accessibility, long sessions and resource cleanup. Measure optional Motion separately and keep it manual.
3. Close open portions of Stages 5–8 using the acceptance criteria in [CHECKLIST.md](../CHECKLIST.md). Broaden permissions only alongside denial, expiry and privacy tests. Complete language and layout review.
4. Finish the source audit and trusted signing, run the native packaging and rollback matrix and obtain separate owner approval for any public release.
