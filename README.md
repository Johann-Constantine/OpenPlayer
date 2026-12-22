# OpenPlayer

OpenPlayer is an MIT-licensed desktop media player. Phase 1 targets Windows 11 x64 and plays local media with libmpv, FFmpeg, and libplacebo. The desktop interface uses Tauri v2 with React, TypeScript, and Tailwind. Playback requires no account or hosted service.

## Windows private Beta 2

See the [English, Turkish and Persian installation guide](docs/WINDOWS_INSTALLATION.md), [build report](docs/BETA_2_RELEASE_REPORT.md), [known issues](docs/BETA_2_KNOWN_ISSUES.md), [testing guide](docs/BETA_2_TESTING.md) and [rebuild instructions](docs/RELEASE_ENGINEERING.md). The owner packages are unsigned. There is no public binary release. Keep Windows security controls enabled. The [Beta 1 record](docs/BETA_1_RELEASE_REPORT.md) is retained for rollback.

From More or the right-click menu, open **Subtitles & audio** to select a second track, adjust caption timing, analyze local speech or change audio processing. Use **Ctrl+K** for clips, **Ctrl+Shift+G** for GIFs, **R** for subtitle replay outside a room and **Shift+Enter** for a visible skip suggestion. **Extensions & MCP** hosts local WebAssembly examples and opt-in loopback automation. Search Settings with **Ctrl+,** and choose Appearance for language, theme and settings transfer. Turkish and Persian translation coverage is partial.

[Subtitles](docs/STAGE_6_SUBTITLES.md) · [Sound](docs/STAGE_6_AUDIO.md) · [Navigation](docs/STAGE_7_NAVIGATION.md) · [Export](docs/STAGE_7_EXPORT.md) · [Extensions](docs/STAGE_8_PLUGINS.md) · [MCP](docs/STAGE_8_MCP.md) · [Privacy and security](docs/SECURITY_REVIEW.md)

## Watch Together

Open a local video and choose **Watch Together** in the header or right-click menu. Enter your display name, create a private room, and copy the invitation to someone you trust. They choose **Join a room**, paste it and select their own identical file. Admit them, wait for verification, and play. Each person keeps their own sound, enhancements and subtitle preferences.

For [Direct Stream](docs/STAGE_5_1_STREAMING.md), create a new direct-only room with admission enabled. Verify the file and choose **Share current video**. Only approve trusted people who may keep the whole original, including its embedded tracks. Guests choose **Watch direct stream**. Use **Stop sharing** to revoke access. Both modes support [session chat and reactions](docs/STAGE_5_2_COMMUNICATION.md). Voice, adaptive streaming and browser clients remain roadmap items.

No account, room directory or media upload is required. The invitation contains private connection details. Public iroh relays may assist connectivity unless you select **Direct connections only**. Some networks block direct connections. The Windows multi-network acceptance run remains open.

[Room guide](docs/STAGE_5_ROOM_MANAGEMENT.md) · [Privacy](docs/STAGE_5_PRIVACY.md) · [Implementation and tests](docs/STAGE_5_IMPLEMENTATION_REPORT.md) · [Plugin installation reports](docs/STAGE_4_PLUGIN_MAINTENANCE.md)

## Build on Windows 11 x64

Install the Visual Studio 2022 Build Tools with **Desktop development with C++** and a Windows SDK, the Microsoft Edge WebView2 Evergreen Runtime, Node.js 22.12 or newer, and Rust via rustup. Use the x64 MSVC toolchain. [Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/)

If the release executable already exists, close OpenPlayer and double-click **Start-OpenPlayer.cmd** in the checkout root. The launcher also works from PowerShell as shown below. It needs no administrator privileges.

