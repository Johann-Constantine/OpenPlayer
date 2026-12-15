# Stage 3 · Hardware and display adaptation

Built from `7434128` for Windows 11 x64. The owner's Stage 1 and 2 laptop results are recorded in [CHECKLIST.md](../CHECKLIST.md). The new build still needs the physical acceptance tests below. Stage 4 remains pending.

## What changes during playback

Open **Settings → Video** for a plain-language summary. **Advanced → Hardware** shows active and connected displays, CPU, adapters, D3D11 driver samples, current decoder and scanner timings. **Advanced → Video output** controls the decoder and color policy. **Advanced → Diagnostics** compares source, request, configured properties, renderer readings and actual decoder. Press **I** to monitor frame drops and A/V offset.

| Condition | Decision |
| --- | --- |
| Hardware present or enumeration incomplete | Keep mpv `auto-safe`. Never pin a GPU or infer decoding from the adapter driving the monitor. |
| Only software adapters reported, or Software selected | Compatibility with software decoding, bilinear scaling and SDR. Explicit D3D11VA remains saved if the machine has only software adapters. |
| At least 100 Hz | High refresh with bicubic scaling. No frame synthesis or speed adjustment. |
| At least 3840 × 2160 pixels in either orientation | Track high resolution separately, even at high refresh. Prefer spline36 for lower-rate upscaling on AC when both source axes are smaller. Use bicubic for high refresh, source rates of at least 50 fps, 4K sources or battery. |
| Other displays | Balanced with bicubic scaling. A per-file software fallback alone leaves the display profile intact. |
| PQ or HLG with BT.2020, Windows HDR active on an unmirrored target and usable reported peak | Request PQ / BT.2020 from gpu-next with automatic tone mapping and the reported peak. Preserve the source transfer separately in Diagnostics. |
| HDR source on SDR, HDR disabled, ambiguous or mirrored target, or SDR only selected | Request sRGB transfer and BT.709 primaries. Let libplacebo map HDR into SDR. |
| Ordinary SDR or uncertain source color metadata | Keep the working SDR target even on an HDR desktop. Windows applies its SDR white mapping. No second gain or inverse tone mapping. |
| Reported HDR peak missing, outside 100–10,000 nits or below reported SDR white | Automatic chooses SDR. Prefer HDR allows mpv's automatic peak if all other HDR requirements hold. |

Windows reports SDR white in units of 80 nits per 1000. The player keeps the prior 100-nit SDR target. Applying the panel's 270-nit maximum to that target could change ordinary SDR rendering. See [mpv target peak](https://mpv.io/manual/master/#options-target-peak). No system display settings are written.

### Switching and recovery

- The worker probes D3D11 devices at startup. It checks adapter inventory on device and power events and roughly every minute. It reuses driver samples for the same LUID, device, driver and adapter flags. **Rescan hardware** rebuilds the entire inventory. Creating temporary probe devices can briefly wake a discrete GPU. Only the DXGI factory and data survive between scans.
- The host subclass signals changes to displays, devices, DPI, settings and power. A 250 ms window coalesces bursts. The topology fallback runs every 10 seconds, with a 2-second retry for an empty or inconsistent desktop. One transient empty scan retains the previous display. Repeated failure clears the target. DisplayConfig buffer races get up to three attempts. Capability lists cross IPC only when their revision changes.
- Physical window bounds are sampled at the existing 200 or 500 ms snapshot interval even while paused. A challenger needs more than 1.15 times the current overlap for at least 300 ms. Sampling can add latency. Removal bypasses the dwell time. Minimized windows retain the previous display where possible. After 800 ms fully off-screen, a live Win32 check guards a move to the nearest work area or fullscreen monitor.
- An override wins over global choices. Automatic delegates to policy. Enabling **Use separate settings for this display** copies both global choices. The decoder badge also edits the current scope. **Restore automatic settings** resets both choices in that scope. Uncheck separate settings to return to global preferences, or forget all display overrides. Other user preferences are unaffected.
- Local WebView2 preferences hold up to 128 SHA-256 keys. Internal panels use the monitor interface path. External displays require a checksummed EDID with a usable serial and product identity. Missing keys, simultaneous collisions and mirrored outputs disable scoped choices. No raw paths or serials are persisted. A replaced internal panel, a dock that rewrites EDID or displays that spoof the same serial across separate sessions can defeat identification. Forget affected overrides if the reported identity changes.
- mpv has no atomic option batch. Changes run under exclusive player access with validation, unchanged-property skipping, readback where available and decoder assignment last. A failure attempts compatible rollback and then software compatibility at most once. Device removal/reset/hang diagnostics or output initialization failure can trigger compatibility. Two consecutive explicit SDR renderer samples after requesting PQ trigger SDR recovery. Unknown or linear samples do not prove a mismatch. A new request, media generation, changed hardware/target or explicit **Retry configuration** allows a fresh attempt.
- The normal switch never reloads media, seeks, rebuilds the queue or selects tracks. A fatal display driver or renderer failure may require reopening the file. A driver that fails silently cannot be diagnosed reliably through libmpv.

