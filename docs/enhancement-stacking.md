# Enhancement compatibility and recovery

The native planner validates typed settings. A negotiated pre-render filter runs before the gpu-next shader stages. The player owns one labeled filter, refuses foreign graphs and removes only its own filter. No scripts, paths or filter expressions are supplied by the UI. Source and effective state remain separate.

| Request | Decision and order |
|---|---|
| Smart + deband, chroma, bilateral denoise, restoration, scaling or dither | Compatible on supported SDR. Plane hooks and MAIN/OUTPUT dependencies determine the actual order. Smart is unchanged. |
| Standard, RTX SR or Intel VSR + Smart or other SDR shaders | Compatible for matching direct D3D11VA surfaces. Scale first, then budget the post-scale shader dimensions. D3D11 temporarily replaces Anime4K/FSRCNNX enlargement. Turn scaling off to restore the saved choice. |
| FFmpeg, external RIFE or AMF + SDR shaders | Interpolate before renderer hooks. Budget at output cadence. Neural enlargement or restoration adds a load warning. |
| RTX SR + RTX HDR | Demanding experimental request. Choose RTX SR then check HDR. A single D3D11VPP pass must report both extension acknowledgements, expected dimensions and PQ/BT.2020 before requesting HDR presentation. NV12 SDR only. |
| RTX HDR + SDR creative hooks | Incompatible transfer functions. Disable Smart first. Other SDR preset stages pause for HDR. No HDR PNG divider. |
| Motion + D3D11 scaling/HDR | Separate negotiated input contracts. Software planar motion lacks direct D3D11VA surfaces and AMF uses AMD. No validated inter-filter surface chain. Use shader scaling with motion. |
| Smart + adaptive sharpen, duplicate neural enlargement, Fast C + extra denoise | Block redundant stages. Watch other detail stacks for halos, plastic texture, oversaturation or crushed blacks. |
| FSRCNNX + KrigBilateral, native HDR + SDR creative passes | Block changed luma dimensions or incompatible signals. Preserve source mapping. |

Separate subtitles remain in mpv composition. HUD and settings are outside the video. Burned-in text is part of the source. Use **B** for whole-stack bypass. Paused **Compare Smart Enhance** keeps scaling and the other effects, **Compare with standard scaling** keeps the same remaining hooks and fitted dimensions, and Original removes all optional stages. The exact-seek, timestamp, geometry and GPU readback guards still apply. Use live bypass for motion.

## Protection

**Compatible** requests proceed automatically. **Demanding** cases prompt for the current configuration, media generation and display. Examples include battery operation, high CPU rates, RIFE, combined RTX and stacking a processor with neural restoration. **Incompatible** format, transfer, runtime, device and insufficient memory cases have explicit reasons. Advanced → Hardware → Resource protection selects automatic, warning with a longer grace period or manual load override. The manual setting persists. Confirming an individual request does not persist to disk.

Budget estimates reserve decode, filter, output and intermediate surfaces. Charge the pre-render estimate before admitting renderer hooks. Limit discretionary processing to half the remaining local budget, or 256 MiB when unknown. External RIFE reserves an additional 1 GiB estimate. This is neither an allocation nor a guarantee of sufficient Vulkan memory on another adapter.

The processor checks rolling playback progress, drops, timing convergence and A/V error above 100 ms at intervals of at least 500 ms. After 2/4/6 consecutive misses depending on policy, reduce FFmpeg adaptive compensation first when selected, then stop unstable processing. The shader guard samples fresh renderer passes roughly once per second. It warns on pressure and reduces after 3/5/8 consecutive samples, including pass times above 80% of the frame budget. Missing requested passes or failed device negotiation can terminate earlier. Automatic reductions and failures latch until retry or a relevant configuration change. Manual never bypasses critical protections. A B hold does not clear failure history.

The UI shows separate processor and shader reasons. A configured hook, a matched pass name, a timed filter and an actual neural effect are different evidence. Presentation latency, true generated and repeated counts, physical scanout, utilization and thermal readings remain unknown where telemetry is absent.