The launcher reuses an existing DLL configured through `OPENPLAYER_MPV_DLL` or beside the player. If missing, the launcher checks its cache and the installed Beta 2 library against the pinned hash. When neither is available, it downloads the pinned [x64 development archive](https://github.com/shinchiro/mpv-winbuild-cmake/releases/tag/20261210) from GitHub and checks the archive and extracted DLL against SHA-256 hashes. It uses Windows tar, with a temporary hash-checked [7-Zip extractor](https://github.com/ip7z/7zip/releases/tag/26.06) as a fallback. It saves the DLL under `%LOCALAPPDATA%\OpenPlayer\runtime` and sets `OPENPLAYER_MPV_DLL` for the current Windows account so future builds can reuse it. Existing terminals may need reopening. The cached runtime works offline. Normal builds and direct app launches make no setup downloads.

From the checkout root in PowerShell:

```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc
npm --prefix apps/desktop/ui ci
npm --prefix apps/desktop/ui run build
cargo +stable-x86_64-pc-windows-msvc build --locked --release -p openplayer --features custom-protocol
.\scripts\Install-MediaTools.ps1
.\Start-OpenPlayer.cmd
```

The optional developer script reuses the installed private Beta 2 FFmpeg if it matches the pinned hash, otherwise it fetches and verifies the tool for analysis and exports. When the system Vulkan loader is missing it can also reuse the exact loader from the installed private package. The private installer already includes this tool and the Vulkan loader required by the Windows playback runtime.

For a manual or offline installation, use a trusted x64 libmpv 0.40 or newer development build with client API 2.x, FFmpeg, libplacebo and D3D11. Place `mpv-2.dll` or `libmpv-2.dll` and any dependent DLLs beside the executable or set `OPENPLAYER_MPV_DLL` to the absolute path of the main DLL. [mpv installation and build options](https://mpv.io/installation/)

The executable is `target\release\openplayer.exe`. For frontend hot reload, run `npm --prefix apps/desktop/ui run dev` in one terminal and `cargo +stable-x86_64-pc-windows-msvc run --locked -p openplayer` in another with the same DLL setting.

## Using the player

Open a file with **Ctrl+O**, drop files or a folder, or pass local paths to the executable. Select **Open URL** to play a direct HTTP(S) media stream. Recent files and resume points stay in the local WebView2 profile. Streams are excluded. Turn off history in **Settings → Playback** to clear it and stop recording new entries.

- Press **F** or double-click for fullscreen. Controls and cursor hide after two seconds of inactivity during playback. Move the mouse, tap or press a key to bring them back.
- Use the speed control beside the volume pill or right-click for tools. Hover over a track button to preview its menu. Touch and pen input expose the left rail and larger controls. Tap the lock icon or press **Ctrl+L** to leave just the unlock button.
- Use **Space** or **K** to pause, **J/L** to seek ten seconds and **P** for the queue. **Ctrl+S** saves a PNG with visible subtitles under Pictures/OpenPlayer. Right-click for chapters, A–B loop, track and delay controls.
- Press **Ctrl+,** for Settings or **F1** for searchable, editable shortcuts. The timeline remains usable with either drawer open. See [the shortcut table](CHECKLIST.md#12-queue-history-and-shortcuts).
- In Appearance, select Dark, Light or System and adjust the accent or hide delay. Theme files contain only mode, hex accent, corner radius and density. Engine options accept integer picture adjustments from −100 to 100.
- **Updates & About** contacts GitHub Releases when you choose **Check for Updates**. There is no automatic download or background check. Plugins and MCP remain future work.
- Press **E** or open the layers pill for [video enhancements](docs/stage-4.md). Start with Original, then try Cinema, Anime or Low-bitrate on SDR. Hold **B** for Original. Pause for split comparison on renderers that support GPU screenshot readback. Click **Smart Enhance** during playback to recall your saved SDR filter. Tune it in **Settings → Advanced → Video enhancements**. [Experimental scaling, HDR and motion](docs/STAGE_4_3_IMPLEMENTATION_REPORT.md) have separate hardware and timing requirements. The [third-party shader sources](crates/playback/shaders/README.md) retain their own licenses.

### Stage 4.6 on Windows

Press **Ctrl+I** for Media information, expand technical sections or copy a report without file details. Video rate in recommendations comes from the selected stream. **Advanced → Audio & subtitles** shows the backend, session, format and an optional local state trace.

**Automatic Motion no longer falls back to CPU interpolation.** Select an explicit engine to run FFmpeg or MVTools. High-refresh screens may require choosing GPU Motion explicitly and confirming its cost. **Manage optional components** now distinguishes probe failures and retains verified host archives. See the [Stage 4.6 report](docs/STAGE_4_6_IMPLEMENTATION_REPORT.md), [Windows verification](docs/STAGE_4_6_HARDWARE_TESTING.md) and [component repair](docs/STAGE_4_6_DEPENDENCY_REPAIR.md).

### Stage 4.5 on Windows

Open a video and go to **Settings → Video → Recommended for this video**. Recommend shows preliminary choices immediately, then refines them during playback. Preview temporarily, pause to compare and Apply for this video. Restore brings back your previous settings. Automatic is optional and respects manual profiles. Disabled stops analysis. See the [implementation and verification record](docs/STAGE_4_5_IMPLEMENTATION_REPORT.md).

**Motion requires manual selection.** Start with Preserve Resolution and a short SDR clip. Full-size CPU interpolation may miss deadlines. For display-rate GPU Motion install the optional playback engine in **Manage optional components** and restart. For MVTools or NVIDIA Optical Flow use the [verified host setup](docs/STAGE_4_5_DEPENDENCY_MANAGER.md). Use B for temporary bypass. The calibration under **Optimize for my PC** measures a reduced synthetic workload only.

Use **Video → HDR evidence** on the internal screen to distinguish Windows HDR, source, renderer output and vendor conversion. **Advanced → Video output** controls the decoder, color output, tone mapping and peak luminance. Leave the peak blank to use display information. **Advanced → Video enhancements** retains engine and shader controls. The experimental external converter is isolated, disabled by default and unverified. Do not run it on the RTX 3060 laptop.

[Stage 4.4 report](docs/STAGE_4_4_IMPLEMENTATION_REPORT.md) · [Compatibility](docs/STAGE_4_4_COMPATIBILITY_MATRIX.md) · [Windows testing](docs/STAGE_4_4_HARDWARE_TESTING.md)

### Stage 4.3 on Windows

Use [GPU Management](docs/gpu-management.md) under Advanced → Hardware to select a renderer for the next launch. Check the active adapter during playback. [Enhancement stacking](docs/enhancement-stacking.md) explains supported combinations and runtime recovery. Configure [Frame Generation](docs/frame-generation.md) under Advanced → Video enhancements. Motion is off by default. Start with 2× and a short SDR clip. Explicit frame caps can soften the picture. External plugins require explicit opt-in. The pinned DLL supports FFmpeg Motion and lacks the newer renderer's GPU Motion controls. Native vendor output remains unverified.

[Stage 4.3 report](docs/STAGE_4_3_IMPLEMENTATION_REPORT.md) · [Benchmarks](docs/STAGE_4_3_PERFORMANCE_REPORT.md) · [Compatibility](docs/STAGE_4_3_COMPATIBILITY_MATRIX.md) · [Windows tests](docs/STAGE_4_3_HARDWARE_TESTING.md) · [Third-party notices](THIRD_PARTY_NOTICES.md)

#### Stage 4.2 archive

[Engineering report and Windows update](docs/stage-4-2.md) · [Source and license review](docs/stage-4-2-research.md) · [DLSS 5 lighting findings](docs/dlss5-lighting-research.md)

## Workspace design

| Location | Responsibility |
| --- | --- |
| `crates/playback` | libmpv client ABI, local file handling, playback state, commands, and presentation settings |
| `crates/hardware` | Portable hardware data and profile policy, with Windows-specific DXGI, DisplayConfig, and CPU queries |
| `crates/watch` | Authenticated iroh sessions, verification, clocks, admission, chat and direct media transport |
| `apps/desktop` | Tauri commands, Win32 child window for video, WebView2 controls, and UI |

The Windows desktop hosts mpv in a frameless native window. An owned transparent WebView2 window follows its physical client bounds and draws the floating controls. Video stays on the D3D11 path through mpv's `gpu-next` renderer. A background discovery thread refreshes the enabled desktop after Windows notifications and on a ten-second fallback. OpenPlayer follows the largest share of the video window with a short dwell period. It changes player options in place and leaves Windows display settings alone.

**Settings → Video** explains the current selection. **Advanced → Video output** offers automatic, D3D11VA and software decoding, color preferences, and separate choices for reliably identified displays. Enabling separate settings copies the current global choices. Turning it off deletes that override. **Restore automatic settings** resets the current scope. **Advanced → Hardware** lists driver capabilities and displays. Use **Rescan hardware** to refresh the probes.

See the [Stage 3 report and Windows validation steps](docs/stage-3.md) for HDR policy, display identity, limitations and test coverage.

### Understanding playback diagnostics

**I** toggles statistics independently of the playback controls. **Settings → Advanced → Hardware** lists detected devices. DXCore identifies integrated and dedicated adapters by DXGI adapter ID when supported. The selected GPU for decoding or rendering can remain unknown, especially on hybrid laptops.

**Advanced → Diagnostics** separates the saved decoder preference, mpv’s configured method and the actual decoder reported for the current video. **HW+** indicates an active hardware decoder, **SW** means mpv reported software, **…** means no reliable reading yet, and **Idle** means no video. Click the badge to change the preference explicitly. The selection survives restarts. A per-file fallback never overwrites it.

Automatic keeps mpv’s `auto-safe` unless enumeration explicitly reports only software adapters. The profile describes output policy. A 165 Hz display can keep the High refresh profile even when mpv uses software for one file. Choosing Software requests the Compatibility profile. The default GPU preference leaves adapter selection to mpv. GPU Management can explicitly request an adapter at launch. If a setting fails, OpenPlayer tries a compatible previous configuration and then a bounded software fallback. Use **Retry configuration** in Video output.

Detailed measurements are sampled once per second while statistics or Advanced Settings are open. Unknown values are unavailable. Compare configured options with the renderer target where available. Confirm swap-chain and physical output separately. The session log stays in memory. Copy diagnostics omits log text and file names.

## Verify Phase 1

After installing dependencies, run the following from the checkout root. The Playwright suite starts a loopback Vite server, exercises Chromium with simulated Tauri commands and intercepts release checks. You can set `PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH` to a local Chromium executable and skip the browser download.

```powershell
npm --prefix apps/desktop/ui run build
cargo test --locked --workspace --features openplayer/custom-protocol
cargo check --locked --workspace --features openplayer/custom-protocol
npm --prefix apps/desktop/ui exec -- playwright install chromium
npm --prefix apps/desktop/ui run test:ui
```

For the opt-in playback test, optionally set `OPENPLAYER_TEST_STREAM` to a direct local HTTP video URL with range support or a fast-start MP4. The test opens this before the local file. Point `OPENPLAYER_TEST_MEDIA` at a local clip at least five seconds long and set `OPENPLAYER_MPV_DLL` as above:

```powershell
$env:OPENPLAYER_TEST_MEDIA = 'C:\path\to\sample.mp4'
cargo +stable-x86_64-pc-windows-msvc test --locked -p openplayer-playback local_playback_lifecycle -- --ignored
```

For the Win32 video-surface test, use a video-only fixture at least five seconds long, such as an H.264 clip without an audio track, and run this from an interactive Windows desktop after building the frontend:

```powershell
cargo +stable-x86_64-pc-windows-msvc test --locked -p openplayer --features custom-protocol d3d11_video_embeds_in_win32_window -- --ignored
```

For end-to-end Windows validation:

1. Open a local H.264 video and an audio-only file. Check rendering, sound, pause, seeking, mute, replay, and fullscreen. Try a Unicode filename and an unreadable media file.
2. Play compatible video on a D3D11VA-capable GPU. Check **Settings → Advanced → Video output → Decoder**. Record the original preference before changing it. Test Automatic on two HEVC files, compare requested and active readings, switch to Software, restart and confirm persistence. Restore Automatic and check **I** again.
3. While video is playing, connect or disconnect an external display and move the window between displays with different resolutions or refresh rates. Check the active display, connection, profile, and playback continuity.
4. On an HDR display, toggle Windows **Use HDR** and check the detected display state and output setting. Play known HDR10 media in both modes to verify the actual swap-chain output and SDR tone mapping.
5. Let the cursor rest over video and over Play in both modes. Check hiding after two seconds, wake, Alt+Tab, focus restoration, open menus, seeking and the next file. Repeat at a different delay.
6. Test the overlay at 100%, 150% and 200% DPI. Check the taskbar, pointer capture, touch lock, keyboard focus and restored window bounds. Open Settings, seek, drag and cancel with Escape. Change theme and confirm it survives restart.

## Phased build plan

Follow [CHECKLIST.md](CHECKLIST.md) for stage order, current status and acceptance checks.

1. **Windows player foundation.** Ship the Cargo workspace, offline file playback, embedded Tauri controls, hardware inventory, and automatic per-display playback policy. Validate with physical SDR and HDR displays, external monitor changes, and common codecs on Windows 11 x64.
2. **Rendering and media profiles.** Integrate existing libplacebo controls and reviewed shaders on the Stage 3 renderer. Verify performance and visual quality on physical Windows systems. Validate [OpenPlayer Smart Enhance and the optional mpv video processors](docs/stage-4-providers.md). Keep [DLSS 5 LIGHTING MODE](docs/dlss5-lighting-research.md) unavailable pending verified output separation and permission.
3. **Watch Together.** Use iroh room invites, local file identity and timestamped playback, seek and subtitle events. Measure drift and reconnection with direct links and configurable relays. Internet peers may need rendezvous or relays depending on their NAT, with no OpenPlayer-owned account or room service.
4. **Subtitles and audio.** Test the local caption, VAD, EQ and loudness tools against labeled dialogue and real devices. Add consent-based providers after credential and download handling is verified.
5. **Navigation and capture.** Validate chapter skips, cross-episode comparison, clipboard and the exported frames on Windows before expanding detectors and encoders.
6. **Extensions and local MCP.** Beta 2 uses an import-free Wasmi interpreter and a permission broker for bounded utilities. Expand the ABI, signed catalog and MCP action set only with isolation and per-operation tests.
7. **Release.** Complete the native matrix, distribution and corresponding-source audit, trusted signing, MSIX acceptance and accessibility work before 1.0.
