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
