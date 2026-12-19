# Frame Generation

Use **Settings → Advanced → Video enhancements → Frame Generation** to save engine, rate and limits. During playback press **E** and choose Motion. Hold **B** to bypass. Original removes optional processing. Settings follow the current profile. For automatic setup use **Settings → Video → Motion → Smooth** with an ordinary progressive 720p or 1080p SDR sample. Stable real-time output depends on the device and clip.

| Engine | Requirements and trade-offs |
|---|---|
| Auto | Checks compatible GPU display timing and direct AMD AMF 2×. No implicit CPU processing. See [Stage 4.6](STAGE_4_6_MOTION_DIAGNOSTICS.md). |
| FFmpeg MCI | Software 8-bit planar YUV420/422/444 or NV12. Ten-bit planar 4:2:0 and P010 SDR convert to 8-bit. Direct D3D11VA NV12 or P010 adds one readback and planar conversion. Software avoids that transfer. Balanced uses HEXBS and OBMC, high quality uses EPZS, adaptive overlap and variable blocks. Two frames of lookahead. |
| AMF FRC | AMD renderer, direct NV12 or P010 SDR through 3840×2160, 2×, mpv amf_frc. Native or performance search. Native testing pending. |
| MVTools FlowFPS | Optional CPU motion compensation on planar 8/10-bit. Higher quality increases pel precision and uses smaller blocks. |
| NVIDIA Optical Flow | Optional open-svpflow VS4 plugin with an NVIDIA CUDA device and optical-flow support. Uses an 8-bit estimation plane and preserves synthesis depth. Higher quality uses bidirectional full-scale estimation. This path still transfers frames. |
| RIFE | Optional NCNN Vulkan plugin with model 23, software limited-range BT.709 8/10-bit 4:2:0. One GPU worker. |
| GPU Motion | Experimental renderer interpolation at display rate. Requires gpu-next D3D11 and public mpv motion controls. The baseline DLL lacks them. The [optional playback update](STAGE_4_5_DEPENDENCY_MANAGER.md) passed the controls probe. The option can follow D3D11 processing on capable builds and replaces fixed Motion. |

## Timing and sizing

Fixed Motion accepts steady 23.976, 24, 25, 29.97, 30, 47.952, 48, 50, 59.94 or 60 fps. Choose 2–6×, custom to 0.001 fps, or display match. Standard fractional rates keep their rational values. Effective demand equals target multiplied by playback speed. Display match divides refresh by speed. The output must exceed the source, fit the display and respect the 6× and user caps. Adaptive rate can lower the effective rate. A 165 Hz panel with 23.976 fps input can use 47.952 fps. Matching 165 directly exceeds 6× at normal speed.

Preserve Resolution and Balanced keep the decoded dimensions. Balanced limits optional search effort. Prioritize Smoothness explicitly allows a 1280×720 box and one further reduction under pressure on CPU or external graphs. An explicit Advanced cap overrides the box. Any such reduction affects **all** input frames. See the [spatial audit](STAGE_4_5_MOTION_QUALITY.md). GPU Motion instead scales motion estimation, uses the display clock and requires the refresh to fit Maximum FPS. Higher trace steps cost more. Lower motion trust blends more uncertain samples.

Fixed processing qualifies source cadence before startup. It cannot guarantee VFR fidelity. mpv handles seek flushing. A matching installed filter stays attached during pause, seeking and buffering. Timing feedback waits for playback. Changing target on the same qualified input reuses the source timing. Allow at least 100 output frames for a reliable post-change FPS estimate. A generated frame can be the current paused image. Compare spatial changes on that frame or use B for live bypass. See [recovery](enhancement-stacking.md).

## External engines on Windows

Choose VapourSynth + MVTools or the NVIDIA Optical Flow plugin in Manage optional components to install the managed chain. Restart once. The remaining setup below is for external installations.

All three VS4 paths execute native code and Python inside the player. Use only trusted, compatible x64 components. Install [VapourSynth API 4](https://github.com/vapoursynth/vapoursynth) with VSScript, Python bindings and zimg resize, plus one plugin. Use an mpv build exposing the VapourSynth filter, Software decoding, even planar 4:2:0 SDR and a short test clip. Verify licenses and hashes before loading. Specify VSSCRIPT_PATH for VSScript.dll if needed. For manually installed plugins set the corresponding temporary opt-in to 1 before launch. Remove it after closing. The [managed optical-flow plugin](STAGE_4_5_DEPENDENCY_MANAGER.md) uses the install choice as its opt-in.

- [MVTools](https://github.com/dubhater/vapoursynth-mvtools/tree/ed90ee9) uses OPENPLAYER_ENABLE_MVTOOLS. Requires core.mv.Super, Analyse and FlowFPS.
- [open-svpflow](https://github.com/Z1xus/open-svpflow/tree/badc0de43f58be9468edc98631fef612edfbab27) uses OPENPLAYER_ENABLE_NVOF or the managed plugin enable marker. Requires svpflow2_vs.dll exposing core.svp2.SmoothFps_NVOF and a compatible NVIDIA driver. Select the CUDA ordinal. Minimum working size 160×128. This integration uses NVIDIA Optical Flow, distinct from NvOFFRUC.
- [RIFE NCNN Vulkan](https://github.com/styler00dollar/VapourSynth-RIFE-ncnn-Vulkan/tree/c3ec6aabc07c8fa37a4f58d7fed9e2ad1fc1b13f) uses OPENPLAYER_ENABLE_RIFE. Requires misc.SCDetect, core.rife.RIFE and authorized model 23 (rife-v4.6_ensembleFalse). Select Vulkan default or a known ordinal. Plugin and weight rights are separate.

## External RIFE on Windows

This is opt-in native and Python code execution inside the player process. Only use trusted, compatible x64 components. OpenPlayer does not download them. Install a trusted [VapourSynth](https://github.com/vapoursynth/vapoursynth/tree/fdd1847319483006a03d67aeddf296c1d8960b8b) API 4 environment with VSScript, Python bindings, zimg resize, misc.SCDetect and the [RIFE plugin](https://github.com/styler00dollar/VapourSynth-RIFE-ncnn-Vulkan/tree/c3ec6aabc07c8fa37a4f58d7fed9e2ad1fc1b13f). Follow its Windows installation instructions. Verify the origin, license and hash of the plugin and permitted model 23 (rife-v4.6_ensembleFalse) under its models directory. Check that the plugin's default Vulkan GPU is suitable. DXGI renderer preference does not select this Vulkan device. Do not assume commercial weight rights from the MIT plugin license.

For a trusted installation where VSScript.dll is already discoverable, use a temporary PowerShell session in the checkout.

```powershell
$env:OPENPLAYER_ENABLE_RIFE = '1'
.\Start-OpenPlayer.cmd
```

The [streaming graph](../crates/playback/src/motion.vpy) receives bounded integers only. mpv uses one concurrent request and six buffered input slots. The RIFE plugin and its models require external installation. An incompatible plugin can crash the process. Restart with the opt-in removed. CUDA and Vulkan ordinals are independent of DXGI renderer preference. Requested device and actual plugin execution need separate verification.

## Reproduce

Run `python scripts/check-motion.py` with FFmpeg on PATH for translation, hard cuts, holds and non-integer conversion. Run `python scripts/check-motion-graphs.py` for simulated VS4 calls. For live HD libmpv tests use the [fixture generator and commands](STAGE_4_4_HARDWARE_TESTING.md). Never count duplicated images as generated based solely on FPS.
