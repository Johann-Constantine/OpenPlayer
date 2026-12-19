# Recommended for this video

In **Simple → Video**, Recommend is the default. Disabled stops sampling and hides the proposals. Automatic is optional. The [ranking code](../apps/desktop/ui/src/recommend.ts) builds five spatial configurations from a clean Original. They may converge when no safe benefit is apparent.

| Objective | Selection rule |
|---|---|
| Original | First for HDR, unverified output, native high detail, weak evidence without a scaling need, insufficient memory or processing failure |
| Recommended | Combine compatible spatial operations where evidence supports each pass |
| Natural | Prefer conventional filtering and very light step reduction under detail or grain risk |
| Maximum Detail | Consider EWA Lanczos and eligible luma reconstruction on soft enlarged SDR |
| Performance | Prefer a single inexpensive scaling pass under power or processing constraints |

## Evidence to decision

- Compute bits per pixel per frame from available bitrate and nominal FPS. A value below 0.035 for HEVC, AV1 or VP9, or 0.06 for other codecs, lowers the threshold for investigating periodic edges. A bitrate alone cannot trigger cleanup.
- Flat regions plus contour density can suggest graphics. Above 1.2× on both axes, consider Anime4K S on a sufficiently provisioned GPU. At native size consider subsampled chroma reconstruction. Soft planar content above 1.3× can qualify for FSRCNNX. Soft edges without evident damage can instead use restrained Smart Enhance. Banding or block evidence can add light debanding. The bilateral path requires additional compression and low-texture evidence.
- Strong curvature, halo risk, texture, fast cadence, large variation or clipped areas suppress aggressive reconstruction. Avoid detail boosts in dark footage. Downscaling favors Spline36. No automatic supersampling, vendor extension, frame generation or HDR conversion.
- Resolve the actual renderer separately from display ownership. Compare half the free DXGI local budget against a minimum reserve of 96 MiB or 48 bytes per larger source/output pixel. Require additional margin on hybrid systems. Constrain heavier passes for integrated graphics, unknown budgets, battery, high cadence, software decode pressure and weak CPU calibration. Compare GPU p95 from at least eight measured samples to 72% of the playback interval. These are scheduling heuristics. Workload labels describe extra passes and do not predict utilization. Native admission checks the real renderer, format, memory, active passes, frame timing, drops and sync. Unknowns can still prevent application.
- Rank useful candidates by suitability, keeping empty variants below Original. No quality percentages are inferred. Features are bundled with the player. Optional Motion engines are excluded even when installed. Decoder choice and color policy remain in the native planner.

## State and recovery

Preview suspends the saved picture for 20 seconds of playback. Pause and choose Compare to reuse the existing ticketed same-frame capture. Apply keeps the proposal until restoration, manual edits or a new file. Customize opens the existing controls. Explicit edits follow the usual global or file scope. Restore removes the temporary layer. Neither Preview nor Apply overwrites global, file or named profiles. While manual Motion is enabled, stop it explicitly before applying a spatial recipe. B remains available.

Automatic requires advancing playback, a current hardware snapshot, stable samples, AC power and unmodified Original. A saved global choice, unresolved file identity, file override, recovery, bypass, exclusive playback or export prevents automatic changes. A user can explicitly allow adjustments over a saved Original. Each generation gets at most one automatic decision. A failed request, protected reduction or loss of automatic eligibility restores the previous configuration and prevents retries for that generation. The renderer may independently adapt the effective scaler when the viewport changes. Captured comparisons cannot verify monitor scanout, temporal behavior or vendor processing.