### Evidence boundaries

The driver probe samples H.264, HEVC Main and Main 10, AV1 Main, VP9 profiles 0 and 2, MPEG-2 and VC-1. It checks advertised D3D11 decoder GUIDs, NV12 (8-bit 4:2:0) or P010 (10-bit 4:2:0), then positive configuration counts at 720p, 1080p, UHD and 8K. These samples do not establish maximum resolution, performance or support for every profile, chroma format or stream. The active method comes from `hwdec-current`. Decoder and renderer GPU identities remain Unknown without a reliable mapping. The D3D11 feature level describes the created device.

The inventory covers enabled desktops, including mirrored target paths. Powered-off and disabled panels may have no active path. DXGI output color space describes the display. The renderer target comes from `video-target-params` when available. The libmpv client does not expose its private DXGI swap chain here. Physical PQ signaling and tone mapping need independent verification. Older Windows builds may omit advanced color fields. Reported luminance and primaries are uncalibrated. USB-C and dock cabling may appear simply as DisplayPort.

The scanner has no networking or telemetry. **Copy diagnostics** uses selected readings and omits names of media and hardware, local paths, display keys, serials, URLs and session logs. Review any report before sharing.

## Verification in the cloud

| Layer | Result |
| --- | --- |
| Rust | Formatting, workspace checks, Clippy with warnings denied on Linux and Windows x64 GNU, and Windows custom-protocol build passed. 16 ordinary workspace tests passed with one opt-in playback test run separately. |
| Simulated hardware | Eight hardware tests cover the reference hybrid laptop, Intel, NVIDIA, AMD, multiple GPUs, software-only and incomplete probes, unsupported codecs, SDR/HDR combinations, battery, metadata, mirrored and same-name displays, mixed DPI, movement and removal. Playback tests inject failure, rollback, failed restoration, bounded retries and delayed renderer feedback. |
| Browser | TypeScript, production build and 20 Playwright Chromium tests passed with simulated Tauri commands. Includes the original 18 HUD, touch, navigation, playback and queue checks plus override persistence and private diagnostics. |
| Real libmpv | Linux 0.40.0 and the Windows v0.42.0-269-gafd386480 DLL under Wine passed the playback lifecycle with loopback HTTP, HEVC Main 10 PQ → SDR, consecutive files, Unicode subtitles, speed, seek, volume and a paused scaler switch. The optional `OPENPLAYER_TEST_PQ` fixture is a 10-bit PQ / BT.2020 video followed by an SDR `OPENPLAYER_TEST_MEDIA`. |
| Windows executables under Wine | 19 tests passed across hardware, playback and desktop binaries, overlapping the tests above. Includes real Win32 messages, a temporary off-screen window, D3D11 child embedding, automatic → software switching, pause continuity, PNG and teardown. Wine reported software decoding. |
| Native Windows 11 | Pending on the Stage 3 build. The browser and Wine tests do not run the complete native WebView2 and physical GPU/display stack. |

In one final debug run on Wine/Xvfb with one virtual output, inventory and initial topology took 249.6 ms, ten cached topology scans averaged 0.098 ms each, initial settings took 1.22 ms and a paused scaler switch took 35.17 ms. These are wall-clock samples. They exclude frontend startup, physical hot-plug, stabilization time and display presentation. Measure startup, memory, sustained idle load, GPU wakeups and transition drops on the target system. Live timings are available in Hardware.

