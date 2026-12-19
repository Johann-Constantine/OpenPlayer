# Optional component installation

Use **Manage optional components**. Selecting **VapourSynth + MVTools** obtains the complete portable CPU host. Selecting **NVIDIA Optical Flow plugin** installs or revalidates that host and checks plugin registration. Restart after changes, then select the desired engine manually. Ordinary managed use requires no environment variables or system Python. The managed location is under `%LOCALAPPDATA%\OpenPlayer\components`. Disabling keeps files. Removal of the interpreter is scheduled for restart. Disable and restart before repair if a DLL is locked.

| Component | Evidence and remaining requirements |
|---|---|
| Playback | Existing verified mpv update or launcher libmpv. Requires a compiled VS filter for external engines. If the bridge is missing, install the playback engine update and restart. |
| Portable VS4 | [CPython x64 3.12.10](https://www.nuget.org/packages/python/3.12.10), [VapourSynth R82 portable](https://github.com/vapoursynth/vapoursynth/releases/tag/R82), bundled cp312 abi3 wheel and [MVTools 29 x64](https://pypi.org/project/vapoursynth-mvtools/29/). About 46.8 MiB downloaded plus extraction space. |
| MVTools | Validate Super, both directions of Analyse and a real FlowFPS frame. An isolated player process then verifies the VS graph, size and 48 fps timestamps on generated 320 × 180 moving video. Actual media still needs even software-decoded planar 4:2:0 SDR. |
| NVIDIA Optical Flow | Additional [open-svpflow DLL](STAGE_4_4_DEPENDENCY_MANAGER.md), CUDA device, NVIDIA Optical Flow driver and compatible hardware. Probe the exported VS function. Require live processing evidence before reporting readiness. Registration alone does not run an NVIDIA workload. |
| RIFE NCNN Vulkan | [Trusted external installation](frame-generation.md) with VS4, SCDetect, RIFE plugin, permitted model 23, Vulkan and limited-range BT.709. The reviewed Windows release DLL alone does not include the model. Plugin function checks precede inference. Model and device viability are checked by actual initialization. No automatic weight download or verification of arbitrary external provenance. |
| FFmpeg, AMF and GPU Motion | Use runtime filter and option evidence. AMF additionally needs a matching AMD renderer. GPU Motion needs the optional build and active display synchronization. |

## Trust and recovery

[Manifest and installer](../apps/desktop/src/components/host.rs) and [download layer](../apps/desktop/src/components.rs) use fixed HTTPS URLs, byte limits, exact SHA-256 and system curl/tar. The host tree hash covers sorted slash-separated relative names, a zero separator and raw file SHA-256 digests. Reject reparse points. Remove generated Python bytecode before activation. The isolated path file restricts imports. Load verified python312.dll by absolute path for the python3.dll API forwarder. The portable interpreter and plugin are native code running with user privileges.

The ordinary startup checks the installed tree before use. Explicit VSSCRIPT_PATH, external RIFE opt-in and safe mode prevent managed host selection. Inherited managed variables are cleared before in-app restart selection. A damaged payload cannot pass verification. Use Verify & repair. The component panel distinguishes installation, missing dependencies, unsupported hardware, pending verification and observed success or failure. Cancellation or failure can leave a separately installed host available for reuse. No plugin, model or runtime binaries are added to Git.
