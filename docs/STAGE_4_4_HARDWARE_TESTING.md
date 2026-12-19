# Windows 11 x64 verification

The owner's successful Stage 4.3 checks apply to the baseline. Stage 4.4 still needs native MSVC, WebView2 and physical device verification. Start with the internal display. Samsung TV testing is deferred. Do not run heavy combinations or full neural rendering on the RTX 3060 laptop.

## Rebuild

Close OpenPlayer first. Use PowerShell 5.1 or newer with the [Windows prerequisites](../README.md#build-on-windows-11-x64).

```powershell
Set-Location 'C:\Users\ph724\OpenPlayer\OpenPlayer'
git pull --ff-only origin main
if ($LASTEXITCODE) { throw 'Update failed' }
npm --prefix apps/desktop/ui ci
if ($LASTEXITCODE) { throw 'Dependency install failed' }
npm --prefix apps/desktop/ui run build
if ($LASTEXITCODE) { throw 'Frontend build failed' }
cargo +stable-x86_64-pc-windows-msvc build --locked --release -p openplayer --features custom-protocol
if ($LASTEXITCODE) { throw 'Desktop build failed' }
.\Start-OpenPlayer.cmd
```

For a development checkout, run `cargo fmt --all --check`, `cargo test --locked --workspace`, `cargo clippy --locked --workspace --all-targets --features openplayer/custom-protocol -- -D warnings` and `npm --prefix apps/desktop/ui run test:ui` with Playwright Chromium installed. The browser tests simulate native IPC.

## Internal-panel acceptance

1. Record Windows build, AC power, driver versions, playback version, display name, preferred/current size, refresh and bit depth. Start with automatic output, default GPU, no optional processing. Open Video and expand HDR evidence. Compare against Windows Settings → System → Display → HDR **for the same screen**. Record capability, user preference, active mode, API, DXGI signal, display owner and renderer separately.
2. Check an SDR clip and a correctly tagged PQ/BT.2020 sample. SDR should stay SDR by default. Compare source, requested target and observed transfer. Check that an unavailable RTX conversion never changes the OS status. If possible toggle Windows HDR, rescan and restore the original state. Enable Advanced Color without HDR where available. Wide color alone should never activate PQ. Check that an Intel-owned display continues to report its own state with the NVIDIA renderer selected on a separate launch.
3. In Advanced → Video output, apply a known appropriate peak only on a calibrated display. Reset to automatic and inspect the target again. Verify a second display override does not leak onto the panel. Confirm no unexpected output transition on pause, resize or fullscreen.
4. Pause, run **Optimize for my PC** once and check its working size, timing and CPU sample. Confirm invalidation after a relevant configuration change. Test a short, normal 720p SDR pan at 1×, Performance and Smooth, one feature at a time. Check route and elapsed time, pause, seek and bypass. Stop on sustained drops, stalls, heat, rising memory or A/V drift. Leave high-load prompts declined on the laptop.
5. On an appropriate test system install the optional playback update, restart, check the loaded version and compare to the original library. Exercise cancel, offline restart, damaged file repair, rollback and removal after restart. Verify rejection of a wrong hash and recovery with the baseline DLL. Never modify the original DLL to test repair.
6. On lab equipment test the five [HD targets](STAGE_4_4_PERFORMANCE_REPORT.md), VFR, cuts, text, fast pans, fractional rates, 10-bit SDR, HDR and interlacing individually. Record source, working and output sizes, actual cadence, frame-time percentiles, drops after warm-up, A/V offset, memory and power. For display Motion require sustained `display-sync-active`, motion passes, visible intermediate motion and independent presentation measurements. Compare motion edges and static originals with bypass. Reject duplicate-only playback. Use the [Windows collector](STAGE_4_3_PERFORMANCE_REPORT.md#windows-collection) and inspect traces for private data before sharing.
7. On separate supported machines test AMF, Intel VSR, RTX Video, VS4 host and external engines independently. Exercise missing dependencies while a prior route is active. Confirm rollback, safe mode and retry. Test exclusive on/off **without rendering**. The [external converter protocol](STAGE_4_4_DLSS5_RESEARCH.md) requires separate approved hardware, runtime and licensing for execution.

## Synthetic tests for developers

Python and FFmpeg on PATH are optional for the following tests. Use an empty fixture directory. Set `OPENPLAYER_MPV_DLL` to a trusted absolute library path and `OPENPLAYER_TEST_MEDIA` to an eight-second local 24 fps SDR clip with audio for the existing lifecycle portion. These headless checks measure filter timing only.

```powershell
python scripts/check-motion-graphs.py
python scripts/check-motion.py
python scripts/benchmark-hd.py
$env:OPENPLAYER_HD_FIXTURES = Join-Path $env:TEMP ('openplayer-hd-' + [guid]::NewGuid())
python scripts/benchmark-hd.py --fixtures $env:OPENPLAYER_HD_FIXTURES
cargo test --locked -p openplayer-playback live_motion -- --ignored --nocapture
cargo test --locked -p openplayer-playback calibration_runtime -- --ignored --nocapture
```

Remove the generated fixtures after review. The app's own Optimize button uses a separate temporary file and requires neither Python nor a user-supplied video.
