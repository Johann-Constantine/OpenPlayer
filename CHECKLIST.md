# OpenPlayer master checklist

Build for Windows 11 x64 first. Keep playback, profile policy and media processing independent of Tauri and the operating system. Local playback must work offline with no account, sign-in or central OpenPlayer service. Keep the core MIT-licensed and track third-party licenses separately.

See the [private Beta 2 report](docs/BETA_2_RELEASE_REPORT.md) for the latest verified scope and the exact Windows package revision.

## How to use this plan

Work from top to bottom. Check an item when its behavior passes the stated checks. Record the commit, test command or manual steps, result and relevant OS, GPU, driver and display in the change that closes it. Keep unavailable hardware checks open. Log a reproducible defect with expected and actual results for every failed check. Reopen the affected item on regression.

The Windows desktop implementation starts at [8440de9](https://github.com/Johann-Constantine/OpenPlayer/commit/8440de991fa6d180f3575f4215d6123a42c8206e). The values below for timing, performance, keyboard bindings and quality tests are proposed defaults. Review them using real playback measurements.

### Baseline and design decision

- [x] Establish the Rust Cargo workspace with `crates/playback`, `crates/hardware` and `apps/desktop`, including the React, TypeScript and Tailwind UI, dependency lockfiles and Windows build instructions.
- [x] Implement local libmpv loading, basic transport, Win32 video embedding, DXGI and DisplayConfig queries, automatic and compatibility profiles, and a preliminary hardware panel.
- [x] Cross-build the Windows x64 executable and run the profile, local playback and embedded D3D11 smoke tests under Wine. See the [build and test instructions](README.md#verify-phase-1).
- [x] Adopt the owner’s MX Player × Telegram direction across video, audio-only, empty, error and settings views. Put desktop speed in the transport row and reserve the floating rail for touch and pen.
- [ ] Reproduce the baseline on native Windows 11 x64 with MSVC, WebView2 and a verified x64 mpv DLL. Run both opt-in tests in the README. Confirm visible frames, audible sound, keyboard focus, file picker and drag-and-drop in the actual Tauri app.

## 1. Core player and everyday controls

### 1.1 Reliable playback and window layout

- [x] Keep playback state in Rust with idle, loading, ready, ended and error states plus pause, seeking and buffering flags. Match libmpv playlist IDs and queue generations on replacement. Exercise consecutive opens against a real DLL.
- [x] Serialize libmpv commands behind asynchronous Tauri handlers, coalesce volume changes, commit seeks on release and refresh playback metadata on event overflow.
- [ ] Stress rapid open, seek, stop, queue overflow and close on Windows 11. Check for deadlocks, stuck audio and orphan windows.
- [x] Wire Ctrl+O, command-line arguments, Explorer Open with and WebView drops to local import. Handle Unicode, skip missing paths and disable external scripts. Permit direct HTTP(S) only through Open URL. Test a loopback stream followed by local playback.
- [ ] Check native Explorer launch, dialogs and drops across the whole window with spaces, Unicode, long paths, read-only files, missing files and unsupported media. Verify failure recovery without automatic external requests.
- [x] Add play, pause, stop, replay, volume, mute, elapsed/remaining time and an audio-only fallback. Gate timeline scrubbing on duration and seekability. Save volume and mute locally.
- [ ] Verify replay, audio-only playback, unseekable streams and volume/mute across full Windows restarts.
- [x] Host video in the full client area with an owned transparent WebView2 window for controls. Align it in physical coordinates without reserving transport space.
- [ ] Verify actual WebView2 stacking over mpv, DPI conversion, pointer capture, keyboard focus and subtitle clearance during resizing and overlay transitions on Windows.
- [x] Define semantic CSS custom properties for surfaces, video overlays, text, icons, focus, selection, borders, accent, danger, spacing, typography, radius, shadows, opacity and motion. Map Tailwind utilities to these tokens. Keep theme values out of component logic.
- [x] Ship Dark, Light and System theme tokens, a quick toggle and a system color listener. Apply saved settings at startup and theme controls independently of video processing.
- [ ] Verify first paint, Windows theme changes, native tooltip and high contrast behavior in WebView2.
- [x] Add a frameless native window, drag and resize handles, minimize, maximize, pin, close and fullscreen through F or double-click. Verify HUD changes and Escape in the browser harness.
- [ ] Verify fullscreen covers the active monitor and taskbar. Check exact window position, size and maximized state on exit, including after display unplug.
- [x] In Chromium, hide the HUD and cursor after **2 seconds** during playback even with stationary hover, missing document focus or repeated synthetic pointer events. Verify configurable delay, wake, pause, scrubbing, menus, fullscreen and file transitions.
- [x] Confirm the owner-reported persistent HUD regression on `44aa679` was resolved in the owner’s Windows 11 testing on `7434128`.
- [ ] Time the two-second hide in windowed and fullscreen playback over video and Play, after Alt+Tab, resizing and changing files on the Stage 3 Windows build. Expect clear video and hidden cursor except for explicitly enabled diagnostics.
- [x] Remove the desktop floating rail and speed bubble. Expose speed in transport and preserve tools in the context menu and shortcuts. Test touch Lock with 44 CSS pixel targets and transitions between mouse, touch and pen.
- [ ] Verify cursor restoration on Windows focus loss, fullscreen exit and playback errors with an actual mouse and touchscreen.
- [x] Pin the timeline above transport and outside scrolling drawers. Seek at 640 × 480 with Settings open and confirm it stays open.
- [ ] Repeat drawer and scrub checks on a 200% DPI monitor and confirm native video geometry is unchanged.
- [x] Show a clamped hover timestamp and chapter name. Add click, drag preview, release-to-commit, Escape to cancel, pointer capture and keyboard steps.
- [ ] Scrub both ends of multi-hour files with touch and mouse and verify the pre-drag pause state.
- [x] Expose audio and subtitle menus with current selection, language, title, codec, channel count, default, forced and SDH flags where available. Include subtitles Off and Load external file. Exercise loading and toggling a Unicode external subtitle through libmpv.
- [ ] Verify switching multiple audio and subtitle tracks in place and resetting selections when the next file lacks a track.
- [x] Offer 0.25× to 4× speed including quarter steps from 0.5× to 2×, fine adjustment, reset, actual engine speed and mpv pitch correction.
- [ ] Verify perceived pitch and A/V sync after repeated seeks at different speeds.
- [x] Offer original aspect (Fit), fill, 4:3, 16:9, 21:9 and stretch. Support deinterlace Auto, On and Off.
- [ ] Test anamorphic, rotated, interlaced and progressive media for correct geometry and field order.
- [x] Add chapters, timeline markers, previous/next chapter and editable A–B endpoints. Test B > A and clearing loop state through libmpv.
- [ ] Time repeated A–B cycles and verify clearing on stop and file replacement across formats.
- [x] Save a PNG to Pictures/OpenPlayer from the quick tools or Ctrl+S. Verify the PNG signature during the Win32 D3D11 test. Additional export choices remain in Stage 7.

### 1.2 Queue, history and shortcuts

- [x] Drop multiple files or folders into an ordered queue. Distinguish Play now, Play next and Append. Skip inaccessible entries with a summary, avoid recursive link cycles and let users cancel a large import.
- [x] Add searchable queue, drag and keyboard reordering, remove, clear, previous/next, shuffle, repeat one/all/off and auto-advance. Preserve playing identity across reorders. Removing the active entry leaves it playing and advances to the item that takes its place.
- [ ] Test combinations of shuffle, repeat and removals at queue boundaries. Verify native drag-and-drop for long folder imports.
- [x] Save and reopen local M3U8 playlists with relative paths and Unicode. Resolve entries against the playlist directory, reject remote or nested references and report missing entries without blocking the rest.
- [x] Store recent files and resume positions locally after a successful open. Offer Resume or Start over for unfinished media. Handle moves and deletions, cap history, remove one or all entries and provide a history-off mode that stops new writes.
- [x] Implement the shortcut map below through one command registry shared by menus, tooltips, keyboard help and remapping. Bind later-feature actions when their features ship.
- [ ] Test keyboard-only operation with focus in the video, controls, drawer, file picker and text fields.
- [x] Provide shortcut search, conflict warnings, reassignment, unbind and reset. Ignore typing and block common reserved chords.
- [ ] Check Windows-reserved combinations, localized keyboard layouts, held keys and screen reader navigation.

| Action | Default Windows shortcuts |
| --- | --- |
| Open, add to queue, recent files, quit | Ctrl+O, Ctrl+Shift+O, Ctrl+R, Alt+F4 |
| Play/pause, stop, previous/next file | Space or K, Shift+S, Alt+Left/Right |
| Seek 5, 1, 30 or 10 seconds, go to time | Left/Right, Shift+Left/Right, Ctrl+Left/Right, J/L, Ctrl+G |
| Previous/next chapter, frame back/forward while paused | Page Up/Down, comma/period |
| Volume, mute, cycle audio | Up/Down, M, A |
| Cycle subtitles, subtitles on/off, load subtitles | S, V, Ctrl+Shift+L |
| Subtitle delay −/+ 100 ms, reset, replay last line | Z/X, Ctrl+0, R (Stage 6) |
| Slow down, speed up, normal speed | [ and ], Backspace |
| Video enhancements, hold for Original | E, B |
| Set loop start, set loop end, clear loop | Shift+I, O, Ctrl+Backspace |
| Cycle aspect ratio, deinterlace, skip detected segment | C, D, Shift+Enter (Stage 7) |
| Fullscreen, close topmost overlay or exit fullscreen | F or double-click video, Escape |
| Queue, Settings, shortcut help, move focus | P, Ctrl+comma, ? or F1, Tab/Shift+Tab |
| Always on top, lock/unlock, playback stats | T, Ctrl+L, I |
| Screenshot, clip editor, GIF editor | Ctrl+S, Ctrl+K and Ctrl+Shift+G (editors in Stage 7) |

**Exit check** — Play two videos and an audio file in sequence. At 100%, 150% and 200% DPI, time the fullscreen fade, reveal the cursor, change tracks, seek with Settings open, loop a segment, exit fullscreen and resume after restart.

## 2. Settings, accessibility and customization

- [x] Use a categorized, scrollable right-side drawer with a close button and persistent category navigation above the pinned timeline. Provide keyboard navigation in nested context menus. Escape backs out of the innermost menu.
- [ ] Check focus restoration to every opener in WebView2 and persistent section navigation while scrolling long pages.
- [x] Add Simple Settings for appearance, playback, basic acceleration and picture size, preferred languages, subtitle styling, history and searchable bindings. Reserve media presets for Stage 4.
- [x] Remember Simple or Advanced across restarts. Check the two layouts at 640 × 480, 960 × 540 and 1600 × 900. Verify intentional desktop hover navigation, tap and keyboard selection.
- [x] Separate the requested decoder, mpv configuration, active method and adapter inventory. Test mixed physical/software adapters at 165.04 Hz, one fallback on profile failure and a changed request. Keep GPU attribution unknown without evidence.
- [x] Check modern aspect reset, repeated opens, per-file decoder state and runtime software switching against real libmpv. Verify no aspect deprecation during cycling.
- [x] Add Advanced display and decoder readings, tone mapping status, libmpv version, playback stats, bounded session diagnostics and validated picture adjustments. Show plugins and local MCP as disabled.
- [x] Show version, MIT license and repository. Query GitHub Releases only on request. Test both update outcomes against simulated responses.
- [ ] Build **Advanced Settings** with Hardware/DXGI, Decoder, Tone Mapping, Shaders, MCP and Security permissions as each subsystem lands. Show detected versus requested versus active values, fallback reasons and reset per section.
- [x] Save versioned preferences in local WebView2 storage. Read compatible previous keys, bound values and recover malformed entries with defaults. Add restore defaults.
- [ ] Verify Windows app-data location, atomic writes, migration, unknown keys, corrupt-file recovery, read-only storage, restore defaults and a safe startup that disables custom filters and extensions.
- [x] Import, preview and export validated JSON tokens for mode, accent, density and corner radius. Reject executable CSS and URLs. Choose black or white foreground for accent text.
- [ ] Check contrast of all derived colors, focus rings, slider thumbs and active buttons with extreme accents.
- [ ] Test both modes over bright and dark footage. Meet WCAG AA contrast, visible focus, named controls, meaningful slider values, high contrast, reduced motion and Windows Narrator. Check long translated labels, text scaling and narrow layouts.

**Exit check** — Change theme during fullscreen playback, open both settings views, seek without closing them and restart. Verify the selected theme loads without a flash and that reset and migration preserve unrelated preferences.

### Verification record for Stages 1 and 2

The first Windows 11 report on `44aa679` described smooth 1080p HEVC at 23.98 fps with zero reported drops, Software and Compatibility on an i9-11900H, Intel UHD and RTX 3060 laptop with a 2560 × 1600, 165.04 Hz SDR panel. Basic Render Driver alone cannot disqualify those physical GPUs. Check the saved decoder first. A per-file software fallback alone does not select Compatibility. The original preference and any configuration errors were not captured.

The [verification commands](README.md#verify-phase-1) cover Rust tests, the frontend build and Chromium interactions with simulated Tauri commands. The refinement pass exercised Linux libmpv 0.40 and Windows mpv v0.42.0-269-gafd386480 under Wine, including loopback HTTP, Unicode media and subtitle paths, playback controls and aspect switching. Seven Windows x64 GNU tests passed under Wine, including a Win32 D3D11 child window, a switch from Automatic to Software and PNG capture. Automatic used software in Wine.

The owner passed Stages 1 and 2 on Windows 11 at `7434128`. HUD, navigation, Settings and desktop layout regressions were resolved. The i9-11900H, Intel UHD and RTX 3060 Laptop system reported 2560 × 1600 at 165.04 Hz, SDR, 270 nits. A 1920 × 1080 HEVC Main 10 movie at 23.98 fps used auto-safe → D3D11VA, gpu-next / D3D11, P010 and High refresh. Both drop counters and the A/V offset were zero at observation. This is the reference result before Stage 3. Individual stress, accessibility, touch, mixed-DPI and other checks without reported evidence remain open.

## 3. Hardware and display auto-scanner

Implementation and automated checks are recorded in the [Stage 3 report](docs/stage-3.md). Physical acceptance is pending.

- [x] Enumerate CPU model, vendor, architecture and logical and available physical core counts. Inventory DXGI adapters, vendor/device IDs, DXCore driver version and adapter type, dedicated/shared memory, D3D11 device creation and decoder samples by profile, output format, bit depth and resolution. Separate software from hardware and match display adapters by LUID.
- [x] Correlate HWND, HMONITOR, DXGI output and DisplayConfig paths. Record current and preferred resolution, rational refresh, DPI, rotation, bit depth, HDR support and state, SDR white, peak and minimum luminance, primaries and gamut when available. Label missing readings Unknown. Keep estimated values separate.
- [x] Handle display, device, power, settings and DPI notifications plus physical window moves. Coalesce bursts, retry topology races, and refresh enabled displays periodically while paused and playing. Exercise a Win32 notification burst and off-screen recovery under Wine.
- [x] Report internal, HDMI, DisplayPort, USB-tunneled DisplayPort and other Windows transports without guessing USB-C cable or dock details.
- [x] Select largest window overlap, stabilize ties and recover to a visible monitor. Test disconnect, reconnection, mixed DPI, repeated names, mirrored groups, ambiguous keys and scoped preferences in simulation.
- [x] Keep auto-safe negotiation for supported adapter/content pairs. Offer automatic, D3D11VA and software choices, report actual decoding separately and provide bounded recovery after reported device loss.
- [x] Select PQ / BT.2020 or SDR / BT.709 based on source, Windows HDR and display metadata. Use reported HDR peak and Windows SDR white handling. Expose source, target, renderer and unverified swap-chain status. Never modify Windows display preferences.
- [x] Coordinate decoder, scaling, tone mapping and output changes. Test readback, rollback, safe fallback, retry, restoration of automatic settings and privacy-conscious diagnostics.
- [ ] Compare the inventory and advertised decode formats against native Windows 11 drivers. Check the owner's HEVC path, unsupported streams, GPU loss, hybrid and software-only setups, driver changes and multiple physical GPUs.
- [ ] Verify dock attach/detach, HDMI TV power cycles, USB-C/DisplayPort, identical monitors, duplication, extension, rotation, DPI, sleep/resume and remote sessions during playback and pause.
- [ ] Validate actual swap-chain color space, HDR10 output, SDR white, tone mapping and highlight/shadow detail on physical targets. Record independent measurements where available.
- [ ] Verify unplug and reconnect preserve visible playback, pause, timestamp, queue, tracks, volume and speed. Measure switch latency, resource use and frame drops on the physical system.

**Exit check** — Move a playing HDR10 clip between a 60 Hz SDR panel and a 4K HDR display, toggle Windows HDR, unplug the active output, reconnect and repeat while paused. Record monitor IDs, decoder, output color space, dropped frames and playback continuity. Check 24, 60, 120 and 144 Hz where available.

## 4. Rendering, enhancement profiles and conditional vendor integrations

[Stage 4 operating guide and results](docs/stage-4.md) · [research and feasibility](docs/stage-4-research.md) · [shader provenance](crates/playback/shaders/README.md). The owner reported the prior work through `66fe019` checked and passed. See the [follow-up test record](docs/stage-4-providers.md) for the remaining feature-specific hardware checks. The owner replaced the previous from-scratch lighting and optical-flow proposal with investigation of **DLSS 5 LIGHTING MODE**. The independent implementation approval covers OpenPlayer Smart Enhance only. No replacement DLSS algorithm is authorized.

- [x] **4A** Review renderer source, upstream integration choices, community examples, license boundaries, published work and conditional providers before implementing. Record unreachable sources.
- [x] **4B** Merge enhancement requests into the Stage 3 presentation transaction. Validate typed settings, monitor DXGI budgets, fresh render passes, speed, dropped frames, A/V drift and battery. Simulate low memory and sustained pressure. Bound recovery and keep a manual retry and safe startup.
- [x] **4C** Pin Anime4K v4.0.1, FSRCNNX 1.1, KrigBilateral and adaptive sharpen. Integrate native scaling, antiringing, deband, grain and dither. Verify actual changed output on gpu-next and record Windows pass evidence separately.
- [ ] Resolve the adaptive sharpen WineD3D fault before enabling that path on Wine. Independently verify the experimental hook on native Windows. Keep it out of automatic presets.
- [x] **4D** Record the owner-confirmed MX Player 3.7.1 ARMv8 NEON Smart Enhance on/off comparison. Keep screenshots private.
- [x] Trace the owner-supplied 3.2.13 manifest, DEX selection, ARM64 native controls and both ARM shader fingerprints. Keep private inputs and proprietary implementation out of Git.
- [x] Implement **OpenPlayer Smart Enhance** as an independent MIT SDR hook. Add 12 controls, one-click recall, profile and per-file persistence, isolated paused comparison, zero and Off bypass, and regression tests for compatible stacks.
- [ ] Measure aligned original and enhanced 3.7.1 source frames and a short sequence at identical crop and display conditions. Check outlines, compression noise, protected highlights and flicker. Version parity is unknown.
- [x] **4E** Integrate labeled mpv D3D11 standard, NVIDIA and Intel scaling experiments with pre-filter sizing, adapter matching, extension evidence, recovery and a same-size comparison path.
- [x] Add separate RTX Video HDR admission for SDR on eligible Windows HDR displays. Require extension acknowledgement and post-filter PQ/BT.2020 before requesting PQ.
- [ ] Verify each vendor independently on physical Windows. Compare identical frames at equal output dimensions, verify real HDR signaling, move between displays and test bypass, rejection and device recovery. Keep combined passes unavailable pending isolated evidence.
- [x] Add Original and 2× motion with rate, format and timing gates. Verify a generated FFmpeg midpoint, cut, holds, live cadence, duration, A/V offset, seek and removal. Integrate the conditional mpv AMF FRC path.
- [ ] Verify AMF generated midpoints, cuts, pauses, holds, latency and subtitle timing on AMD hardware. Extend variable-rate and discontinuity coverage. A separate NVIDIA path still needs a permitted live integration.
- [x] **4F** Review lighting separation, structure and tone, semantic masks, intermediate outputs, motion and history, graphics APIs and community measurements. Document technical and licensing blockers.
- [ ] Require approved DLSS 5 video inputs and a signed permitted runtime. Verify controls and illumination isolation on external hardware. Test faces, expressions, eyes, clothing, hair, line art, object boundaries, backgrounds and temporal consistency through cuts, seeks, flashes and motion before activation.
- [x] **4G** Add Original, Anime, Cinema, Low-bitrate and Custom, quality choices, global and file overrides, saved profiles, manual reset, keyboard bypass, disabled-provider explanations and draggable paused comparison. Test the timeline with the panel open.
- [x] **4H** Run automated and playback regressions, cross-build Windows x64, collect paired renderer frames, record pass samples and test Wine protections.
- [ ] On Windows 11 MSVC and WebView2 validate D3D11 readback and the actual divider at mixed DPI, SDR/PQ transitions, hardware decoding, external displays, recovery and offline startup. Capture 1080p and 4K costs, dropped frames, A/V offset and memory on physical integrated and discrete GPUs.
- [ ] Compare grain, skin, facial detail, dark gradients, bright highlights, compressed footage, line art, motion, cuts, subtitle position and native-size bypass against Original. Record image differences and playback percentiles, including p95 and p99, across presets on appropriate external hardware.

### 4.2 GPU processing follow-up

[Report and acceptance tests](docs/stage-4-2.md) · [Direct repository comparison](docs/stage-4-2-research.md) · [Lighting research](docs/dlss5-lighting-research.md)

- [x] Preserve the owner-tested Smart Enhance shader and saved levels. Separate pre-render requests and renderer shaders. Add same-size standard and Smart controls, combined budget estimates and selectable warning policies.
- [x] Add DXGI power and manual adapter choices, local budgets by LUID, hybrid identity diagnostics and tests for ambiguous or missing evidence.
- [x] Implement guarded NV12 and P010 SDR scaling and optional NV12 RTX SR with HDR. Keep driver acknowledgement separate from physical output.
- [x] Extend FFmpeg motion with fractional scheduling, rates, cuts, quality and recovery. Add an explicitly selected external RIFE streaming graph.
- [x] Retrieve and compare all three upstream histories, releases and public source trees. Inspect alternate neural graph evidence and document redistribution boundaries.
- [ ] Verify native Optimus selection, fallback and per-device budget on Windows 11. Validate P010 color/range, vendor quality, HDR signaling and the combined RTX pass separately on supported displays.
- [ ] Verify trusted external RIFE and AMD motion output on native hardware. Measure generated vs repeated frames, latency, memory, drops, subtitle timing and reset behavior. Investigate licensed same-device NvOFFRUC access.
- [ ] Obtain authorized missing backend sources and inspect the temporal neural graph. Independently validate actual lighting and color separation before exposing it. Require separate approval for an estimated transform.

**Exit check** — Keep physical and provider gates visible until evidence is recorded. No unapproved lighting algorithm or proprietary runtime distribution.

### 4.3 Playback reliability, compatibility and Motion

[Implementation and validation](docs/STAGE_4_3_IMPLEMENTATION_REPORT.md) · [Technology audit](docs/STAGE_4_3_TECHNOLOGY_AUDIT.md) · [Matrix](docs/STAGE_4_3_COMPATIBILITY_MATRIX.md) · [Settings](docs/STAGE_4_3_SETTINGS_AUDIT.md) · [Performance](docs/STAGE_4_3_PERFORMANCE_REPORT.md) · [Hardware procedure](docs/STAGE_4_3_HARDWARE_TESTING.md)

- [x] Canonicalize Off, reject stale comparison state, distinguish requested, installed and observed processing, and compare spatial effects on a matching paused frame.
- [x] Negotiate surface, vendor, transfer function, cost and fallback. Render FSRCNNX with KrigBilateral and Smart with adaptive sharpen in the software GL fixture. Check all 12 Smart controls against the same source frame.
- [x] Optimize FFmpeg motion search, add working sizes, rate and speed limits and verify live rational rate changes, pause, seek and cleanup. Add bounded recovery with separate saved settings.
- [x] Add conditional AMF and P010 paths, public mpv display-motion gating and opt-in VS4 graphs with engine-specific controls. Validate graph contracts independently of hardware.
- [x] Run automated Rust, Windows cross-build, Wine, UI and synthetic fixtures. Record offline medians and add opt-in performance collection.
- [ ] Verify Windows 11 MSVC/WebView2, hybrid device changes, hardware decode fallback, TV transitions, NV12/P010 precision and vendor output on compatible hardware.
- [ ] Verify native AMF, RIFE, MVTools, NVOF and newer mpv GPU Motion independently. Check per-device attribution, real generated frames, scene handling and resource release on lab hardware.
- [ ] Validate the Windows collector and record matched seven-clip presentation, memory, A/V and recovery measurements against 4.2 and reference players. Keep high-load combinations off the owner laptop.

### 4.4 Hardware-aware processing and internal display HDR

[Implementation record](docs/STAGE_4_4_IMPLEMENTATION_REPORT.md) · [Measured results](docs/STAGE_4_4_PERFORMANCE_REPORT.md) · [Native acceptance](docs/STAGE_4_4_HARDWARE_TESTING.md)

- [x] Probe D3D12, Vulkan and CUDA alongside D3D11. Keep optical-flow API evidence distinct from an active session. Invalidate local calibration on hardware, display, power and engine changes.
- [x] Separate Windows HDR capability, user preference, active mode, media and renderer evidence. Exercise hybrid graphics and legacy Advanced Color policy with fixtures.
- [x] Connect Simple outcomes to the same Advanced profiles, retain per-display tone mapping and peak overrides, and test reset, preflight and bounded rollback.
- [x] Pin the optional libmpv and optical flow plugin, verify hashes and test the playback probe, missing/corrupt files, offline activation, disable and removal.
- [x] Generate local calibration media. Measure all five HD timing targets through the Windows CPU filter and record drops separately.
- [x] Review both supplied neural projects and implement the optional external NR command, exclusive bypass and preference restoration. Keep it out of automatic recommendations.
- [ ] Reproduce internal-display HDR and verify actual presentation, color and hybrid GPU selection on Windows 11 x64. Samsung TV verification is deferred.
- [ ] Verify native Windows installs, repair, cancellation, locked-file rollback and external VS4 dependencies. Validate model licenses before extending automated installation.
- [ ] Demonstrate sustained smooth 720p and 1080p output, confirm GPU Motion passes and independently measure unique frames, latency, A/V sync and memory on target hardware.
- [ ] Verify an authorized full neural render on a suitable separate workstation. Independent lighting/color processing remains blocked on a documented isolated output.

### 4.5 Intelligent Auto Enhance and resolution preservation

The owner verified the Stage 4.4 baseline at `0398cac`. [Stage 4.5 delivery](docs/STAGE_4_5_IMPLEMENTATION_REPORT.md) · [Windows checks](docs/STAGE_4_5_HARDWARE_TESTING.md)

- [x] Scope analysis to the current client and generation, abort obsolete requests, collect available metadata and bound sparse spatial observations.
- [x] Rank complete spatial configurations against source evidence, fitted dimensions, bias toward preservation, decoder cost, calibration, renderer, memory, power and timing. Gate automatic application and rollback on fresh evidence. Keep all Motion manual.
- [x] Test Simple previews, ticketed comparison, Apply, Restore, profile precedence, hybrid hardware, battery, resizing, HDR and memory constraints.
- [x] Remove automatic whole-frame reduction from default Motion. Separate estimation, synthesis, input and output reporting. Measure retained originals against reduced-size paths.
- [x] Keep shader size guards, choose conventional scaling or restoration when appropriate, negotiate direct decoding and offer an explicit renderer restart.
- [x] Pin the portable VS4 host, test both Windows playback libraries with real MVTools under Wine, probe optical-flow registration and keep hardware verification separate.
- [x] Separate user-confirmed Windows streaming from application HDR and native PQ. Preserve SDR mapping on the reported laptop.
- [ ] Run the physical Windows 11 matrix, including clean online installation, cancellation, rollback, HDR panel behavior, GPU switching, actual vendor output and sustained pacing. Samsung TV deferred.
- [ ] Validate picture preferences on authorized representative footage and profile hardware readback latency. Keep RIFE weights external pending rights and driver validation.

### 4.6 Playback stability, audio integrity and media inspection

The owner tested the 4.5 baseline at `fca2650`. [Implementation](docs/STAGE_4_6_IMPLEMENTATION_REPORT.md) · [Measured results](docs/STAGE_4_6_PERFORMANCE_REPORT.md) · [Physical checks](docs/STAGE_4_6_HARDWARE_TESTING.md)

- [x] Keep volume, mute, speed and delays coherent through delayed commands. Reconcile seeking after playback restart, reject stale polls, cancel on replacement and animate from backend time.
- [x] Audit player gain writes, set explicit neutral audio defaults, expose read-only diagnostics and a bounded opt-in state log. Compare controlled stereo PCM against decoded references including 5.1 downmix and boost.
- [x] Separate portable host probes and process errors. Validate cached archives and staged binaries, test MVTools frames and restore prior tools after failed verification.
- [x] Remove automatic CPU Motion fallback. Show real route, compute evidence, sizes, cadence, timing estimates and failure reasons. Keep Motion manually enabled and Preserve Resolution intact.
- [x] Add Media information, private copy, stream-rate provenance and guarded rate-aware recommendations without another decoder or folder scan.
- [ ] Correlate an actual Windows loudness event against the local trace and opt-in loopback. Verify endpoint changes, fullscreen, rapid input and paused seeks in WebView2.
- [ ] Verify clean install, cancellation, in-place repair, restart, rollback and optional NVIDIA processing on Windows 11. Record the precise failure stage if the original issue recurs.
- [ ] Measure native GPU Motion, cadence, drops, quality and thermal stability on the laptop. Keep unsupported engines marked unverified.

Stage 4.6 owner acceptance at `578c569` covers audio, volume, timeline, detection, Auto Enhance, media information, upscaling and HDR classification. [Plugin repair and manual Motion verification](docs/STAGE_4_PLUGIN_MAINTENANCE.md) remain independent physical checks.

## 5. Serverless Watch Together

[Implementation and scope](docs/STAGE_5_IMPLEMENTATION_REPORT.md) · [Physical test procedure](docs/STAGE_5_TESTING.md) · [Measurements](docs/STAGE_5_PERFORMANCE_REPORT.md)

Implementation checks below cover code and local verification. The physical exit gate remains open.

- [x] Create zero-account `iroh` rooms using ephemeral peer identities and authenticated encrypted connections. Encode the host endpoint and a high-entropy expiring invite in a copyable room code. Support join approval, invite rotation, leave, kick and room closure.
- [x] Try direct NAT traversal first. Explain optional discovery and relay traffic, support direct-only operation and surface connection type, timeout and retry. Require no central OpenPlayer room service. Keep ordinary local playback offline.
- [x] Verify matching files using a streaming BLAKE3 digest and duration before enabling sync. Show progress and cancellation, compare room-scoped proofs and reject mismatches with a local file picker. Keep media bytes, absolute paths and stable library identifiers private.
- [x] Define a versioned protocol for ready state, host authority, play, pause, seek, speed, subtitle selection and delay. Send sequence numbers, timestamps and periodic state snapshots. Reject stale, duplicate, malformed and unauthorized actions.
- [x] Match subtitle tracks by language, title and content identity where available. Handle missing translations explicitly and allow a local subtitle preference. Share neither subtitle text nor files implicitly.
- [x] Estimate peer clock offset and drift with monotonic timestamps. Correct small drift with bounded temporary speed changes and large drift by seeking. Keep pauses exact and avoid feedback loops between local events and remote commands.
- [x] Handle reconnect with backoff, identity and file revalidation, a fresh authoritative snapshot and cancellation. Handle host departure with explicit transfer or room closure. Let users return to local playback immediately.

- [ ] Complete and record the physical Windows 11 x64 direct and relay runs.

**Exit check** — Run three peers across two networks for 30 minutes. Exercise direct and relayed sessions, duplicate messages, 150 ms simulated latency, 2% packet loss, a wrong file and a 30-second disconnect. Target ≤150 ms steady-state skew and recovery within 3 seconds of a successful rejoin.

### 5.1 Original streaming and 5.2 communication

- [x] Gate verified originals on a direct-only room, host approval and explicit share and receive actions. Test byte ranges and source revocation with local QUIC peers. See [Direct Stream](docs/STAGE_5_1_STREAMING.md).
- [x] Exercise two real libmpv instances with both original delivery and independent matching files. Cover Unicode chat, reactions, throttling and session-only history. See [communication](docs/STAGE_5_2_COMMUNICATION.md).
- [ ] Validate cross-network streaming and rejoin under contention. Implement adaptive remux or transcode with explicit resource budgets, then evaluate voice and browser participation with consent and authenticated signaling.

## 6. Smart subtitles and audio

- [x] Exercise dual local captions, millisecond timing controls, transcript extraction, activity matching, replay and corrected-copy safeguards. [Subtitle evidence](docs/STAGE_6_SUBTITLES.md)
- [x] Exercise the EQ, preset and normalization graphs and bypass in libmpv. Measure the original audio with FFmpeg. [Audio evidence](docs/STAGE_6_AUDIO.md)

The following broader checks include unverified native behavior and remain open.

- [ ] Load embedded and external SRT and ASS tracks. Handle BOMs, Unicode, legacy encodings, font fallback, RTL, CJK, overlapping cues and ASS positioning. Preserve styling where requested and expose font, size, outline, background and safe margins.
- [ ] Provide independent delay nudges, numeric entry and reset in milliseconds. Show whether subtitles are earlier or later. Store optional per-file offsets and keep original files intact.
- [ ] Add one-click local voice activity detection (VAD) alignment. Compare speech intervals with cues, estimate offset and gradual drift, show confidence and preview, and support cancel, apply, undo and export as a copy. Handle silence, music and mismatched cuts without applying low-confidence changes.
- [ ] Test known ±2-second offsets and progressive drift against labeled speech. Target median timing error ≤150 ms on the reference set. Flag discontinuities for manual review and preserve ASS style and metadata on export.
- [ ] Add opt-in in-app subtitle search through documented provider APIs. Explain outbound data before search and keep credentials in Windows Credential Manager. Support file hash, title, language, release group, SDH and .ass/.srt filters with ranked results, source and preview.
- [ ] Validate downloaded content, encoding, type, size and archive paths. Handle authentication, provider rate limits, offline operation and retries. Let the user choose temporary load or an explicit save location.
- [ ] Display two subtitle tracks simultaneously with independent selection, styling, delay and top/bottom placement. Prevent collisions with each other and controls. Replay the last spoken line with configurable lead-in and a defined fallback when no cue exists.
- [ ] Offer audio device selection, stereo downmix, channel layout and A/V delay. Recover from unplugged headphones, Bluetooth changes and default-device changes. Verify 2.0, 5.1 and 7.1 routing.
- [ ] Implement EBU R128 loudness measurement and normalization, with a configurable target, true-peak limiting and bypass. Verify a reference file against −23 LUFS ±1 LU and ≤−1 dBTP. Expose any latency and keep seeking synchronized.
- [ ] Add Dialogue Clarity / Voice Boost with bounded gain and a stereo fallback. Verify speech intelligibility and absence of clipping. Check pitch preservation at 1.25×, 1.5×, 1.75× and 2× with a known tone and speech.

**Exit check** — Load a bilingual episode, align drifted subtitles, adjust one track, replay a line and change playback speed and audio devices. Verify timing after seeks and compare processed audio against bypass. Repeat with provider access disabled.

## 7. Navigation, screenshots and export

- [x] Check bounded chapter suggestions, review, undo and cross-episode audio matching with test data. [Navigation](docs/STAGE_7_NAVIGATION.md)
- [x] Run MP4, MKV, WebM, GIF, subtitle burn-in, cancellation and synthetic SDR still tests with FFmpeg. [Capture](docs/STAGE_7_EXPORT.md)

- [ ] Detect likely openings and endings locally, starting with chapter names and adding silence, black-frame and repeated audio fingerprints across episodes. Bound background CPU and storage and support cancellation and cache deletion.
- [ ] Show Skip Opening or Skip Ending only in a confident segment. Let the user dismiss, undo or correct it. Check cold opens, recaps, credits, post-credit scenes and ordinary silent scenes for false positives.
- [ ] Capture the displayed frame as PNG on demand, including during pause and frame stepping. Support source versus displayed resolution, subtitles on/off, HDR-to-SDR conversion and clipboard or disk output. Exclude player controls.
- [ ] Provide a trim editor with in/out points, frame adjustment, loop preview, duration, estimated size and output location. Reject empty ranges and out-of-bounds times. Keep export independent of the live playback position.
- [ ] Use FFmpeg to export clips with keyframe-aware stream copy or accurate re-encode. Offer GIF scale, frame rate and palette controls. Support optional burned-in subtitles with selected tracks, fonts and delays. Check duration, first/last frames and A/V sync.
- [ ] Offer disk save and Windows clipboard delivery for PNG, clip and GIF. Use file-drop clipboard data for video and animated GIF when necessary. Keep referenced files alive long enough to paste, disclose temporary storage and clean up expired exports.
- [ ] Sanitize names, handle collisions and low disk space, confirm overwrite, write temporary output and finalize atomically. Report progress and allow cancellation with cleanup. Ensure paths containing quotes or Unicode pass as arguments without shell interpretation.

**Exit check** — Export a paused frame, an exact ten-second clip and an animated GIF with subtitles. Reopen disk outputs and paste clipboard exports into compatible apps. Verify cancel and disk-full cases preserve existing files.

## 8. Plugins, native MCP and security

Apply the input and FFI rules from the first feature onward. Finish the shared permission model before enabling third-party code or automation.

- [x] Validate the initial import-free [Wasmi ABI](docs/STAGE_8_PLUGINS.md), bounded execution, local examples, denial, one-use access and traps. Retain more powerful host calls for separate review.
- [x] Verify the default-off [MCP service](docs/STAGE_8_MCP.md), header and size checks, revocation, stop and the packaged stdio adapter. Future tools and client interoperability are separate gates.

### 8.1 Trust boundaries

- [ ] Isolate `unsafe` FFI in small reviewed modules for mpv and Windows APIs. Document ABI, buffer size, ownership, lifetimes, thread requirements and destruction order. Pair each property type with its libmpv format and test missing symbols, invalid handles, null returns and shutdown races.
- [ ] Restrict DLL loading to trusted absolute paths and approved dependency locations. Check architecture and API compatibility. Handle absent or mismatched DLLs with recovery instructions and keep diagnostics usable.
- [ ] Validate typed Tauri commands, media paths, finite numbers, ranges, lengths, encodings and IDs in Rust. Restrict WebView origins, CSP and capabilities. Reject unexpected URLs, device paths, traversal, symlink escapes and unapproved network references.
- [ ] Limit parser, archive, image and message sizes. Fuzz malformed media metadata, subtitles, playlists, room messages and plugin manifests. Redact paths, invite codes, tokens and media titles from shared logs.
- [ ] Centralize permissions by caller, action and resource. Default to deny, offer allow once, session grants and revocation, and keep a local clearable audit history. Verify revocation takes effect during active sessions.

### 8.2 Extension host and browser

- [ ] Specify versioned interfaces for video filters, audio DSP, subtitle providers and UI panels. Provide sample packages, compatibility rules, manifests and host error handling. Keep a stable fallback when an extension is unavailable.
- [ ] Broaden the bounded Wasmi host, evaluating `wasmtime` where justified, with bounded memory, fuel, deadlines and cancellation. Grant filesystem, network, clipboard and player operations individually through host calls. Block ambient access to processes, environment secrets, native libraries and arbitrary IPC.
- [ ] Treat GLSL as a separate GPU execution path. Inspect shader passes, resource bindings, dimensions and file includes. Enforce size and pass limits, monitor frame time, recover from compilation or device failures and disable repeatedly failing filters.
- [ ] Build an in-app plugin browser with opt-in catalog refresh, search, compatibility, publisher, version, requested permissions and license. Verify package signatures and hashes, prevent archive escapes, stage updates atomically and prompt for additional permissions.
- [ ] Support install, enable, disable, update, rollback, uninstall and local import. Isolate plugin UI from privileged Tauri commands. Test a crash, infinite loop, denied network request, malicious archive and startup recovery with all extensions disabled.

### 8.3 Native MCP

- [ ] Ship the local Model Context Protocol server **disabled by default**. Require explicit enablement for stdio or HTTP. Bind HTTP exclusively to `127.0.0.1` on an available port. Support streaming responses with SSE where required. Show transport, connection state and a stop control.
- [ ] Require authenticated local clients, validate HTTP Host and Origin, reject unexpected methods and enforce payload, rate and timeout limits. Rotate credentials and close active sessions on disable. Verify no listener on startup, LAN interfaces, IPv6 wildcard or after shutdown.
- [ ] Define distinct permissions for reading status, searching subtitle timestamps, seeking, playback control, changing display profiles, fetching or syncing subtitles and exporting clips. Preview external requests and output destinations. Require confirmation for writes and network access outside existing grants.
- [ ] Expose typed actions with constrained arguments. Return only authorized fields. Treat media and subtitle text as untrusted data. Prevent arbitrary shell, file, mpv and plugin execution through MCP.
- [ ] Test an approved client, an unknown client, expired grants, spoofed origins, oversized requests and revocation mid-session. Confirm denied actions cause zero playback, file or network side effects.

**Exit check** — Start with fresh settings and verify offline playback, disabled MCP and empty grants. Enable one plugin and one local client, grant a single action, deny another, revoke both and confirm the player remains usable.

## 9. Windows 11 x64 polish, bug fixes and release

### Private Windows Beta 1 after Stage 5

- [x] Produce a per-user NSIS installer, portable ZIP, hashes, bilingual instructions and notices with the same pinned runtime. See [Beta 1 report](docs/BETA_1_RELEASE_REPORT.md).
- [x] Exercise Wine x64 installation, repair, optional registration, downgrade refusal, uninstall and reinstall. Compare installed and portable files with staging and run local media and direct room harnesses.
- [x] Add a manual Windows build, optional trusted signing hooks and native verification script. See [release engineering](docs/RELEASE_ENGINEERING.md).
- [ ] Rehearse the hosted MSVC pipeline and [native acceptance matrix](docs/BETA_1_TESTING.md), including WebView2, Defender, SmartScreen, physical playback and two-network direct and relay rooms.
- [ ] Resolve complete corresponding-source delivery for the GPL playback stack before forwarding. Confirm signer and release authorization separately before any public publication.


### Private Windows Beta 2

- [x] Package the Windows x64 desktop executable with pinned playback and standalone FFmpeg libraries, portable ZIP, trilingual guides, dependency notices, source materials, checksums and a payload manifest.
- [x] Inspect rendered player states and exercise theme, search, language, editor shortcuts and recovery in Chromium. Compare Windows x64 installation and portable contents against staging under Wine.
- [ ] Complete physical testing in the [owner guide](docs/BETA_2_TESTING.md). Confirm trusted signing and MSIX deployment and reconcile transitive GPL source before any redistribution.

### 9.1 Native validation and recovery

- [x] Generate and decode [15 synthetic inputs](scripts/check-beta-media.py) with duration, stream and hash inventory, including a dual-language chapter fixture, rotated and short files. Reject the separate truncated MP4. Reproduce the external primary subtitle restoration test.
- [x] Repeat 20 headless Windows x64 cycles under Wine, each covering playback, two-track studio, a real local two-peer room, MCP and plugin permissions. [Evidence](docs/PERFORMANCE_AUDIT.md)
- [ ] Maintain a small redistributable fixture set with expected duration, tracks, chapters and hashes. Cover MP4, MKV, WebM, AVI, MOV, MPEG-TS, H.264, HEVC Main10, AV1, VP9, MPEG-2, AAC, FLAC, Opus, MP3, variable frame rate, HDR10 and damaged or truncated inputs.
- [ ] Run the native Windows matrix on Intel, AMD and NVIDIA, hybrid laptops and software fallback. Include 1080p and 4K, mixed DPI, HDR/SDR, external docks, dual displays, fullscreen Alt+Tab, lock/unlock, sleep/resume, minimize/restore and device removal.
- [ ] Test clean install, upgrade, file associations, Explorer launch, multiple files, long paths, missing WebView2 or mpv DLL, denied permissions, offline startup and uninstall with explicit data-retention choices.
- [ ] Stress rapid file changes, scrubbing, track switching, repeated fullscreen transitions, long queues, plugin failures and closing during export. Run a two-hour playback soak, record memory, handles, frame drops, drift and CPU/GPU usage, and investigate sustained growth.
- [ ] Provide clear errors with retry, choose another file, restore defaults or safe mode as applicable. Recover after a crash without reopening a crash loop. Keep rotating diagnostics local and offer a redacted export with explicit consent.
- [ ] Run keyboard, Narrator, contrast, reduced-motion and focus regression checks in both themes. Verify no cut-off controls or untranslated placeholders, check empty states and verify playback still works with all network-dependent features disabled.
- [ ] Triage failures by severity and reproducibility. Fix data loss, security, crash, hang and broken primary playback defects before release. Add regression tests for each fix, rerun affected scenarios and document remaining limitations with workarounds.

### 9.2 GitHub Actions and distribution

- [x] Configure [read-only Windows CI](.github/workflows/windows-checks.yml) for application changes on pull requests and main. Pin actions and toolchains. Check formatting, Clippy, locked workspace tests, the production UI and Playwright. Keep [packaging](.github/workflows/windows-beta.yml) manually triggered.
- [x] Run the [MSVC private beta workflow](https://github.com/Johann-Constantine/OpenPlayer/actions/runs/51193643488) through runtime preflight, installation, same-version update, uninstall and reinstall. Verify packaged media fixtures, local two-player sessions and stdio on Windows Server 2022. Signing and uploads were skipped.
- [ ] Verify development and embedded-asset startup paths on a native Windows desktop with WebView2.
- [ ] Fetch pinned Windows libmpv and FFmpeg artifacts from trusted sources with digest checks. Run the lifecycle fixture test on CI and the D3D11, WebView2, hardware decode and HDR tests on an interactive Windows runner or documented physical test machine. Report skipped jobs separately.
- [ ] Review distribution rights for the precise FFmpeg, libmpv, libplacebo, shader, font, model and plugin builds. Include required notices, source offers and a dependency inventory. Exclude user-provided vendor runtimes and secrets.
- [ ] Build a versioned Windows x64 **.exe** distribution with required runtime DLLs and WebView2 detection. Create an **MSIX** with matching identity, version, architecture, icons, associations and least-privilege capabilities. Verify both packages run outside the source tree.
- [ ] Use protected GitHub Actions release jobs for version tags. Verify the tag against package versions, sign and timestamp Windows artifacts using protected credentials, verify signatures and generate SHA-256 checksums and provenance.
- [ ] Install both release candidates on clean Windows 11 x64 machines. Open files offline, verify playback, upgrade from the previous package, roll back and uninstall. Confirm no remaining player processes or MCP listeners.
- [ ] Update setup instructions, user guide, shortcut reference, privacy and permission disclosures, troubleshooting and release notes. Attach tested packages, checksums and notices to a draft GitHub release for review.

**Release decision** — Record the exact tested commit and package hashes, native test results, open limitations and the decision for each conditional vendor integration. Publish only the reviewed, signed artifacts after approval. Keep the last known working release available for rollback.
