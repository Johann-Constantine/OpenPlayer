# Stage 4.6 Auto Enhance evidence

The current video alone supplies playback metadata and sparse image measurements. The recommendation panel shows Mbps and its source before the expandable technical details. Disabled stops video analysis. Opening Media information can still inspect the active demuxer.

## Decision rules

1. Preserve unknown transfer, HDR, wide gamut and interlaced handling. Keep prior failure and pressure guards. Fit the visible crop to the playback area. Enlargement, native size and shrinking have different needs.
2. A stream declaration or at least two distinct playback observations can adjust sensitivity. Use nominal source area and cadence. Heuristic low budgets start at 0.035 bits/pixel/frame for HEVC, AV1 and VP9 and 0.060 for other codecs. The boundary scales by 1.30 for higher chroma sampling or RGB and 1.10 for 10-bit or a corresponding profile. These are decision thresholds, not calibrated quality scores.
3. Require usable sampled image evidence. A lower budget makes the periodic block threshold 0.18 instead of 0.32. A low rate alone never requests a restoration pass. A test keeps the same image metrics while changing reported 720p24 HEVC from 0.70 to 10 Mbps. The moderate block signal changes the recommendation only with supporting low-rate evidence. An isolated rolling sample does not change it.
4. Existing edge strength, halos, film grain, texture, scene variation, clipped areas and dark scenes constrain refinement. A high precision source with visible gradient steps gets a lighter deband setting. Scaling, limited headroom, hybrid rendering, speed, battery, GPU budget and frame-time evidence remain separate constraints. Explanations show the applicable trade-offs.
5. No Motion activation, persistent quality model, folder traversal or network request. User-defined profiles, bypass and prior rollback rules still win.

## Quality research

| Approach | Suitability |
|---|---|
| [BRISQUE](https://docs.opencv.org/4.x/d8/d99/classcv_1_1quality_1_1QualityBRISQUE.html) | Natural image statistics plus a trained regressor. Domain shift on line art, intentional grain and HDR needs validation. |
| [NIQE](https://live.ece.utexas.edu/research/quality/niqe_release.zip) | Pristine reference statistics avoid subjective training labels but still encode a photographic prior. |
| [MUSIQ](https://arxiv.org/abs/2108.05997) and [TOPIQ](https://arxiv.org/abs/2308.03060) | Multi-scale or semantic assessment adds model loading, preprocessing and inference. A score alone does not identify a useful corrective pass. |
| [CLIP-IQA](https://arxiv.org/abs/2207.12396) | Vision-language priors can favor particular content or prompt choices. Expensive for an always-local player and insufficient evidence for restoration. |
| [FFmpeg filters](https://ffmpeg.org/ffmpeg-filters.html), [CAMBI](https://github.com/Netflix/vmaf/blob/master/resource/doc/cambi.md) and animation heuristics | Signal statistics, noise and gradient measurements have clear interpretations. Full-rate analysis or reference metrics require more decoding work or a pristine source. Flat areas, contours and texture on a few existing samples support a tentative style hint. |

Retain the existing local sampler. No new IQA weights are installed. A future trained model would need a license review, paired evaluations on animation, film and web clips, thermal measurements, and a demonstrated advantage over this baseline.
