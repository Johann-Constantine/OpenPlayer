# Full neural processing and lighting separation

**Decision.** Independent lighting and color extraction is blocked by the available interfaces. An external, offline full-frame converter has a usable command interface. OpenPlayer implements an exclusive experimental adapter for that interface. No neural execution, model authentication, official NVIDIA support or real-time performance is claimed.

## Provenance and independent checks

Both supplied source ZIPs were readable. Git archive commit IDs matched upstream HEAD at review and the earlier [source review](stage-4-2-research.md).

| Archive | Git revision | SHA-256 of upload |
|---|---|---|
| dlss5-video-player-main.zip | [2600th c6bfdb3](https://github.com/2600th/dlss5-video-player/tree/c6bfdb3b2ecf8003b1d33b51b0da517459fafed0) | `50847bafe8c80bf652e7484a5ce623cf48b92067552dead714af8989f39d24d2` |
| dlss5-visual-enhancer-main.zip | [Merserk 9c8036d](https://github.com/Merserk/dlss5-visual-enhancer/tree/9c8036d37d2c93887cfb9bc9e6740bffaabac389) | `0c2ad7bd2374a0dc21d697cb4f01f40c53a8c93fc6b9ff058eddc7884ee61327` |

Cross-checked [NVIDIA DLSS 310.9.16](https://github.com/NVIDIA/DLSS/tree/9981c6350dc58c0ce21f024fd65e31e851c31689) and [Streamline 2.14.16](https://github.com/NVIDIA-RTX/Streamline/tree/625db07d4bca5abc67d781c42af7e7fb0761f1b6) revisions against the prior audit. Neither reviewed public surface establishes a supported lighting-output contract for this workflow. The supplied implementations and release notices carry more specific evidence than product branding.

## What the code actually does

- **2600th** describes sequential local decode and an isolated NeuralWorker. `src/TemporalGuides.cpp` downsamples BGRA or NV12 luma, compares local patches across frames and rejects weak matches. BuildDepthProxy combines normalized position, motion magnitude, luma gradients and temporal history. These are video-derived guides. They cannot recover true engine depth, material properties, world geometry, lights or shadows.
- `TECHNICAL_OVERVIEW.md` and the worker path describe DLAA at source scale or area reduction with SR restoration at 75%/50%, a persistent NGX feature-18 session and experimental interception through ReShade/RenoDX. Runtime receipts, captured evaluations, dimensions, hashes and timestamps support cache validation. The result is a complete processed image. Playback pairs frames to the audio clock. File export can mux available audio, compatible subtitles and metadata.
- `NeuralSettings` and `ConvertCommandLine.h` expose style, intensity, local tone, structure, color strength, network and passes. No exposed tensor carries independent global illumination, shadow, color, light distribution, environmental lighting or exposure corrections. Zero structure, regional masks or subtracting an RGB result cannot establish that faces, textures and geometry survive unchanged. See [separation criteria](dlss5-lighting-research.md).
- **Merserk** uses `src/processing/native_engines.cpp` and a V11 frame bridge to `neuroframe_engine_neural_rendering.dll`. The host checks the ABI and passes a frame descriptor and render parameters to `dlss5nr_process_frame_v11`. It receives processed frame data with timing. The CUDA and packed routes expose no independent illumination buffer. The external engine, model identity, redistribution restrictions and extra runtime prevent treating this as a reusable open-source shader. No Merserk implementation was copied.
- **Identity and licensing**. The 2600th public core notice lists signed SR and FG components and excludes the NR stack. The experimental notice describes modified unsigned 310.9.16 and 310.8.SF-v2 NR binaries, a proxy and add-on. The project reports the former for RTX 50, the latter for RTX 20–40. These are community claims. The name, NGX interaction and upstream receipts support a neural-rendering path, but they cannot certify the exact weights or establish an official standalone SDK license. No such binaries are bundled or installed here.

## Resource evidence

The project's `docs/BENCHMARK.md` reports an older RTX 5090 1080p cuts-motion baseline at 16.32 end-to-end fps, 32.02 processing fps, 3.27/3.80 ms neural p50/p95 and 1,041 MiB local VRAM. Guide generation and capture each add time. Its newer `docs/measurements/runtime-310916-20261031/REPORT.md` on a 5090 reports network A medians of 3.78 ms at 1080p and 9.63 ms at 4K with 1,100/2,645 MiB peak VRAM. Network B reports 2.42/6.04 ms and 1,034/2,578 MiB. These are upstream measurements on specific samples and builds. They do not set minimum total VRAM or prove real-time end-to-end playback, particularly on a 3060.

## External adapter and safe setup

Only use a complete, authorized, independently trusted installation on suitable **separate lab hardware**. Do not run this workload on the owner's RTX 3060 laptop. No download or runtime patch is provided.

1. Pause playback. Open **Settings → Advanced → Experimental / Debugging**, review compatibility, enable experimental processing and turn on exclusive full processing. Both default off. Automatic profiles never enter this mode.
2. Verify all optional shader, deband, sharpening, vendor enhancement, Smart and Motion stages are absent. Essential presentation, decoding, audio and color management remain. Choose a processing scale. The lower scales use the converter's internal restoration.
3. Choose a local `dlss5-convert.exe` next to `DLSSVideoPlayer.exe` with `neural-runtime/NeuralWorker.exe` present. Choose a local input and a new MKV. Review the native confirmation. No executable path or free-form argument is accepted through IPC. The fixed command uses `<input> --stages nr --passes 1 --processing-scale 100|75|50 --out <new.mkv>`. Checked the v0.30.0 executable's embedded help against `ConvertMain.cpp`, `ConvertCommandLine.h` and `RenderCommandLine.h`. The converter may apply its own saved picture settings.
4. The process runs separately with the user's privileges. This provides crash isolation, **no sandbox**. The budget shown belongs to the player. Worker allocations and termination on app exit are outside OpenPlayer's control. Exit success and a nonempty file are transport checks only. Independently inspect the external logs, runtime provenance, receipts, frames, audio timing and output before drawing conclusions. Open the MKV while exclusive mode remains active. Turn the mode off to restore saved preferences.

The adapter is tested for argument restrictions, isolation and restoration. Real conversion is unverified. A trusted authorized runtime, compatible workstation and independent image measurements are outstanding.
