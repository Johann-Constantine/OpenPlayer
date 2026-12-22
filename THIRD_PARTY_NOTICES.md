# OpenPlayer · third-party software

OpenPlayer original code © 2026 Johann-Constantine, MIT. Individual components retain their own licenses. The MIT grant alone does not cover this package. No warranty. You may replace the separate libmpv DLL and rebuild the application or shaders. The generated THIRD_PARTY_NOTICES.txt includes license texts, source shader files and dependency inventories.

* Source and build instructions https://github.com/Johann-Constantine/OpenPlayer (see docs/RELEASE_ENGINEERING.md and the exact release revision below).
* libmpv v0.42.0-269-gafd386480, © mpv/MPlayer/mplayer2 contributors, GPL-2.0-or-later. Windows x64 development package from https://github.com/shinchiro/mpv-winbuild-cmake/releases/tag/20261210 . Recipe https://github.com/shinchiro/mpv-winbuild-cmake/tree/75033c1e5b207aee88d0c44a5839331ba64dfb5d . Upstream build https://github.com/shinchiro/mpv-winbuild-cmake/actions/runs/48435676886 . Sources https://github.com/mpv-player/mpv/tree/afd386480c , https://github.com/FFmpeg/FFmpeg/tree/a08586ab6 , https://code.videolan.org/videolan/libplacebo (7.414). FFmpeg built with GPL and version 3 support. Treat the combined playback distribution as GPLv3 subject to all additional component terms.
* The separate Windows FFmpeg command-line utility comes from the same 20261210 release, ffmpeg-x86_64-git-a08586ab6.7z, GPL with version 3 support. The package verifies the archive and executable. The source materials include the mpv and FFmpeg snapshots and the winbuild recipe. The upstream recipe does not pin every dependency, including libplacebo. Do not redistribute this private evaluation bundle until the remaining corresponding source and component terms have been verified.
* Local tools use Wasmi and the Rust Model Context Protocol SDK. See resolved licenses below. The sample WebAssembly packages are authored here. No third-party plugin marketplace, external fonts, proprietary runtime, accounts or model weights are bundled.
* Before conveying copies, secure and provide equivalent access to complete corresponding source including the exact transitive codec revisions, patches, configuration, build scripts and applicable notices. Upstream links and moving build inputs alone do not establish compliance. Review codec patent and other local requirements. This private engineering build has no independent redistribution clearance.
* GLSL terms appear with the sources below. Anime4K (MIT), adaptive-sharpen (BSD), FSRCNNX and KrigBilateral (LGPL-3.0-or-later), OpenPlayer Smart Enhance (MIT).
* Vulkan loader and headers 1.4.321, Khronos contributors, Apache-2.0 and permissive notices including MIT cJSON. https://github.com/KhronosGroup/Vulkan-Loader/tree/v1.4.321 and https://github.com/KhronosGroup/Vulkan-Headers/tree/v1.4.321 . This is a source build, not a graphics driver.
* Microsoft.Web.WebView2 1.0.3800.47 SDK loader, Microsoft Corporation. Only the redistributable x64 loader is included. Evergreen Runtime is separately installed by Microsoft or the user. https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47
* Tauri v2 (MIT or Apache-2.0), React (MIT), Lucide (ISC and MIT), iroh and Rust dependencies as listed below. Rust standard library https://github.com/rust-lang/rust/blob/1.100.1/COPYRIGHT . NSIS installer, Nullsoft and contributors https://nsis.sourceforge.io/License . No NVIDIA binaries or third-party experimental converters are supplied.

## Included shader sources

The [shader inventory](crates/playback/shaders/README.md) lists original URLs, file hashes, attribution and versions.

- Anime4K v4.0.1 by bloc97 and contributors, MIT. Include the [license](crates/playback/shaders/Anime4K-LICENSE) and source headers.
- FSRCNNX 1.1 by igv and KrigBilateral by Shiandow via igv, LGPL-3.0-or-later per shader headers. Retain [GPLv3](crates/playback/shaders/GPL-3), [LGPLv3](crates/playback/shaders/LGPL-3), the corresponding shader source and the ability to modify, rebuild and debug replacements. Sources reside in [shaders](crates/playback/shaders).
- Adaptive sharpen by bacondither via igv, BSD two-clause. Retain the source copyright, conditions and disclaimer in redistributed binaries and documentation. OpenPlayer substitutes a bounded curve height in the working copy.
- Smart Enhance is OpenPlayer code. No MX Player shader, application asset or bundled model is used.

