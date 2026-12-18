# Enhancement compatibility and recovery

The native planner validates typed settings. A negotiated pre-render filter runs before the gpu-next shader stages. The player owns one labeled filter, refuses foreign graphs and removes only its own filter. No scripts, paths or filter expressions are supplied by the UI. Source and effective state remain separate.

| Request | Decision and order |
|---|---|
| Smart + deband, chroma, bilateral denoise, restoration, scaling or dither | Compatible on supported SDR. Plane hooks and MAIN/OUTPUT dependencies determine the actual order. Smart is unchanged. |
| Standard, RTX SR or Intel VSR + Smart or other SDR shaders | Compatible for matching direct D3D11VA surfaces. Scale first, then budget the post-scale shader dimensions. D3D11 temporarily replaces Anime4K/FSRCNNX enlargement. Turn scaling off to restore the saved choice. |
| FFmpeg, external RIFE or AMF + SDR shaders | Interpolate before renderer hooks. Budget at output cadence. Neural enlargement or restoration adds a load warning. |
| RTX SR + RTX HDR | Demanding experimental request. Choose RTX SR then check HDR. A single D3D11VPP pass must report both extension acknowledgements, expected dimensions and PQ/BT.2020 before requesting HDR presentation. NV12 or experimental P010 SDR input. HDR requires ten-bit output. |
| RTX HDR + SDR creative hooks | Incompatible transfer functions. Disable Smart first. Other SDR preset stages pause for HDR. No HDR PNG divider. |
| Fixed Motion + D3D11 scaling/HDR | Single managed pre-render slot. Use fixed Motion with shader scaling or display-rate GPU Motion with D3D11 on a compatible renderer. The pinned DLL lacks the latter. |
| Smart + adaptive sharpen | Allowed where supported. Watch for halos and amplified noise. Adaptive sharpen is disabled under Wine. |
| FSRCNNX + KrigBilateral | Expensive. Account for doubled luma dimensions and inspect color edges. |
| Duplicate neural enlargement, Fast C + extra denoise | Select one expansion or denoising stage. |
| Native HDR + SDR creative passes | Suspend SDR stages to preserve the signal mapping. |

Separate subtitles remain in mpv composition. HUD and settings are outside the video. Burned-in text is part of the source. Use **B** for whole-stack bypass. Paused **Compare Smart Enhance** keeps scaling and the other effects, **Compare with standard scaling** keeps the same remaining hooks and fitted dimensions, and the Original picture divider keeps fixed Motion running on the same paused frame. Motion alone provides no spatial difference. The exact-seek, timestamp, geometry and GPU readback guards still apply. Use live bypass for motion.

## Protection

**Compatible** requests proceed automatically. **Demanding** cases prompt for the current configuration, media generation and display. Examples include battery operation, high CPU rates, RIFE, combined RTX and stacking a processor with neural restoration. **Incompatible** format, transfer, runtime, device and insufficient memory cases have explicit reasons. Advanced → Hardware → Resource protection selects automatic, warning with a longer grace period or manual load override. The manual setting persists. Confirming an individual request does not persist to disk.

Budget estimates reserve decode, filter, output and intermediate surfaces. Charge the pre-render estimate before admitting renderer hooks. Limit discretionary processing to half the remaining local budget, or 256 MiB when unknown. External RIFE reserves an additional 1 GiB estimate. This is neither an allocation nor a guarantee of sufficient Vulkan memory on another adapter.

The processor checks rolling playback progress, drops, timing convergence and A/V error above 100 ms at intervals of at least 500 ms. After 2/4/6 consecutive misses depending on policy, reduce working size where supported, then optional quality, then target to 2× only if adaptive rate is enabled and the rate is higher. Finally stop the unstable processor. A backend change can require a different decoder or device and stays explicit. Display-rate GPU Motion has a separate pass monitor which can reduce scale and trace steps before stopping. The shader guard samples fresh renderer passes roughly once per second. It warns on pressure and reduces after 3/5/8 consecutive samples, including pass times above 80% of the frame budget. Missing requested passes or failed device negotiation can terminate earlier. Automatic reductions and failures latch until retry or a relevant configuration change. Manual never bypasses critical protections. A B hold does not clear failure history.

The UI shows separate processor and shader reasons. A configured hook, a matched pass name, a timed filter and an actual neural effect are different evidence. Presentation latency, true generated and repeated counts, physical scanout, utilization and thermal readings remain unknown where telemetry is absent.

See the [pair matrix](STAGE_4_3_COMPATIBILITY_MATRIX.md) and [timing guide](frame-generation.md).
