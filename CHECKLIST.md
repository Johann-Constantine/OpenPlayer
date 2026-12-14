# OpenPlayer master checklist

Build for Windows 11 x64 first. Keep playback, profile policy and media processing independent of Tauri and the operating system. Local playback must work offline with no account, sign-in or central OpenPlayer service. Keep the core MIT-licensed and track third-party licenses separately.

## How to use this plan

Work from top to bottom. Check an item when its behavior passes the stated checks. Record the commit, test command or manual steps, result and relevant OS, GPU, driver and display in the change that closes it. Keep unavailable hardware checks open. Log a reproducible defect with expected and actual results for every failed check. Reopen the affected item on regression.

The Windows desktop implementation starts at [8440de9](https://github.com/Johann-Constantine/OpenPlayer/commit/8440de991fa6d180f3575f4215d6123a42c8206e). The values below for timing, performance, keyboard bindings and quality tests are proposed defaults. Review them using real playback measurements.

### Baseline and design decision

- [x] Establish the Rust Cargo workspace with `crates/playback`, `crates/hardware` and `apps/desktop`, including the React, TypeScript and Tailwind UI, dependency lockfiles and Windows build instructions.
- [x] Implement local libmpv loading, basic transport, Win32 video embedding, DXGI and DisplayConfig queries, automatic and compatibility profiles, and a preliminary hardware panel.
- [x] Cross-build the Windows x64 executable and run the profile, local playback and embedded D3D11 smoke tests under Wine. See the [build and test instructions](README.md#verify-phase-1).
- [ ] **Choose the UI direction with the owner before changing the interface.** Record the choice, including any combination of Fluent, floating controls and minimal cinema styling. Use it for the windowed, fullscreen, audio-only, empty, error and settings views.
- [ ] Reproduce the baseline on native Windows 11 x64 with MSVC, WebView2 and a verified x64 mpv DLL. Run both opt-in tests in the README. Confirm visible frames, audible sound, keyboard focus, file picker and drag-and-drop in the actual Tauri app.

## 1. Core player and everyday controls

### 1.1 Reliable playback and window layout

- [ ] Define one authoritative playback state in Rust. Cover idle, opening, playing, paused, seeking, buffering, ended and failed. Assign each open a generation so delayed events from a previous file cannot overwrite a newer selection.
- [ ] Isolate libmpv calls from the UI thread. Serialize changes, coalesce slider updates and handle event queue overflow by refreshing state. Verify rapid open, seek, stop and close without deadlocks, stuck audio or orphan windows.
- [ ] Open local files from Ctrl+O, Explorer **Open with**, command-line arguments and drops on the WebView2 and native video areas. Test spaces, Unicode, long paths, read-only files, missing files and unsupported media. Keep network references and external scripts off by default.
- [ ] Verify play, pause, stop, replay, volume, mute, elapsed/remaining time and audio-only artwork or fallback. Disable unavailable actions for unknown duration and unseekable inputs. Restore volume and mute across restarts.
- [ ] Prototype the chosen controls above the native mpv child HWND. Verify video and WebView2 stacking, DPI conversion, pointer capture, keyboard focus and subtitle clearance before styling. Show and hide the controls without resizing the video or changing its aspect ratio.
- [ ] Before styling the first controls, define semantic CSS custom properties for surfaces, video overlays, text, icons, focus, selection, borders, accent, danger, spacing, typography, radius, shadows, opacity and motion. Map Tailwind utilities to these tokens. Keep theme values out of component logic.
- [ ] Ship **Dark**, **Light** and **System** options with a quick toggle. Apply the saved choice before first paint, follow Windows changes in System mode and update title bar, menus, tooltips, sliders and drawers live. Keep video color processing independent of the UI theme.
- [ ] Implement true borderless fullscreen on the active monitor. Fill its physical bounds, cover the taskbar and remove title bar, borders and reserved control space. Restore exact window size, position and maximized state on exit, including after unplugging that display.
- [ ] Hide floating controls and cursor together after **2 seconds** of fullscreen inactivity during playback. Restore them on pointer movement, keyboard input or touch. Keep them visible while paused, focused by keyboard, dragging, hovering a control or using a menu or drawer. Restore the cursor on exit, focus loss and errors.
- [ ] Keep the full seek bar above the transport and outside the scrolling Settings and queue content. Pin it while a drawer is open, including at 640 × 480 and 200% scaling. Verify dragging never closes Settings or changes the video geometry.
- [ ] Show a clamped hover timestamp and chapter name above the pointer. Support click-to-seek, drag preview, release-to-commit, Escape to cancel, touch scrubbing and keyboard steps. Preserve the pre-drag pause state and handle both ends of multi-hour files.
- [ ] Expose audio and subtitle menus with current selection, language, title, codec, channel count, default, forced and SDH flags where available. Include subtitles Off and Load external file. Switch in place, handle missing tracks and reset stale selections on file change.
- [ ] Add a speed menu with 0.5×, 0.75×, 1×, 1.25×, 1.5×, 1.75× and 2×, fine adjustment and reset. Reflect actual engine speed, preserve pitch and verify A/V sync after seeking.
- [ ] Offer original aspect, fit, fill, 4:3 and 16:9 with reset. Support deinterlace Auto, On and Off. Test anamorphic, rotated, interlaced and progressive media for correct geometry and field order.
- [ ] Add chapter list and markers, previous/next chapter and A–B loop. Show and edit both endpoints, reject B ≤ A, repeat on the selected interval and clear on stop or file change.

### 1.2 Queue, history and shortcuts

- [ ] Drop multiple files or folders into an ordered queue. Distinguish Play now, Play next and Append. Skip inaccessible entries with a summary, avoid recursive link cycles and let users cancel a large import.
- [ ] Support drag and keyboard reorder, remove, clear, previous/next, shuffle, repeat one/all/off and end-of-queue behavior. Keep the playing item stable through reorder and specify the next item when it is removed.
- [ ] Save and reopen local M3U8 playlists with relative paths and Unicode. Resolve entries against the playlist directory, reject remote or nested references and report missing entries without blocking the rest.
- [ ] Store recent files and resume positions locally after a successful open. Offer Resume or Start over for unfinished media. Handle moves and deletions, cap history, remove one or all entries and provide a history-off mode that stops new writes.
- [ ] Implement the shortcut map below through one command registry shared by menus, tooltips, keyboard help and remapping. Bind later-feature actions when their features ship. Test keyboard-only operation with focus in the video, controls, drawer, file picker and text fields.
- [ ] Provide shortcut search, conflict warnings, reassignment, unbind and reset. Respect Windows-reserved combinations, localized keyboard layouts, editable fields, held keys and screen reader navigation.

| Action | Proposed Windows shortcuts |
| --- | --- |
| Open, add to queue, recent files, quit | Ctrl+O, Ctrl+Shift+O, Ctrl+R, Alt+F4 |
| Play/pause, stop, previous/next file | Space, S, Ctrl+Left/Right |
| Seek 5 seconds, seek 30 seconds, go to time | Left/Right, Shift+Left/Right, Ctrl+G |
| Previous/next chapter, frame back/forward while paused | Page Up/Down, comma/period |
| Volume, mute, audio track menu | Up/Down, M, A |
| Subtitle menu, subtitles on/off, load subtitles | T, V, Ctrl+L |
| Subtitle delay −/+ 50 ms, reset, replay last line | Z/X, Ctrl+0, R |
| Slow down, speed up, normal speed | [ and ], Backspace |
| Set loop start, set loop end, clear loop | I, O, Ctrl+Backspace |
| Cycle aspect ratio, deinterlace, skip detected segment | C, D, Shift+Enter |
| Fullscreen, close topmost overlay or exit fullscreen | F or double-click video, Escape |
| Queue, Settings, shortcut help, move focus | Ctrl+P, Ctrl+comma, F1, Tab/Shift+Tab |
| Screenshot, clip editor, GIF editor | Ctrl+Shift+S, Ctrl+K, Ctrl+Shift+G |

**Exit check** — Play two videos and an audio file in sequence. At 100%, 150% and 200% DPI, time the fullscreen fade, reveal the cursor, change tracks, seek with Settings open, loop a segment, exit fullscreen and resume after restart.

## 2. Settings, accessibility and customization

- [ ] Use a right-side drawer with persistent section navigation, scrollable contents and a visible close control. In compact windows, fit the drawer above the pinned timeline. Escape closes the innermost menu first and returns focus to its opener.
- [ ] Build **Simple Settings** with Theme, Profiles, Subtitles and Shortcuts. Include appearance, automatic or manual media preset, preferred languages, subtitle visibility/style and searchable key bindings. Show only functional controls.
- [ ] Build **Advanced Settings** with Hardware/DXGI, Decoder, Tone Mapping, Shaders, MCP and Security permissions as each subsystem lands. Show detected versus requested versus active values, fallback reasons and reset per section.
- [ ] Persist versioned preferences in the Windows app-data directory. Test atomic writes, migration, unknown keys, corrupt-file recovery, read-only storage, restore defaults and a safe startup that disables custom filters and extensions.
- [ ] Allow future theme overrides through validated token values. Prove that accent, density and corner radius can change without component edits. Reject executable CSS, external URLs and unreadable contrast combinations.
- [ ] Test both modes over bright and dark footage. Meet WCAG AA contrast, visible focus, named controls, meaningful slider values, high contrast, reduced motion and Windows Narrator. Check long translated labels, text scaling and narrow layouts.

**Exit check** — Change theme during fullscreen playback, open both settings views, seek without closing them and restart. Verify the selected theme loads without a flash and that reset and migration preserve unrelated preferences.

## 3. Hardware and display auto-scanner

- [ ] On startup enumerate CPU model and logical cores, DXGI adapters, vendor/device IDs, driver versions, dedicated memory and D3D11 video decode capabilities. Probe codec, profile, bit depth and resolution support. Distinguish hardware from software adapters and identify the adapter driving each output.
- [ ] Correlate HWND, HMONITOR, DXGI output and DisplayConfig source/target paths. Record active resolution, refresh as a rational, DPI, bit depth, HDR capability and current HDR state, SDR white level, peak nits, primaries and gamut. Label absent readings Unknown and identify estimated values.
- [ ] Respond to Windows display, device and DPI changes plus window moves. Debounce bursts, retry topology changes during enumeration and retain a periodic fallback. Refresh the enabled-display list while playback is paused and while playing.
- [ ] Identify internal panels, HDMI, DisplayPort and USB-tunneled DisplayPort. Report the transport Windows exposes for USB-C Alt Mode. Verify dock attach/detach, HDMI TV power cycling, duplicate display names, mirrored output and remote sessions.
- [ ] Choose the monitor with the largest window overlap and stabilize ties to avoid repeated switching. Key overrides by stable display identity. On disconnect, recover to a visible monitor and recompute the profile without losing pause state, timestamp, tracks or volume.
- [ ] Select D3D11VA only when supported by the active adapter and content. Provide Auto, hardware and software choices, a safe fallback after device loss and an explanation of the decoder actually in use.
- [ ] Switch player output automatically between HDR10 PQ/BT.2020 and SDR BT.709 as Windows HDR mode and active output change. Honor SDR white and reported peak, handle missing metadata conservatively, and verify swap-chain color space and tone mapping. Leave Windows display preferences under user control.
- [ ] Apply decoder, scaling and tone-mapping changes transactionally. If one setting fails, restore a working configuration, show the fallback and allow retry. Compare requested and effective values in Advanced Settings.

**Exit check** — Move a playing HDR10 clip between a 60 Hz SDR panel and a 4K HDR display, toggle Windows HDR, unplug the active output, reconnect and repeat while paused. Record monitor IDs, decoder, output color space, dropped frames and playback continuity. Check 24, 60, 120 and 144 Hz where available.

## 4. Rendering, media profiles and lighting-only HDR

- [ ] Keep FFmpeg decode and libplacebo processing on the libmpv `gpu-next` path. Measure the D3D11 baseline before evaluating Vulkan or wgpu interop. Track upload/copy cost, frame time, VRAM and dropped frames at 1080p and 4K.
- [ ] Define an ordered pipeline for decode, deinterlace, chroma reconstruction, cleanup, scaling, lighting, tone mapping, dithering and subtitle composition. Keep subtitles and UI outside enhancement passes. Offer instant bypass and a resettable before/after view.
- [ ] Implement Anime with edge-preserving scaling and restrained debanding, Live-Action with grain and skin-tone preservation, and Low-Bitrate Web with bounded artifact reduction and sharpening. Provide Original and per-file overrides. Test profile switching without restarting playback.
- [ ] Integrate reviewed mpv-compatible GLSL versions of Anime4K, FSRCNNX and KrigBilateral plus debanding. Record source, license, checksum, input scale, render stage and GPU requirements for each. Avoid stacking incompatible scalers. Isolate a failing filter and restore playback.
- [ ] For each preset, compare fine line art, subtitles, film grain, dark gradients, motion and blocky web clips against Original. Record frame-time percentiles and downgrade overspending filters in a visible order when sustained playback misses its frame budget.
- [ ] Build a clean-room **Lighting-Only HDR** path. Decode transfer functions to linear light, derive luminance, predict a bounded single-channel gain map and apply a common per-pixel RGB multiplier. Preserve source geometry, hue and detail before gamut mapping. Keep the original frame available for bypass.
- [ ] Stabilize the gain map using optical flow, confidence and occlusion checks. Reset history on cuts, seeks, discontinuities and resolution changes. Clamp highlights to the target display and offer strength, preview and Off.
- [ ] Test faces, anime line art, fast pans, flashes, cuts and low light with aligned reference frames. Require pixel-identical bypass, zero spatial displacement of edges, stable chromaticity for unclipped pixels and no visible trails, pumping or highlight clipping. Record model provenance and CPU/GPU costs.
- [ ] Keep optional NVIDIA RTX Video HDR/VSR behind a separate opt-in adapter. Detect compatible GPU, driver and runtime, disable overlapping enhancement stages and verify failure or removal restores the open-source path.
- [ ] Treat a bring-your-own-runtime DLSS 5 hook as conditional on a documented, permitted API that supports the required media inputs and optical flow. Verify version, architecture, provenance and licensing before loading. If unavailable, record the limitation and keep the integration unavailable. Never bundle proprietary runtimes without distribution rights.

**Exit check** — Capture side-by-side quality results and performance traces for all three presets, SDR and HDR, on integrated and discrete GPUs. Verify safe fallback on unsupported hardware and clean startup without optional runtimes.

## 5. Serverless Watch Together

- [ ] Create zero-account `iroh` rooms using ephemeral peer identities and authenticated encrypted connections. Encode the host endpoint and a high-entropy expiring invite in a copyable room code. Support join approval, invite rotation, leave, kick and room closure.
- [ ] Try direct NAT traversal first. Explain optional discovery and relay traffic, support direct-only operation and surface connection type, timeout and retry. Require no central OpenPlayer room service. Keep ordinary local playback offline.
- [ ] Verify matching files using a streaming BLAKE3 digest and duration before enabling sync. Show progress and cancellation, compare room-scoped proofs and reject mismatches with a local file picker. Keep media bytes, absolute paths and stable library identifiers private.
- [ ] Define a versioned protocol for ready state, host authority, play, pause, seek, speed, subtitle selection and delay. Send sequence numbers, timestamps and periodic state snapshots. Reject stale, duplicate, malformed and unauthorized actions.
- [ ] Match subtitle tracks by language, title and content identity where available. Handle missing translations explicitly and allow a local subtitle preference. Share neither subtitle text nor files implicitly.
- [ ] Estimate peer clock offset and drift with monotonic timestamps. Correct small drift with bounded temporary speed changes and large drift by seeking. Keep pauses exact and avoid feedback loops between local events and remote commands.
- [ ] Handle reconnect with backoff, identity and file revalidation, a fresh authoritative snapshot and cancellation. Handle host departure with explicit transfer or room closure. Let users return to local playback immediately.

**Exit check** — Run three peers across two networks for 30 minutes. Exercise direct and relayed sessions, duplicate messages, 150 ms simulated latency, 2% packet loss, a wrong file and a 30-second disconnect. Target ≤150 ms steady-state skew and recovery within 3 seconds of a successful rejoin.

## 6. Smart subtitles and audio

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

### 8.1 Trust boundaries

- [ ] Isolate `unsafe` FFI in small reviewed modules for mpv and Windows APIs. Document ABI, buffer size, ownership, lifetimes, thread requirements and destruction order. Pair each property type with its libmpv format and test missing symbols, invalid handles, null returns and shutdown races.
- [ ] Restrict DLL loading to trusted absolute paths and approved dependency locations. Check architecture and API compatibility. Handle absent or mismatched DLLs with recovery instructions and keep diagnostics usable.
- [ ] Validate typed Tauri commands, media paths, finite numbers, ranges, lengths, encodings and IDs in Rust. Restrict WebView origins, CSP and capabilities. Reject unexpected URLs, device paths, traversal, symlink escapes and unapproved network references.
- [ ] Limit parser, archive, image and message sizes. Fuzz malformed media metadata, subtitles, playlists, room messages and plugin manifests. Redact paths, invite codes, tokens and media titles from shared logs.
- [ ] Centralize permissions by caller, action and resource. Default to deny, offer allow once, session grants and revocation, and keep a local clearable audit history. Verify revocation takes effect during active sessions.

### 8.2 Extension host and browser

- [ ] Specify versioned interfaces for video filters, audio DSP, subtitle providers and UI panels. Provide sample packages, compatibility rules, manifests and host error handling. Keep a stable fallback when an extension is unavailable.
- [ ] Run WebAssembly plugins in `wasmtime` with bounded memory, fuel, deadlines and cancellation. Grant filesystem, network, clipboard and player operations individually through host calls. Block ambient access to processes, environment secrets, native libraries and arbitrary IPC.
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

### 9.1 Native validation and recovery

- [ ] Maintain a small redistributable fixture set with expected duration, tracks, chapters and hashes. Cover MP4, MKV, WebM, AVI, MOV, MPEG-TS, H.264, HEVC Main10, AV1, VP9, MPEG-2, AAC, FLAC, Opus, MP3, variable frame rate, HDR10 and damaged or truncated inputs.
- [ ] Run the native Windows matrix on Intel, AMD and NVIDIA, hybrid laptops and software fallback. Include 1080p and 4K, mixed DPI, HDR/SDR, external docks, dual displays, fullscreen Alt+Tab, lock/unlock, sleep/resume, minimize/restore and device removal.
- [ ] Test clean install, upgrade, file associations, Explorer launch, multiple files, long paths, missing WebView2 or mpv DLL, denied permissions, offline startup and uninstall with explicit data-retention choices.
- [ ] Stress rapid file changes, scrubbing, track switching, repeated fullscreen transitions, long queues, plugin failures and closing during export. Run a two-hour playback soak, record memory, handles, frame drops, drift and CPU/GPU usage, and investigate sustained growth.
- [ ] Provide clear errors with retry, choose another file, restore defaults or safe mode as applicable. Recover after a crash without reopening a crash loop. Keep rotating diagnostics local and offer a redacted export with explicit consent.
- [ ] Run keyboard, Narrator, contrast, reduced-motion and focus regression checks in both themes. Verify no cut-off controls or untranslated placeholders, check empty states and verify playback still works with all network-dependent features disabled.
- [ ] Triage failures by severity and reproducibility. Fix data loss, security, crash, hang and broken primary playback defects before release. Add regression tests for each fix, rerun affected scenarios and document remaining limitations with workarounds.

### 9.2 GitHub Actions and distribution

- [ ] Add Windows x64 MSVC CI for pull requests and main. Pin actions and toolchains, install locked dependencies, run Rust formatting, Clippy, workspace tests, TypeScript checks, UI tests and the production frontend build. Verify both development and embedded-asset startup paths.
- [ ] Fetch pinned Windows libmpv and FFmpeg artifacts from trusted sources with digest checks. Run the lifecycle fixture test on CI and the D3D11, WebView2, hardware decode and HDR tests on an interactive Windows runner or documented physical test machine. Report skipped jobs separately.
- [ ] Review distribution rights for the precise FFmpeg, libmpv, libplacebo, shader, font, model and plugin builds. Include required notices, source offers and a dependency inventory. Exclude user-provided vendor runtimes and secrets.
- [ ] Build a versioned Windows x64 **.exe** distribution with required runtime DLLs and WebView2 detection. Create an **MSIX** with matching identity, version, architecture, icons, associations and least-privilege capabilities. Verify both packages run outside the source tree.
- [ ] Use protected GitHub Actions release jobs for version tags. Verify the tag against package versions, sign and timestamp Windows artifacts using protected credentials, verify signatures and generate SHA-256 checksums and provenance.
- [ ] Install both release candidates on clean Windows 11 x64 machines. Open files offline, verify playback, upgrade from the previous package, roll back and uninstall. Confirm no remaining player processes or MCP listeners.
- [ ] Update setup instructions, user guide, shortcut reference, privacy and permission disclosures, troubleshooting and release notes. Attach tested packages, checksums and notices to a draft GitHub release for review.

**Release decision** — Record the exact tested commit and package hashes, native test results, open limitations and the decision for each conditional vendor integration. Publish only the reviewed, signed artifacts after approval. Keep the last known working release available for rollback.