For reproduction see [build and verification](../README.md#verify-phase-1). The Windows smoke test uses its own temporary window. Run the opt-in tests separately with the listed fixtures. Set `OPENPLAYER_TEST_STREAM` only for a reachable test stream.

## Rebuild and launch on Windows 11 x64

Close OpenPlayer. From your existing checkout in PowerShell, use the same trusted x64 libmpv DLL and Windows build tools as before. If the DLL is already beside the release executable, the script uses it. Stop on any failed build command.

```powershell
git switch main
git pull --ff-only origin main
git rev-parse --short HEAD
npm --prefix apps/desktop/ui ci
npm --prefix apps/desktop/ui run check
npm --prefix apps/desktop/ui run build
cargo +stable-x86_64-pc-windows-msvc test --locked --workspace --features openplayer/custom-protocol
cargo +stable-x86_64-pc-windows-msvc build --locked --release -p openplayer --features custom-protocol
if (-not $env:OPENPLAYER_MPV_DLL -and !(Test-Path .\target\release\mpv-2.dll) -and !(Test-Path .\target\release\libmpv-2.dll)) {
    $env:OPENPLAYER_MPV_DLL = (Resolve-Path -LiteralPath (Read-Host 'Full path to your x64 mpv DLL')).Path
}
& .\target\release\openplayer.exe
```

## Owner acceptance

### Laptop only

1. Record the commit and driver versions locally. In Advanced → Hardware compare CPU, cores, Intel UHD, NVIDIA RTX 3060 Laptop and Basic Render Driver with Windows. Expand both hardware adapters and check Main 10 / P010. Expect no hardware decode claims for the software adapter.
2. Restore automatic settings. Play the reference HEVC file. Look for 2560 × 1600 at about 165.04 Hz, SDR, reported 270 nits, High refresh, 23.98 fps, auto-safe → D3D11VA, P010, gpu-next and D3D11. Check both drop counters and A/V offset with **I** at startup and after five minutes. Compare with the original zero-drop observation.
3. Play SDR, a known HDR10 file and SDR again. On the SDR laptop verify SDR output and visible shadow and highlight detail. Compare source, configured target and renderer readings. Check the next file resets metadata and that a software-only file never changes the saved decoder.
4. Select Software, restart, verify persistence, then restore Automatic. If available, enable separate settings on the panel and repeat. Forget the override. Check copied diagnostics for names, paths and keys.
5. Rescan while paused and playing. Check the scan count, timings, position, selected tracks, speed, mute and queue. Test sleep/resume and AC/battery. Observe CPU, memory and GPU use in Task Manager at startup and after 30 minutes.
6. Repeat mouse and touch HUD hiding, lock, F/Escape, seek with Settings open, theme changes, keyboard controls, track menus, Ctrl+S, next file and clean exit. Verify no orphan process remains.

### External display or HDR TV

1. Connect HDMI, DisplayPort or a dock. Compare enabled paths, transport, resolution, refresh fraction, scaling, adapter and Windows HDR state. Use local labels A and B instead of sharing device IDs.
2. With displays extended and different DPI values, drag slowly across the boundary. Pause near a tie, cross decisively, rotate a screen and enter fullscreen. Verify a single settled switch and aligned controls. Repeat paused and at 24, 60, 120 and 144 Hz where supported.
3. Give one display an SDR-only override. Reconnect, swap ports and try identical names. Check each returns to the intended choice or safely uses global settings when unidentified. Duplicate the desktop and check mirrored indication, disabled overrides and conservative SDR. Return to Extend.
4. Restore automatic settings. Try SDR and HDR10 with Windows HDR disabled and enabled by you. Move HDR10 between SDR and 4K HDR displays. Compare source, Windows mode, renderer target, drop counters and A/V offset. Check tone mapping against a known test pattern. Use a DXGI graphics capture or equivalent independent evidence for the actual swap-chain color space. Leave it unverified if unavailable.
5. With non-default speed, volume and tracks, unplug the active output, power-cycle the TV, reconnect the dock and repeat paused. Check visible window recovery, queue, tracks, timestamp and playback continuity. Record switch time and drop deltas. Repeat sleep/resume and a remote session if available.
6. If fallback appears, save the redacted diagnostic report, retry once and verify no repeated resets. Record any file reopening needed. Restore your original Windows settings when finished.

## Code and licensing

- `crates/hardware` contains portable models, policy, topology and tests. The Windows collector, inventory and identity modules isolate Win32, DXGI, DXCore, DisplayConfig and D3D11.
- `crates/playback` owns libmpv metadata, readback, configuration and recovery. `apps/desktop/src` owns discovery, Tauri coordination, window placement and the native smoke test.
- `apps/desktop/ui/src` contains scoped preference validation, the optimization view, hardware and diagnostic sections, and the existing HUD integration. `tests/hud.spec.js` exercises the UI boundary.
- Windows-only `sha2` 0.11.3 was already present in Cargo.lock and is now a direct hardware dependency. The existing `windows` 0.62.2 dependency gains API features. Both are MIT OR Apache-2.0. No new package versions, frontend dependencies, bundled codecs, proprietary runtime or shader assets were added. Existing libmpv/FFmpeg redistribution obligations still depend on the DLL build.
