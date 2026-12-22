# Beta 2 performance and reliability

## Measurements

These observations are for the private x64 GNU build and its test harnesses. Windows binaries ran under Wine with virtual display and audio devices. Linux libmpv comparisons used null sinks. The isolated decoder and filter timings below exclude the full WebView2 startup path.

| Workload | Observed | Interpretation |
| --- | --- | --- |
| Win32 child video window, one virtual adapter and output | Inventory and topology 365.30 ms, mean topology rescan 0.073 ms, initial settings 1.920 ms, paused scaler switch 36.48 ms | The embedding and option changes worked. The decoder reported None. No hardware acceleration claim. |
| 480 × 270 calibration, packaged mpv | First result 319.33 ms, elapsed 2002.93 ms, 48 fps, zero reported drops, recommended height 180 | Tiny synthetic sample. The optional native Motion switch was unavailable. |
| Same fixture, optional af46702 mpv | First result 461.92 ms, elapsed 1840.14 ms, 48 fps, zero reported drops, recommended height 180 | Native option round-trip succeeded. No optical-flow performance evidence. |
| Software Motion | Short 48 and 59.940 fps cases passed | Retain the [previous intermittent fractional-rate result](STAGE_5_PERFORMANCE_REPORT.md). Recheck long clips, seeks and cadence on real hardware. Keep Motion manual. |
| PCM against FFmpeg | 14 files per Windows runtime. Worst observed 100 ms gain errors −0.02828 to +0.01693 dB, within the 0.12 dB limit | Comparison uses the established mpv volume curve, skips endpoint windows and checks silence separately. Excludes DAC, endpoint routing and speakers. |
| Local room pause | Ten Linux runs, five per mode, absolute final difference 0–84 ms. Packaged libmpv on Wine gave 83 ms streamed and 42 ms matching files | Separate media clocks, different gains, seek, speed and pause. Final timestamps alone cannot establish continuous presentation skew. |
| 30 minutes of virtual time | 58.33 ms peak for 24 fps and 141.67 ms including 60 fps. Recovered within 60 ms of fresh state following a 30 s outage | 150 ms each way with jitter, 85 skipped observations per guest. This [model](STAGE_5_PERFORMANCE_REPORT.md) excludes decoder and retransmission delays. |
| Ten-second exports | Accurate MP4, small WebM and GIF produced 10 s. MKV copy yielded 11.04 s on Linux and 11.208333 s on Wine | GOP boundaries can include earlier frames. Choose Accurate for tight cuts. |
| Distribution frontend | JS 507.49 kB, 164.87 kB gzip. CSS 44.32 kB, 10.17 kB gzip | Vite warns above 500 kB. Measure the first render and first use of each drawer before splitting the bundle. |
| Twelve-file staged payload | 270,441,844 bytes, including 123,267,584 bytes of libmpv and 109,760,000 bytes of standalone FFmpeg | Excludes uninstaller, WebView2 runtime, caches and optional tools. FFmpeg enables offline caption analysis and export. No large model bundle. |

## Repeated integration tests

The final regression run repeated 20 Windows x64 cycles under Wine. Each used the packaged libmpv with the generated two-audio, two-subtitle MKV and PQ fixture. Each cycle exercised the playback lifecycle, including rapid seeks, subtitle restoration, timing, gain and mute checks, the audio studio test, one local two-player room and three plugin/MCP cases. All 120 test invocations passed. Each process started fresh. This tests repeatability across processes and does not establish long-running memory stability.

| Room mode | Runs | Median final absolute playhead difference | Largest |
| --- | ---: | ---: | ---: |
| Matching files | 10 | 0 ms | 83 ms |
| Direct Stream | 10 | 41 ms | 84 ms |

For a repeat, set `OPENPLAYER_ROOM_FIXTURE` to the MKV as well as the playback fixture variables below. Use `cargo test -p openplayer-playback native_audio_studio -- --ignored`, `cargo test -p openplayer watch_local_players -- --nocapture` and `cargo test -p openplayer --test extensions` alongside the lifecycle command. Alternate between removing `OPENPLAYER_ROOM_STREAM` from the process environment and setting it to 1. Even a value of 0 counts as present. Keep one room test at a time. Running prebuilt test executables manually requires the same working directory as Cargo for each crate.

