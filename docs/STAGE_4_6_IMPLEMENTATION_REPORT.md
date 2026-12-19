# Stage 4.6 delivery

Baseline `fca26505bd0724cc81c704b4650b5d662dd6b47d` was owner-tested on Windows 11. This pass addresses ordinary playback and existing processing. Stage 5 and new lighting research remain outside this stage.

## Results and limits

1. **Loudness**. No periodic gain writer was found. The player explicitly disables ReplayGain and AC-3 DRC, restores sound once and tracks gain writes. Session attenuation, device processing, rematrixing, source dynamics, device changes and overload remain hypotheses. See the [audio audit](STAGE_4_6_AUDIO_INVESTIGATION.md).
2. **Measured output**. Fourteen fixtures passed PCM gain checks on two Windows DLLs under Wine and on the host. Maximum observed error was below 0.029 dB. No physical WASAPI conclusion is possible from these measurements.
3. **Volume rollback**. Clearing the draft at command completion exposed pre-command snapshots. Pending fields now survive until an eligible read. Writes coalesce and caps reconcile.
4. **Timeline rollback**. Releasing a drag exposed old decoder time. A scoped pending seek now follows playback restart, seeking and buffering. A bounded monotonic presentation clock smooths ordinary forward playback. See [UI synchronization](STAGE_4_6_UI_SYNCHRONIZATION.md).
5. **Installation**. The previous generic error erased the failing step. The original Windows cause is unknown. [Repair](STAGE_4_6_DEPENDENCY_REPAIR.md) includes verified cache reuse, staged verification, bounded stderr, failure-specific guidance and restoration of the previous host. Capture Technical information on recurrence.
6. **Engine availability**. FFmpeg and portable MVTools worked in tests. Both DLLs passed release VS4 playback probes. NVIDIA plugin registration passed. Hardware generation, native display Motion, AMF and RIFE remain unverified. TensorRT and NvOFFRUC remain unintegrated.
7. **Automatic Motion**. Only after manual activation, check GPU display feasibility or direct AMD AMF. Neither a silent CPU fallback nor automatic external plugin activation is allowed. CPU and external routes stay available by explicit selection. See [Motion diagnostics](STAGE_4_6_MOTION_DIAGNOSTICS.md).
8. **Resolution**. Display Motion keeps source input and can estimate at lower scale. AMF manages search internally. Preserve keeps fixed-route working frames at source dimensions. Explicit caps or Smoothness may reduce the picture. These are routing guarantees, not physical quality scores.
9. **Media information**. Ctrl+I shows the current container, tracks, separate total and video rates, cadence, dimensions, pixel format, color, HDR, hardware and playback evidence. Unknown fields are retained as such. See [media analysis](STAGE_4_6_MEDIA_ANALYSIS.md).
10. **Recommendations**. Relative bit budget, confidence, codec, profile, depth and chroma influence thresholds alongside sampled artifacts, grain, detail, scaling and playback headroom. See [Auto Enhance](STAGE_4_6_AUTO_ENHANCE.md).
11. **Native checks**. Windows 11 MSVC/WebView2, the affected session, device changes, clean package installation, actual GPU interpolation, cross-adapter costs and sustained thermal behavior still require the [hardware checklist](STAGE_4_6_HARDWARE_TESTING.md).

## Update from Windows PowerShell 5.1

Close OpenPlayer first. Run on the existing main checkout. If Git reports divergent or modified files, preserve them and resolve before building.

```powershell
Set-Location 'C:\Users\ph724\OpenPlayer\OpenPlayer'
git pull --ff-only origin main
if ($LASTEXITCODE) { throw 'Git update failed' }
npm --prefix apps/desktop/ui ci
if ($LASTEXITCODE) { throw 'Dependency install failed' }
npm --prefix apps/desktop/ui run build
if ($LASTEXITCODE) { throw 'UI build failed' }
cargo +stable-x86_64-pc-windows-msvc build --locked --release -p openplayer --features custom-protocol
if ($LASTEXITCODE) { throw 'Player build failed' }
.\Start-OpenPlayer.cmd
```

## Validation

- Rust formatting, locked workspace tests (56 passed, five fixture tests ignored by default), host and Windows Clippy with warnings denied, cross-target debug and optimized desktop builds passed.
- TypeScript, Vite and 50 Chromium Playwright tests passed. Tauri calls in the browser suite use controlled fixtures. Python scripts passed Ruff format and checks.
- Under Wine, each runtime passed the 12 hardware, 47 playback and 12 desktop test entries. Environment-gated cases were also run separately with actual PCM fixtures and the verified host. Win32 window embedding and the explicit FFmpeg smoke passed. See the [performance record](STAGE_4_6_PERFORMANCE_REPORT.md) for a failed contention run and unchanged isolated reruns.
- Windows system curl/tar and actual signature installer interaction were not exercised. A successful process probe does not establish successful installation on the affected system.
