# Frame Generation

Use **Settings → Advanced → Video enhancements → Frame Generation** to save provider, rate and limits. In playback press **E** and choose the saved rate under **Motion**. Original removes interpolation. Hold **B** for temporary bypass. These choices use the existing global, per-file and named profile system. Auto follows the decoder selection. It never loads RIFE automatically.

| Engine | Requirements | Evidence |
|---|---|---|
| FFmpeg minterpolate | Select Software decoding, progressive SDR YUV420P, 32×32 through 1280×720. Start with 320×180 at 24 fps. | Real motion-compensated midpoint, cut/hold, timestamps and live A/V tests. 720p is an admission ceiling, not a real-time promise. |
| AMD AMF FRC | AMD renderer, direct D3D11VA NV12 SDR, 2× through 1080p and the mpv amf_frc filter. | Conditional integration. Native AMD validation remains open. |
| External RIFE v4.6 | Explicit selection, opt-in environment variable, mpv VapourSynth filter, trusted plugins, software decode and a Vulkan device. Requires even planar YUV420 8/10-bit limited-range BT.709 SDR, 64 pixels per axis through 1920×1080. | Experimental integration. No physical NVIDIA or external RIFE execution in this environment. |
| NvOFFRUC, DLSS-G, XeSS-FG | Require additional interfaces, runtime rights and verification described in [research](stage-4-2-research.md). | No operational provider. |

All paths require the Windows gpu-next D3D11 context, 1× playback, sufficient memory and a display able to accommodate the rate. A steady input measurement is required before activating motion. Changing a selection never forces an unrelated provider or decoder.

## Timing

The scheduler recognizes 24000/1001, 24, 25, 30000/1001, 30, 48000/1001, 48, 50, 60000/1001 and 60 fps. Integer targets preserve the source rational. Custom rates are entered to 0.001 fps and standard fractional forms such as 59.940 resolve to their precise rational. Display mode uses the current refresh rounded to 0.001 Hz. Targets must exceed the input, stay within 6×, respect the user's maximum (120 default, 360 ceiling) and fit the display. On a 165 Hz panel with 23.976 fps input, start with 2× (47.952 fps). A literal 165 fps would exceed 6×. Unavailable combinations explain why.

FFmpeg uses source timestamps and the requested output time base. The optional adaptive overlap and variable block switch sets AOBMC and VSBMC. Frame-difference scene detection is always enabled. Lower thresholds detect smaller changes. RIFE uses a defined constant-rate time base and fractional interpolation between adjacent frames. The same numeric threshold maps to SCDetect's normalized units. AMF controls cuts internally. Cut detectors can miss edits. No general VFR fidelity claim.

mpv handles pause, frame stepping and seek flush. A step while active may land on a generated frame. Speed changes away from 1×, buffering, observed seeks, display revisions and device failures suspend motion. File replacement removes the labeled filter. Seek and chapter discontinuities use the underlying filters' reset paths, including destruction of the VapourSynth graph. Fullscreen rechecks fit and refresh. Stable playback must qualify again. Slow output, drops and A/V drift trigger [protection](enhancement-stacking.md). Subtitles stay on the media clock. Estimated filter FPS includes real and synthetic frames, is averaged over recent timestamps and can take several seconds to settle. It cannot prove generated-frame count or physical presentation.

## External RIFE on Windows

This is opt-in native and Python code execution inside the player process. Only use trusted, compatible x64 components. OpenPlayer does not download them. Install a trusted [VapourSynth](https://github.com/vapoursynth/vapoursynth/tree/fdd1847319483006a03d67aeddf296c1d8960b8b) API 4 environment with VSScript, Python bindings, zimg resize, misc.SCDetect and the [RIFE plugin](https://github.com/styler00dollar/VapourSynth-RIFE-ncnn-Vulkan/tree/c3ec6aabc07c8fa37a4f58d7fed9e2ad1fc1b13f). Follow its Windows installation instructions. Verify the origin, license and hash of the plugin and permitted model 23 (rife-v4.6_ensembleFalse) under its models directory. Check that the plugin's default Vulkan GPU is suitable. DXGI renderer preference does not select this Vulkan device. Do not assume commercial weight rights from the MIT plugin license.

For a trusted installation where VSScript.dll is already discoverable, use a temporary PowerShell session in the checkout.

```powershell
$env:OPENPLAYER_ENABLE_RIFE = '1'
.\Start-OpenPlayer.cmd
```

If needed set VSSCRIPT_PATH to the absolute path of that installation's VSScript.dll before starting. Remove OPENPLAYER_ENABLE_RIFE from the environment after closing the experiment. Select RIFE, Software, 2× and Motion on a short sample. Confirm the workload prompt. The fixed [streaming graph](../crates/playback/src/rife.vpy) receives bounded integers only. It marks cuts, converts limited BT.709 into floating RGB, processes one GPU thread, dithers back to the same planar depth and sets output durations. mpv uses one concurrent request and six buffered input slots. CPU-to-GPU transfers, native dependencies and driver memory remain significant. A runtime failure can require a restart with the opt-in removed. Avoid private material during validation.

## Reproduce

Run `python scripts/check-motion.py` with FFmpeg on PATH for translation, hard cuts, holds and non-integer conversion. For live libmpv use the ignored playback tests in the [report](stage-4-2.md). Never count duplicated images as generated based solely on FPS.
