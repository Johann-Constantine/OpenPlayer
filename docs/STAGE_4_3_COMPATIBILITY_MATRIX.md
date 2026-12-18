# Stage 4.3 compatibility matrix

Generated with `python scripts/compatibility-matrix.py`. These are 26 individual contracts and 325 pair decisions under matching input conditions. They describe admission policy. Physical test results are tracked separately in [hardware testing](STAGE_4_3_HARDWARE_TESTING.md).

Read the upper triangle. **+** compatible · **C** conversion with a readback · **A** alternative path required · **H** expensive · **E** experimental · **R** redundant · **P** partial comparison or capture · **X** unsupported together. Unsafe device loss, foreign filter ownership, a failed color contract or insufficient memory can override every cell.

## Individual requirements

- **HW** Direct D3D11VA on the render adapter. Decode profile must exist.
- **SW** Software decoder or confirmed automatic software fallback.
- **VP** Standard D3D11 enlargement, direct NV12 or P010 SDR.
- **SR** NVIDIA SR with fitted enlargement. Extension evidence only.
- **IV** Intel VSR with fitted enlargement. Extension evidence only.
- **RH** NVIDIA HDR conversion. Windows HDR, PQ allowed, SDR input and 10-bit PQ output.
- **PQ** Native HDR input with Stage 3 output mapping. PQ passthrough depends on display policy.
- **SE** Smart Enhance SDR MAIN hook. Zero intensity omits the hook.
- **A4** Anime4K enlargement above 1.2×. One enlargement preset.
- **FS** FSRCNNX luma above 1.3×.
- **KB** KrigBilateral on subsampled chroma.
- **SC** Final scaler where resampling is needed.
- **DB** Debanding and optional grain before reconstruction.
- **DI** Dither where the renderer quantizes.
- **AR** Anti-ringing for compatible scaling kernels.
- **CC** Existing bounded equalizer adjustments. Prefer neutral for HDR verification.
- **AS** Adaptive sharpen OUTPUT pass. Disabled on Wine.
- **FF** FFmpeg MCI on CPU. Planar 8-bit YUV or converted NV12.
- **AM** AMD AMF 2× on a direct AMD device.
- **MV** MVTools FlowFPS via explicitly trusted VapourSynth.
- **RF** RIFE NCNN Vulkan via trusted VapourSynth, limited BT.709.
- **OF** NVIDIA optical flow via trusted open-svpflow and CUDA.
- **GM** Native gpu-next motion at display cadence. Requires newer public mpv controls.
- **AB** Paused PNG divider for installed spatial adjustments. Hold Original remains available.
- **SU** Separate subtitle composition. Burned-in text is part of the picture.
- **PN** Existing mpv subtitles screenshot. Captures video plus subtitles before final VO effects.

## Pairs

```text
   HW SW VP SR IV RH PQ SE A4 FS KB SC DB DI AR CC AS FF AM MV RF OF GM AB SU PN
HW  ·  X  E  E  E  E  +  +  +  +  +  +  +  +  +  +  +  C  E  A  A  A  E  +  +  +
SW  ·  ·  A  A  A  A  +  +  +  +  +  +  +  +  +  +  +  +  A  E  E  E  E  +  +  +
VP  ·  ·  ·  X  X  X  X  E  A  A  E  E  E  E  E  E  E  A  A  A  A  A  E  E  E  E
SR  ·  ·  ·  ·  X  E  X  E  A  A  E  E  E  E  E  E  E  A  A  A  A  A  E  E  E  E
IV  ·  ·  ·  ·  ·  X  X  E  A  A  E  E  E  E  E  E  E  A  A  A  A  A  E  E  E  E
RH  ·  ·  ·  ·  ·  ·  X  X  X  X  X  X  X  X  X  E  X  A  A  A  A  A  E  X  E  P
PQ  ·  ·  ·  ·  ·  ·  ·  X  X  X  X  X  X  X  X  +  X  X  X  X  X  X  E  X  +  P
SE  ·  ·  ·  ·  ·  ·  ·  ·  +  +  +  +  +  +  +  +  R  +  E  E  E  E  E  +  +  +
A4  ·  ·  ·  ·  ·  ·  ·  ·  ·  X  +  +  +  +  +  +  +  H  H  H  H  H  H  +  +  +
FS  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  H  +  +  +  +  +  +  H  H  H  H  H  H  +  +  +
KB  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  +  +  +  +  +  +  H  H  H  H  H  H  +  +  +
SC  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  +  +  +  +  +  +  E  E  E  E  E  +  +  +
DB  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  +  +  +  +  +  E  E  E  E  E  +  +  +
DI  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  +  +  +  +  E  E  E  E  E  +  +  +
AR  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  +  +  +  E  E  E  E  E  +  +  +
CC  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  +  +  E  E  E  E  E  +  +  +
AS  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  +  E  E  E  E  E  +  +  +
FF  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  X  X  X  X  X  P  +  +
AM  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  X  X  X  X  P  E  E
MV  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  X  X  X  P  E  E
RF  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  X  X  P  E  E
OF  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  X  P  E  E
GM  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  P  E  E
AB  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  +  +
SU  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  +
PN  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·  ·
```

## Reading conditional combinations

- HW + FF requires NV12. A single download and planar conversion precede MCI. Software input avoids that transfer. External graphs require software planar frames.
- VP, SR or IV replaces neural enlargement. Use a final scaler for remaining resize work. For fixed Motion plus vendor processing choose native GPU Motion on compatible mpv, or keep fixed Motion and use shader enlargement. The managed VF slot cannot negotiate two independent filters.
- With Motion, the divider compares spatial effects on the same paused frame. Use B during playback to assess temporal processing. PNG screenshots cannot verify HDR output or the driver effect.
- The PQ and RH rows refer to SDR enhancement overrides. Stage 3 still maps, scales and quantizes the signal. Subtitle rendering and HUD remain independent.

## Representative stacks

| Request | Expected order and evidence |
|---|---|
| HW + SR + SE + DB + SU | Direct SDR → processor → deband and Smart → subtitle composition. Require matching NVIDIA evidence. Driver activity unverified. |
| HW + SR + RH + GM | Combined processor needs both acknowledgements, fitted size and 10-bit PQ/2020. Display motion requires native support. Simulation or separate test rig only. |
| SW + FF + A4 + SU | One decode → optional resize → MCI → shader enlargement when fitted → subtitles. Monitor clock and drops. |
| SW + OF + SE | YUV → NVOF with an 8-bit estimation plane → synthesis at working depth → Smart. No proof of CUDA execution here. |
| SW + MV + DB + AB | Keep FlowFPS during the paused deband comparison. No second pipeline. |
| FS + KB + SE | Luma, guided chroma and MAIN. Confirm memory, inspect halos and color alignment. |
| HW + PQ + SE | Suspend the SDR request and preserve Stage 3 mapping. Re-evaluate when SDR returns. |
| Missing runtime + Cinema | Explain the missing bridge and retain supported Cinema passes. |
| Lost device + any stack | Suppress optional work, use compatibility recovery and require a deliberate retry. |
