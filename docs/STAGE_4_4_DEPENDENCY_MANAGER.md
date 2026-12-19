# Optional components on Windows 11 x64

Open **Settings → Video → Manage optional components**. Advanced also exposes it under Video enhancements. Reviewing the list only reads local files and player capabilities. The source and compressed size are visible before Install.

| Component | Verified artifacts and activation |
|---|---|
| [zhongfly Windows mpv development build](https://github.com/zhongfly/mpv-winbuild/releases/tag/2026-12-18-af46702b05) | 33,641,848 bytes. `mpv-af46702/libmpv-2.dll`. The installer launches a child probe of the hashed candidate to initialize headless mpv and check FFmpeg MCI and the native Motion options. Restart to load. |
| [open-svpflow nightly](https://github.com/Z1xus/open-svpflow/releases/tag/nightly-20261216-badc0de43f58) | 4,096,088 bytes. `flow-badc0de/svpflow2_vs.dll`. Install opts into the fixed VS4 graph. Reopen the clip and explicitly select NVIDIA Optical Flow. The graph checks the DLL hash before loading it. An existing registered svp2 namespace can supply the plugin. A functional test requires a working VS4 host and supported NVIDIA driver/GPU. |

## Trust and recovery

- `apps/desktop/src/components.rs` pins both the archive and DLL SHA-256 digests. Only enumerated component IDs and actions cross IPC. System-directory curl uses HTTPS and size limits. System tar extracts one approved member after an exact size and hash check. No admin, driver change, installer executable or shell command is needed. The pins verify file identity against the reviewed downloads. They do not certify upstream code.
- Staging uses a unique directory under `%LOCALAPPDATA%\OpenPlayer\components`. An enable marker is written after verification. Cancel terminates the running helper. Errors leave the baseline installation in place. Interrupted processes can leave an unused staging folder. Verify & repair rechecks a valid copy offline or downloads the pinned copy when damaged. A locked file can require rollback, restart and repair.
- Available means a pinned download exists. Missing means enabled but absent. Broken means a digest mismatch. Installed means the plugin is recognized. Verified refers to the playback library probe, independent of real GPU processing. Disabled keeps files. Removal pending restart handles Windows file locks. A loaded DLL continues until exit. A new pinned version requires a manifest change. There is no background release lookup or general Outdated detector.
- Roll back the playback update and restart to return to the launcher DLL. A managed startup failure also attempts the previous DLL. For recovery set `$env:OPENPLAYER_SAFE_MODE = '1'` before launch, roll back in Settings, close, then run `Remove-Item Env:OPENPLAYER_SAFE_MODE` in the same shell. Use Remove for optional binaries. Baseline and user-installed runtimes remain untouched.

## Separate installations and exclusions

[VS R82](https://github.com/vapoursynth/vapoursynth/releases/tag/R82) requires a compatible Python host and VSScript ABI. The portable archive alone cannot establish the Python environment. [MVTools](https://github.com/dubhatervapoursynth/vapoursynth-mvtools/releases/tag/v29_2) and [RIFE NCNN Vulkan](https://github.com/styler00dollar/VapourSynth-RIFE-ncnn-Vulkan/releases/tag/r9_mod_v33) need tested matching VS plugins, plus model 23 and SCDetect for RIFE. See [setup](frame-generation.md). The component page distinguishes bridge and opt-in evidence. It cannot enumerate all externally registered plugins or verify their model provenance without initializing them.

TensorRT, NvOFFRUC, driver extensions and proprietary neural runtimes require separate integration, licensing or device checks. No automatic installer is offered for those components. FFmpeg functionality comes from the loaded player. The existing shader set ships with its notices. Windows end-to-end download, extraction, cancellation and locked-file behavior require the [native checks](STAGE_4_4_HARDWARE_TESTING.md).