## Lifecycle and architecture

```text
WebView2 controls → typed Tauri commands → player state → mpv → D3D11
         ↑                     │                 ↑
  revisioned snapshot          ├── Windows display discovery
                               ├── local analysis and export → FFmpeg jobs
                               ├── approved room session → iroh peers
                               └── explicit extension or MCP actions → grants
```

- The UI waits for a snapshot before scheduling another, with 200 ms active and 500 ms idle delays. Unchanged display lists are reused by revision. Transport commands use sequencing to limit stale updates. The playback snapshot still updates the root React component. Profile commit cost during dragging, text entry and room chat before increasing polling frequency.
- Windows discovery runs outside the HUD with notification-driven scans and a timed fallback. The inventory cost and topology cost differ substantially. Do not repeat full discovery on every player poll. Keep the existing dwell period during display changes.
- The startup sound restore completes before polling. Bypass removes the studio filters and preserves gain. Track analysis, speech matching, exports, room sessions and MCP are on demand. The MCP panel polls status every two seconds while active. Heavy media jobs have separate concurrency limits, so simultaneous analysis and export can compete for CPU and disk. Compare ordinary playback first.
- The direct stream sends the original, with up to 1 MiB per read. Each guest adds bandwidth and file-handle contention. Room controls use a separate path. Rate, buffer pressure, seek latency, active clients and rejoin need WAN measurements. Check source replacement, revocation and repeated leave/join while watching handle counts.
- Plugins have bounded interpreter resources. The locally verified Motion host has 1,359 files and is optional. It passed isolated initialization and the player child probes. A missing Vulkan loader reproduced an isolated load failure. See [repair results](STAGE_4_6_DEPENDENCY_REPAIR.md).
- The root UI and playback modules still coordinate many concerns. Caption, export, room and extension logic live separately. Future work should first isolate snapshot subscriptions and profile the impact. Avoid moving the window, decoder or volume lifecycle without native regression coverage.
- Test cancellation, normal shutdown and cleanup under fault injection. The harness covers denied permission, malformed messages, stopped listeners, source change, canceled export and output protection. Resource leaks, sleep/resume races, hot-unplug, device reset and forced termination remain open.

## Reproduction

Generate the extended corpus with `python scripts/check-beta-media.py new-fixtures` using FFmpeg 7+ and FFprobe. The JSON inventory lists streams, durations and per-file SHA-256 digests for the generated files. On Windows set `OPENPLAYER_TEST_MEDIA` to the two-subtitle MKV and `OPENPLAYER_TEST_PQ` to the PQ file. Run `cargo test --locked -p openplayer-playback local_playback_lifecycle -- --ignored` with the libmpv path configured.

Use the [build instructions](RELEASE_ENGINEERING.md) and [owner matrix](BETA_2_TESTING.md). For PCM install NumPy and FFmpeg in a test environment. Use a fresh folder per runtime and set `OPENPLAYER_MPV_DLL` to a trusted absolute path. Run the following from the checkout root.

```powershell
$env:OPENPLAYER_FIXTURES = Join-Path $env:TEMP ([guid]::NewGuid().ToString('N'))
python scripts/check-media.py generate $env:OPENPLAYER_FIXTURES
cargo test --locked -p openplayer-playback measure_output -- --ignored --nocapture
python scripts/check-media.py check $env:OPENPLAYER_FIXTURES
cargo test --locked -p openplayer-watch simulated_30_minutes -- --nocapture
```

For a physical run, use `scripts/Measure-Playback.ps1 -ProcessId <player-PID> -Seconds 60`, recording WebView2 children separately. Collect five cold and five warm launches, first visible frame and first audio, then compare idle, ordinary playback, one enhancement and repeated seeks at fixed power and resolution. Log working set, private bytes, threads, handles, GPU engines, dedicated memory, frame intervals, A/V skew and drops before and after 20 file switches. Continue with a feature-length playback and shutdown. Capture PresentMon data for one video swap chain per sample. Avoid stacked experimental loads on laptops. No physical Windows CPU, RAM, VRAM, power, first frame, shader compile, shutdown or leak bounds have been established by this audit.
