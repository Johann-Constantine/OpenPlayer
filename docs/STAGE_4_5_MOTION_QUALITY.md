# Motion spatial quality

The 4.4 Simple profile could request 180p after calibration or in Performance. Auto also reduced all CPU input to approximately 270p at 48 fps and defaulted external processing to 720p. Recovery shrank the picture first. The resulting blur affected even timestamps corresponding to originals.

**Preserve Resolution** now passes through decoded dimensions. **Balanced** limits optional search complexity at source size. **Prioritize Smoothness** explicitly permits a 1280 × 720 bounding box and one additional 0.67 size factor under pressure. A nonzero Advanced cap is an explicit override. Simple performance, battery and calibration no longer apply frame caps. Existing explicit Advanced caps are retained. Reset Working resolution to Follow quality preference for full size.

| Route | Estimation and synthesis |
|---|---|
| GPU Motion | Public renderer estimation scale and trace controls. Retains source input, follows the display clock. Fitted synthesis size is an estimate. Check display sync and observed passes. |
| NVIDIA Optical Flow | Fast mode requests half-size estimation from 640 × 360. open-svpflow takes the working picture for synthesis and a separate 8-bit estimation input. Device behavior requires NVIDIA verification. |
| MVTools | Pyramids, forward/backward vectors and FlowFPS at working resolution. Balanced limits pel precision and search. No independent vector rescaling across pictures. |
| RIFE NCNN Vulkan | Plugin controls internal inference. RGB conversion returns to planar working size. Model 23 and SCDetect are external. |
| FFmpeg | HEXBS/OBMC or higher cost EPZS/AOBMC. minterpolate couples estimation and compensation. Full size avoids spatial loss but 10-bit inputs still undergo the existing precision conversion. |
| AMF | Direct eligible AMD 2× path. Vendor controls internal search resolution. |

The managed route prefers available display-rate GPU processing or compatible direct AMF before CPU work. Manual backends stay manual. Under pressure lower quality first, then reduce an allowed adaptive target above 2×. Only Smoothness permits a further automatic full-picture reduction. Stop expensive processing when deadlines remain unattainable. The guard retains load confirmation and memory protection. Advanced reports decoded, estimated, synthesized, retained input and presentation sizes where known. See [timing and fidelity](STAGE_4_5_PERFORMANCE_REPORT.md).

Separate low-resolution vector search and high-resolution warping require a compatible vector representation, occlusion masks, timestamps and access to the full input surfaces. Reusing FFmpeg or MVTools vectors on differently scaled frames without those contracts risks ghosting and misalignment. The common fallback keeps full dimensions rather than inventing a vector conversion.
