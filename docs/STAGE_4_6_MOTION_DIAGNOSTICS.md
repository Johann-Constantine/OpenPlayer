# Stage 4.6 Motion routing

Manual activation is required. Auto Enhance never requests Motion. **Automatic** inside Motion previously allowed FFmpeg minterpolate and a software decoder transition. A missing optional GPU provider could leave full CPU interpolation active. Another path submitted work at the entire display rate. The old screenshot and a selected resolution cannot establish which one the owner ran.

## Selection

- Check gpu-next support, motion controls, display refresh, speed, requested multiple or custom FPS, rate cap, power, hardware, previous failure and display memory budget. Advanced Auto requires a display match within 0.1 Hz. Simple adaptive multiples allow a 26% gap so 23.976 × 2 can use 60 Hz. That budget excludes a 165 Hz display for the same request. Custom targets remain strict. Explicit GPU Motion can still follow the full display.
- Check direct AMD AMF 2× on an eligible AMD renderer, D3D11VA surface, SDR, supported format, filter availability, size up to 3840×2160 and memory. No automatic CPU fallback. Changing to Auto releases an old CPU route. If no GPU route qualifies, explain the block and retain ordinary playback. Use Advanced to choose FFmpeg or a trusted external engine manually.
- Native display processing has separate option, initialization, sync and motion-pass evidence. Fixed-rate processing requires stable input cadence, matching dimensions and settled output timestamps. Existing recovery watches drops, A/V drift, playback progress, render budget and repeated misses. Pressure can reduce search complexity or an adaptive rate, then stop processing. Failure history is scoped to the live guard, not benchmarked across machines.
- A registered plugin, listed filter or GPU model does not prove working frame generation. Auto never promotes a CUDA or Vulkan plugin solely from discovery. NVIDIA Optical Flow, MVTools and RIFE require explicit selection. TensorRT and NvOFFRUC have no integrated provider.

## Reading the route

**Settings → Video → Motion** and **Advanced → Video enhancements → Frame Generation** separate the requested setting, selected candidate, status, compute device, decoder, rates, drops and reason. Expand **Frame sizes and timing**. Size estimates use the renderer's geometry. Device labels marked requested are unconfirmed. The fixed-rate wall estimate multiplies measured filter cadence by elapsed media time divided by wall time over a short advancing interval. It is withheld on pause, seek and discontinuities. mpv cannot count distinct synthesized frames delivered to this panel. Display sync and GPU pass time are separate evidence.

| Route | Transfer and spatial cost |
|---|---|
| Display Motion | Renderer-local sampling at display timing. Reduced flow scale affects estimation. Original input stays full size. Interpolation can blend. Cross-adapter presentation costs remain unknown. |
| Direct AMF | GPU surface path. Search resolution is internal. Verify post-filter size. |
| FFmpeg / MVTools | CPU. A hardware-decoded FFmpeg input may require one download and planar conversion. Motion search and synthesis use the working picture. Preserve keeps its size. Avoid HD CPU work on a constrained laptop. |
| NVIDIA Optical Flow / RIFE | External VS paths use host frames and GPU processing. Transfer overhead and driver selection must be measured. A smaller flow field can coexist with source-sized synthesis. A whole-picture resolution cap affects originals as well. |

Only explicit caps or Smoothness permit whole-picture reduction. The guard keeps identical graphs installed. No new model or cross-adapter copy path was added. See the [graph reference](frame-generation.md), [native display code](../crates/playback/src/display_motion.rs), [mpv renderer](https://github.com/mpv-player/mpv/tree/af46702/video/out) and [FFmpeg minterpolate](https://ffmpeg.org/ffmpeg-filters.html#minterpolate). A synthetic moving patch distinguishes a compensated midpoint from a blend for FFmpeg only. See the [test results](STAGE_4_6_PERFORMANCE_REPORT.md).
