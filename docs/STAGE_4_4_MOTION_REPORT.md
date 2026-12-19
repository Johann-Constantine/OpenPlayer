# Motion on ordinary video

Open a progressive 720p or 1080p SDR movie, choose **Settings → Video → Motion → Smooth** and play at normal speed. On a battery, begin with Performance. A Custom FPS target must fit the display. Optional GPU Motion requires the [playback update](STAGE_4_4_DEPENDENCY_MANAGER.md) and restart. Observe the route and status before judging the result. A steady source and playback after a seek are needed for timing. Hold **B** for bypass.

## Route comparison

| Technology | Decision and spatial behavior |
|---|---|
| NVIDIA optical flow | The hardware supplies vectors. The existing [open-svpflow](https://github.com/Z1xus/open-svpflow/tree/badc0de43f58be9468edc98631fef612edfbab27) VS4 path supplies synthesis. At ≥640×360 working size the fast path can estimate at half scale and synthesize at working size. A separate 8-bit vector input can preserve synthesis depth. This route crosses host memory and needs CUDA, a working VS4 chain and live device validation. |
| NvOFFRUC | Requires ownership and synchronization of registered input/output resources. The embedded libmpv client exposes no such decoder-to-presentation handoff. No capture loop or duplicate decoder was introduced. |
| RIFE TensorRT and NCNN | TensorRT needs compatible engines, runtime and memory validation. The existing Vulkan VS plugin uses model 23, RGB conversion, one worker and scene detection. Transfer and model costs preclude silently choosing it. |
| MVTools | Existing VS4 CPU FlowFPS graph, motion pyramids, forward/backward analysis. A higher quality option costs additional CPU. |
| GPU display Motion | The optional build accepts public motion interpolation, scale, trace steps and strength. gpu-next retains renderer frames and lowers estimation resolution separately. Output follows presentation timing. The renderer can blend uncertain regions. Only active display sync plus observed motion passes qualifies as active. |
| AMD and CPU | Direct eligible AMF 2× first on AMD for fixed Auto. Otherwise FFmpeg minterpolate with scene detection and HEXBS/OBMC or higher quality EPZS/AOBMC. MCI requires two future frames. CPU resizing affects **all** frames, including originals. At 24→48 adaptive size is 480×270 for 16:9. At 60 output it is 430×242. The renderer fits that result to the window. |

## Runtime review

Compared the launcher build `afd386480` to [mpv af46702](https://github.com/mpv-player/mpv/tree/af46702b0501c33c3affee36bd0b2ea871528b83) and [libplacebo 4cae5a1](https://github.com/haasn/libplacebo/tree/4cae5a1bdc32084b4757eca9906433d56f3aa3d4). The newer gpu-next path guards motion support on the appropriate libplacebo API (418 or later). The native motion mode has flow estimation and tracing passes. Ordinary display resampling alone cannot count as Motion. The stock v0.42 release label alone cannot establish these options. Both Windows builds passed the FFmpeg checks. Only the new build passed native option write/read/restore. No raw frame interpolation override is injected into the old renderer. A custom build was unnecessary for those controls.

The [prior reuse audit](STAGE_4_3_TECHNOLOGY_AUDIT.md) covers MPC Video Renderer, MPC-BE, MPC-HC, FrankyRenderer, mpv distributions, FFmpeg, SVP and alternative hosts. Their device management, presentation timing and filter contracts informed this choice. Swapping the entire player, introducing a second clock or interpolating captured subtitles would compromise existing playback. The practical new path is upstream renderer Motion with an independently reversible update.

See [measured results](STAGE_4_4_PERFORMANCE_REPORT.md). None of these measurements establishes sustained GPU frame generation on the laptop.