## Application and runtime dependencies

- [Cargo.lock](Cargo.lock) and [package-lock.json](apps/desktop/ui/package-lock.json) identify Rust and frontend packages and versions. Tauri and its Rust plugins use MIT or Apache-2.0 terms, React and Tailwind CSS use MIT, Lucide includes ISC and inherited icon notices. Preserve package notices for the actual resolved build, including transitive dependencies. Microsoft WebView2, Windows and graphics drivers are separate platform components.
- OpenPlayer loads [libmpv](https://github.com/mpv-player/mpv) through its client API. The Windows launcher can provision a checksum-pinned [shinchiro development build](https://github.com/shinchiro/mpv-winbuild-cmake/releases/tag/20261210). The tested build identifies mpv afd386480 and libplacebo 7.414. [FFmpeg](https://ffmpeg.org/legal.html) and [libplacebo](https://github.com/haasn/libplacebo) run inside the media runtime. The filter graph calls existing filters including minterpolate. The distribution terms of a binary depend on build flags, codecs and linked libraries.
- Treat the full Windows build as GPL-covered unless a specific configuration has been audited. Review [mpv licensing](https://github.com/mpv-player/mpv/blob/master/Copyright), the archived build recipe, included component notices and the obligations for any combined distribution before packaging. Supply corresponding source, patches, build instructions and license texts as required. A separate download alone does not resolve combined-work licensing. No Windows DLL is added to this repository by Stage 4.3.
- The launcher may temporarily obtain [7-Zip](https://www.7-zip.org/license.txt) for extraction. The upstream terms include LGPL and restrictions on unRAR code. No extractor is embedded here.

## Optional local integrations

The original [OpenPlayer graph](crates/playback/src/motion.vpy) calls installed APIs. Neither plugins nor model weights are redistributed in this change.

| Project | Use and terms to review |
|---|---|
| [VapourSynth](https://github.com/vapoursynth/vapoursynth) | API 4 scripting bridge, LGPL-2.1 family. Check Python, zimg and each installed plugin separately. |
| [VapourSynth MVTools](https://github.com/dubhater/vapoursynth-mvtools/tree/ed90ee9) | GPL-2.0 family, motion analysis and FlowFPS. |
| [open-svpflow](https://github.com/Z1xus/open-svpflow/tree/badc0de43f58be9468edc98631fef612edfbab27) | Apache-2.0, SmoothFps_NVOF. CUDA, NVIDIA driver and SDK components have separate terms. |
| [VapourSynth RIFE NCNN Vulkan](https://github.com/styler00dollar/VapourSynth-RIFE-ncnn-Vulkan/tree/c3ec6aabc07c8fa37a4f58d7fed9e2ad1fc1b13f) | MIT plugin. Verify NCNN, Vulkan, model provenance and permitted weight uses independently. |
| AMD AMF, Intel VSR, NVIDIA RTX Video | Invoked through compatible mpv filters and local drivers. No redistribution of SDKs, runtime DLLs, keys or vendor models. |
| [PresentMon](https://github.com/GameTechDev/PresentMon) | Optional external CSV input for Windows measurements. No collector binaries shipped. |

The [technology audit](docs/STAGE_4_3_TECHNOLOGY_AUDIT.md) records reference-only projects. Their code has not been copied into OpenPlayer. Reassess licensing before linking or shipping any additional runtime.

## Stage 4.4 dependencies and external tools

- [ash 0.38](https://github.com/ash-rs/ash) provides Vulkan bindings under MIT or Apache-2.0. Retain the chosen license and notices. The system Vulkan loader and vendor drivers stay on the user's system.
- The optional [zhongfly Windows build](https://github.com/zhongfly/mpv-winbuild/releases/tag/2026-12-18-af46702b05) of libmpv includes linked media dependencies. Treat it as GPL-covered. Audit exact sources, build scripts, license material and distribution obligations before shipping any binary package.
- The optional [open-svpflow VS4 plugin](https://github.com/Z1xus/open-svpflow/releases/tag/nightly-20261216-badc0de43f58) is Apache-2.0. Preserve upstream LICENSE, CRATES and applicable dependency notices in any redistribution. Component downloads are from upstream on user action. Neither payload is committed.
- [2600th Video Player](https://github.com/2600th/dlss5-video-player) is a separately selected external command. Its application license does not relicense proprietary runtimes, community modifications, ReShade, RenoDX or NVIDIA components. No such runtime is supplied. [Merserk Visual Enhancer](https://github.com/Merserk/dlss5-visual-enhancer) was reviewed for interoperability only. Its source license restricts redistribution. See [research](docs/STAGE_4_4_DLSS5_RESEARCH.md).

## Stage 4.5 portable host

The opt-in installer downloads Windows x64 packages from upstream. No executable or model is included in this checkout. The following notices supplement the existing optional libmpv and open-svpflow entries.

- [CPython 3.12.10](https://www.nuget.org/packages/python/3.12.10) uses the PSF license and bundled third-party terms. See `tools/LICENSE.txt`.
- [VapourSynth R82](https://github.com/vapoursynth/vapoursynth/releases/tag/R82) declares LGPL-2.1-or-later. See `vapoursynth-82.dist-info/licenses/COPYING.LESSER`.
- [VapourSynth MVTools 29](https://pypi.org/project/vapoursynth-mvtools/29/) declares GPL-2.0. See `vapoursynth_mvtools-29.dist-info/licenses/LICENSE` and [upstream source](https://github.com/dubhater/vapoursynth-mvtools). Review GPL and linked-library obligations before distributing integrated binaries.
- OpenPlayer's local analysis is independently written. FFmpeg, OpenCV, libplacebo and CAMBI were method references. No new runtime dependency on OpenCV or VMAF is introduced.

## Stage 4.6 diagnostics and tests

OpenPlayer uses the existing libmpv client API for inspection and reads the shared WASAPI session through mpv. No separate media parser, Redistributable or image-quality model is bundled. The optional [Microsoft Visual C++ Redistributable](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist) is obtained directly from Microsoft under its own terms.

Local verification scripts can use separately installed [FFmpeg](https://ffmpeg.org/legal.html), [NumPy](https://numpy.org/doc/stable/license.html) (BSD-3-Clause) and [PyAudioWPatch](https://github.com/s0d3s/PyAudioWPatch) (MIT, with [PortAudio](https://www.portaudio.com/license.html) and applicable binary notices). They are optional development and diagnostic tools. They are not linked or distributed with the app. MediaInfoLib and the quality models discussed in the Stage 4.6 notes were evaluated as alternatives only.

## Stage 5 Watch Together

The MIT application uses the following crates. See [Cargo.lock](Cargo.lock) for exact resolved versions, transitive dependencies and checksums. Retain upstream copyright notices and license files when distributing binaries.

- [iroh](https://github.com/n0-computer/iroh) and the iroh transport stack, MIT or Apache-2.0. Uses the ring TLS feature. See [ring license and third-party notices](https://github.com/briansmith/ring/blob/main/LICENSE).
- [Tokio and tokio-util](https://github.com/tokio-rs/tokio), MIT.
- [BLAKE3](https://github.com/BLAKE3-team/BLAKE3), CC0-1.0 or Apache-2.0 or Apache-2.0 with LLVM exception.
- [getrandom](https://github.com/rust-random/getrandom), MIT or Apache-2.0.
- [base64](https://github.com/marshallpierce/rust-base64), MIT or Apache-2.0. [qrcode](https://github.com/kennytm/qrcode-rust), MIT or Apache-2.0.
- [Serde](https://serde.rs/) and [serde_json](https://github.com/serde-rs/json), MIT or Apache-2.0.

The [technology audit](docs/STAGE_5_TECHNOLOGY_AUDIT.md) identifies reference projects. Their application code and assets are not bundled.
