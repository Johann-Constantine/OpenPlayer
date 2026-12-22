# OpenPlayer development record

## Beta 2 · baseline

Start commit 89cadfbd38bad5b7abc519d9cce7f715170b32c5 matched remote main. [Beta 1 record](BETA_1_RELEASE_REPORT.md) identifies that build and rollback hashes. The owner reports positive real-world results for playback, volume, audio stability, timeline, hardware detection, HDR classification, automatic enhancement, Smart Enhance, upscaling, media information and Watch Together. This is valuable physical feedback. The complete network and Windows acceptance matrix remains open.

The Stage 4.6 diagnostics narrow optional host installation errors but do not identify the specific missing component on the owner's laptop. Keep Motion entirely manual and experimental providers off. Existing scanner, decoder, audio volume, timeline and room authority remain the baseline. Preserve account-free local playback.

## Work order

1. Establish original regression tests, pinned FFmpeg CLI, installation and release tooling. Run subtitle/audio, capture and extensions in parallel behind explicit user actions.
2. Extend approved rooms with session-local chat and reactions. Add an opt-in transfer of only the verified local file using direct QUIC streams. Keep existing room clocks and invitations. No media on public relays.
3. Integrate and inspect new drawers, translated navigation and settings search. Check build, command isolation and errors. Exercise generated media and Windows binaries separately.
4. Cut private Beta 2, retain Beta 1, validate upgrade, write exact hashes and document outstanding native, infrastructure and compliance work.

## Integrated build checkpoints

- The original Chromium HUD suite passed 52 cases before edits. Baseline Linux and GNU Windows caches are separate from the private Beta 1 artifacts.
- A new direct-only room test exercises real QUIC peers, a byte range, admission, throttling, Unicode chat and source revocation. The existing local libmpv fixture now also opens an original stream on the guest. The seek/play/pause check reported 3.167 s on both players.
- Added shortcuts, settings transfer and translation support while the subtitle, export and plugin teams validated their modules. Cross-compiled the Windows distribution test targets. The next gates are integrated regression tests, packaging, install/upgrade checks and a separate physical Windows checklist.

## Recovery and packaging

The reconnected workspace retained the full source, staged extension changes, fixtures and test logs. Recovered the interrupted milestones, inspected the small-window editor and Persian settings screenshots, added subtitle replay, improved translated preferences and corrected ambiguous browser test selectors. The optimized Windows GNU build, strict Windows Clippy, formatting and portable Rust tests passed. Added pinned FFmpeg installation for developers and private distributions, a signing-gated MSIX path, trilingual installation guide and owner test matrix. Run final UI, package integrity and Windows ABI checks against this source before delivery.

## Release candidate review

The first candidate passed the 62 browser checks, Windows x64 ABI tests, real libmpv synchronization in both modes, packaged FFmpeg, redirected stdio and the Beta 1 upgrade, repair, clean reinstall and uninstall in Wine. The build ledger records the distinction from physical testing. Re-fetched all five pinned optional archives. Reconstructed the 1,359-file interpreter tree and verified both runtime probes in the actual portable exe. No root cause for the owner's prior host failure has been established.

An additional visual pass at 640×480 and 760×540 exposed stale pause feedback over a drawer heading and a missing-engine alert crowding the player logo. Added inline feedback, separate recovery instructions for packaged and developer builds, expandable error details and a regression test. Rebuild the private deliverables from this revision. Release and acceptance status will be recorded in BETA_2_RELEASE_REPORT.md.

## Expanded regression pass

Developer scripts now reuse hash-checked local Beta 2 components at 9f9eb22693f27e37078cde0afa0d78b1bb3f6eee. Revision a32c7385751f0d64ad0dc2e35b661969c2aac2a2 added package preflight, failure annotations and fifteen valid FFmpeg samples with a separate truncated MP4. All fifteen decoded in Linux FFmpeg and the supplied Windows FFmpeg on Wine. The new bilingual sample with two embedded subtitles exposed a real selection regression. After choosing an external subtitle, Off and Toggle could return to the first embedded track. Preserve the last primary per file and exclude the secondary track on restoration. The lifecycle test now waits for the actual external ID. The studio test checks repeated Off and dual-track restoration.

The earlier candidate cbecc0c93f28f76760f0e8da000bee6f474d4088 is superseded. Build fresh packages and record their hashes after the fix. For direct execution of a cross-compiled watch test binary, set the working directory to crates/watch as Cargo does. Running from the workspace root substituted the wrong Cargo.toml for the range check and hid the file mismatch fixture.

## Private Beta 2 handoff

The supplied setup executable, portable ZIP and source review materials were rebuilt from c1a4e06e1aae408c070644a96c257e78e36ffb35. The [build report](BETA_2_RELEASE_REPORT.md) lists exact milestones, file sizes, hashes and evidence. All eleven external checksums matched. Both installer and portable payloads matched staging. The corrected Windows test build passed all 86 default cases under Wine with eight ignored. Explicit lifecycle, sound, analysis, room, Win32, portable stdio and optional host probes passed. The new multi-track fixture passed the restored primary and independent secondary checks. The corrected install, upgrade, missing FFmpeg repair, unrelated-file preservation and uninstall sequence completed. Keep the previous Beta 1 package separately.

Next, run [the owner matrix](BETA_2_TESTING.md) on Windows 11 x64 with WebView2. Prioritize crashes, volume, playback and file safety. Continue with real displays, endpoint changes, inter-network room stability, native assistant permissions and accessibility. Use the [audit](PERFORMANCE_AUDIT.md) for measured data and the [security review](SECURITY_REVIEW.md) before increasing privileges. Keep optional components manual. Obtain the full media build sources or rebuild with complete pins, then verify publisher credentials, signing and MSIX on Windows. Full provider, model, adaptive delivery, plugin and social additions have independent open items in the [checklist](../CHECKLIST.md). Never treat a successful CI run as permission to publish a binary.

## Windows CI follow-up

The automatic [Windows check suite](https://github.com/Johann-Constantine/OpenPlayer/actions/runs/51192409705) passed on f730c605c5183e59094407b08f41b25a45273e04. After the first two manual workflows failed to bundle, inspected the NSIS distribution, found the missing Windows x64 target and supplied the matching verified stubs and plug-ins. The [MSVC packaging job](https://github.com/Johann-Constantine/OpenPlayer/actions/runs/51193643488) at 589feaf12dd2226dfceba948deb27f6510d307e9 passed through native packaged media, local peer, stdio and installation checks on Windows Server 2022. Signing and artifact upload were skipped. No GitHub release was created. The supplied Windows GNU binary remains at c1a4e06e1aae408c070644a96c257e78e36ffb35. The later commits only affect automation and documentation. Physical Windows 11 testing and the source and signing gates remain open.
