# Processing compatibility and qualification

Read each entry as conditions for attempting a path. Presence of a filter or a driver is weaker evidence than a successful live session.

| Request | Valid path | Adjustment or failure | Evidence this pass |
|---|---|---|---|
| Original, bypass | Ordinary decoder → required color mapping → output | Preserve profile, remove optional stages | Rust, playback and UI tests |
| Simple Smooth | Eligible GPU display interpolation, or fixed Auto on progressive SDR | AC, refresh, speed, budget and renderer checks. High load requires consent. Actual route visible. | Decision tests, Windows option probe |
| HD fixed MCI | Software planar YUV or NV12, 10-bit SDR 4:2:0 converted to 8-bit | Direct D3D11 NV12/P010 needs one download. CPU working size affects originals. | HD software timing measured. P010 hardware transfer pending |
| AMD 2× | AMD renderer, direct supported SDR surface, amf_frc | Fixed Auto may choose CPU. Explicit AMF stays explicit. | Filter discovery and graph tests |
| MVTools / RIFE / NVOF | Compatible VS4 host, opt-in and trusted plugins, software planar input | RIFE also needs limited-range BT.709, model 23 and Vulkan. NVOF needs NVIDIA/CUDA. | 12 graph contracts, native execution pending |
| Vendor SR or Intel VSR | Correct renderer identity, direct supported NV12/P010, D3D11 processing and real enlargement | Preserve evidence of extension acceptance separately from ordinary scaling | Contracts tested. Hardware pending |
| Smart and spatial scaling | Compatible SDR creative hooks after fixed Motion or admitted processing | Duplicate enlargement and PQ creative conflicts excluded. Memory and timing protection remain active. | Software GPU image audit and UI |
| Native HDR | Tagged PQ/HLG BT.2020 and eligible active non-mirrored output | SDR mapping for unsuitable targets. Monitor output separate from renderer intent. | Policy and HDR fixture tests |
| RTX HDR | Eligible SDR, NVIDIA renderer and direct driver path, supported active HDR display | No creative SDR chain. Combined SR/HDR needs both acknowledgements. | Logic tests. Physical result unknown |
| Fixed Motion with vendor processing | Both need the managed pre-render slot | Simple prioritizes Motion. Advanced may use display Motion after a supported vendor stage. | Guard tests. Stacked GPU work pending |
| External full processing | Explicit exclusive mode, separate authorized converter, local file, new MKV | Disable all optional OpenPlayer stages. Never automatically select it. | Argument, bypass and restoration tests only |
| Independent neural lighting | No documented accessible isolated output | Blocked. No substitute | [Research](STAGE_4_4_DLSS5_RESEARCH.md) |

Use [the planner](STAGE_4_4_PROCESSING_PLANNER.md) for ordering and [the test plan](STAGE_4_4_HARDWARE_TESTING.md) for acceptance. General GPU surface sharing, arbitrary graph reordering and a universal plugin ABI are outside the current libmpv interface.
