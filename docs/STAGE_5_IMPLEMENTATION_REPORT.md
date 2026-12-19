# Stage 5 implementation report

Baseline `578c569dda5c2feab458af9ddbc212270da5a466`. The nine-stage roadmap is unchanged. This is a Windows-first Watch Together preview. The physical exit gate remains open.

## Delivered

- An on-demand Rust room service using authenticated iroh QUIC and short-lived endpoint keys. Share an expiring code, full invitation or locally generated QR. Admission, participant limit, revocation, regeneration, removal and owner closure are available in the existing drawer.
- Streaming room-keyed video verification with visible progress and cancellation. The host and every guest play their own exact file. Only timing and participant data, verification proofs and necessary session state cross the connection.
- Host-ordered controls, individual authority, approval requests, readiness and buffering policies, repeated clock sampling, bounded correction, reconnect and fresh-state application. File replacement always requires local selection. Embedded subtitle following is optional. Local audio, enhancement and display preferences remain independent.
- An independent Stage 4 maintenance change keeps the verified DLL directory available through the whole probe and exposes a copyable sanitized failure report. No automatic CPU Motion activation.

## Limits and release status

There is no separate low-entropy room PIN. The high-entropy invitation is the bearer credential, backed by optional host approval. A host departure ends the room. Direct-only operation is most useful on reachable networks. The standard mode depends on availability of public iroh relay infrastructure when direct routes cannot be established. There is no ongoing Watch Together service during ordinary offline playback.

The development environment is Linux. Rust, TypeScript, Vite, Chromium IPC-fixture tests, independent local endpoints, real libmpv clients, Windows GNU cross-builds and Wine probes are distinct checks. GNU ld attempted to auto-export over 100,000 symbols from iroh’s extra debug cdylib. A build-local wrapper added `-Wl,--exclude-all-symbols` to that crate’s GNU link. The application consumes the Rust library. There is no bundled iroh DLL requirement or MSVC flag change. Windows 11 MSVC, WebView2, three devices across two networks, relay behavior, physical skew and recovery are pending. Native plugin installation and GPU Motion remain unverified.

## Engineering notes

[Technology audit](STAGE_5_TECHNOLOGY_AUDIT.md) · [Architecture](STAGE_5_ARCHITECTURE.md) · [Connectivity](STAGE_5_NETWORKING.md) · [Protocol](STAGE_5_PROTOCOL.md) · [Synchronization](STAGE_5_SYNCHRONIZATION.md) · [Room guide](STAGE_5_ROOM_MANAGEMENT.md) · [Privacy](STAGE_5_PRIVACY.md) · [Performance evidence](STAGE_5_PERFORMANCE_REPORT.md) · [Testing](STAGE_5_TESTING.md) · [Plugin maintenance](STAGE_4_PLUGIN_MAINTENANCE.md)

## Verification ledger

- Rust formatting and Clippy with warnings denied passed for the host and Windows GNU checks. The Linux workspace run reported 65 passed and five environment-dependent tests ignored. The two-player fixture was also run explicitly with a real library.
- TypeScript and the production Vite build passed. The existing 50 Chromium tests passed. Both new Watch Together tests passed. A final focused run covered the two room flows, explicit installation and sanitized failure copying. Browser tests use a mocked Tauri boundary.
- Windows x64 debug, release and test executables cross-compiled. All eight Windows Watch Together tests passed under Wine with direct connections. The first manual Wine invocation from the repository root could not find the wrong-file fixture. Running from the crate directory as Cargo does resolved that test setup issue.
- The Windows two-player headless integration run under Wine paused both media clocks at 3.292 s. The Win32 embedding smoke test, the isolated portable host verification test and the release executable’s VS probe passed. The physical Windows installation failure has not been reproduced.
- Offline 59.94 fps FFmpeg Motion runs on both Windows DLLs intermittently exceeded the A/V limit. See the [measured results](STAGE_5_PERFORMANCE_REPORT.md). This remains a regression risk for manual interpolation. No thresholds were relaxed.
