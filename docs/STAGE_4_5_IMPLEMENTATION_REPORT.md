# OpenPlayer Stage 4.5

Baseline `0398cac8ad10c978724de1c60e11fdb7e3bfd6ad`. The owner tested Stage 4.4 on Windows 11. This pass stays within Stage 4.5. Watch Together and further DLSS 5 research were excluded.

## Update on Windows 11 x64

Close OpenPlayer first. With the existing MSVC build prerequisites, run in Windows PowerShell 5.1. Stop if any command fails.

```powershell
Set-Location 'C:\Users\ph724\OpenPlayer\OpenPlayer'
git pull --ff-only origin main
npm --prefix apps/desktop/ui ci
npm --prefix apps/desktop/ui run build
cargo +stable-x86_64-pc-windows-msvc build --locked --release -p openplayer --features custom-protocol
.\Start-OpenPlayer.cmd
```

## Try it

Open a local SDR video. Choose **Settings → Video → Recommended for this video**. Start with Recommend, inspect the current renderer and fitted area, then preview a choice. Pause to compare with Original. Apply retains it for this open file. Restore reinstates the previous picture. Automatic is opt-in and can leave Original first. Motion always requires a separate explicit choice.

| Topic | Delivered | Evidence boundary |
|---|---|---|
| [Content analysis](STAGE_4_5_CONTENT_ANALYSIS.md) | Current decoder, metadata, sparse bounded frame measurements, confidence and cancellation | Heuristic observations. No reliable genre, film grain or prior-upscale identification |
| [Recommendations](STAGE_4_5_RECOMMENDATION_ENGINE.md) | Five ranked configurations, hardware and display constraints, user overrides, session rollback, paused comparison | No guarantee a proposed shader will be admitted by every driver |
| [Motion quality](STAGE_4_5_MOTION_QUALITY.md) | Source-size default and Balanced, explicit reduced box, search and cadence recovery, resolution diagnostics | Full-resolution CPU processing is expensive |
| [Scaling and RTX](STAGE_4_5_UPSCALING_COMPATIBILITY.md) | Fitted ratios, shader fallbacks, explicit direct decode negotiation, adapter restart | Physical driver and image results pending |
| [HDR](STAGE_4_5_HDR_CAPABILITIES.md) | User-confirmed streaming status separated from application eligibility and mapping | No verified streaming-only Windows presentation route |
| [Components](STAGE_4_5_DEPENDENCY_MANAGER.md) | Portable verified VS4 and MVTools chain plus optical-flow registration and independent runtime evidence | External RIFE and hardware requirements remain |
| [Measurements](STAGE_4_5_PERFORMANCE_REPORT.md) | Timing, original-frame quality, temporal fixture and sample CPU time | [Physical Windows verification](STAGE_4_5_HARDWARE_TESTING.md) remains open |

## Verification record

- Host workspace tests passed, 56 executed and four environment-dependent cases skipped in that invocation. Rustfmt and Clippy passed on the host and x86_64-pc-windows-gnu. Windows custom-protocol debug and optimized release builds succeeded. No Windows MSVC host was present.
- Under Wine and Xvfb with each of the launcher and optional Windows libmpv DLLs, the hardware suite passed 12 tests, playback passed 46 and desktop passed eight. These include Windows binary execution, Win32 child-window playback, motion removal and scaler switching. The Linux-only OpenGL sample and comparison ran separately on the host. Physical WebView2 and GPU results remain open.
- The portable package archives were retrieved and independently extracted. The tree hash, Python MVTools frame and optical-flow registration passed. Both DLLs passed the release executable’s `--openplayer-probe-vs` using that tree and generated video. Windows system curl/tar installation from the UI, repair with locked DLLs, NVIDIA hardware, external models and actual refresh delivery still need native testing.
- TypeScript checking, production Vite build and 41 Chromium UI tests passed with a mock IPC boundary. The new tests cover preliminary and sampled recommendations, uncertain style, pressure, no automatic Motion, generation replacement, rollback, manual edits, native size, fullscreen, HDR, scoped restoration and comparison. The sampler does not import folders or media. Existing file and queue behavior remains separate.
- FFmpeg temporal checks, 12 external graph contracts, 720p and 1080p spatial audits and the libmpv Smart Enhance audit passed. Synthetic samples alone cannot establish perceptual accuracy or real-world reliability.
