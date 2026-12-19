# HDR on a streaming-only display

The owner reports that Windows 11 lists **HDR video streaming supported and enabled** and **HDR games, apps and more unsupported** on the laptop's internal display. For this panel the expected OpenPlayer result is SDR output with HDR movie tone mapping. Native PQ and RTX Video HDR are unavailable on that output. This evidence applies only to that panel. Samsung TV testing remains deferred.

## Evidence in the app

Use **Video → HDR evidence**. The streaming choice starts Unknown. Confirm what Windows reports for the selected screen. Store the answer locally only for a stable display key. Clear or update that answer after a preference change. It is labeled as user evidence and never changes the renderer policy. Desktop HDR uses DisplayConfig capability, user preference and active mode plus separate DXGI signal information. Legacy Advanced Color or wide gamut alone can be inconclusive. Display-specific measurements may be unavailable.

The pre-existing Windows policy requires appropriate active application HDR to request PQ. On the reported internal panel, the renderer maps HDR input to BT.709/sRGB. Source PQ/HLG tags, configured output, driver response and actual panel output are distinct. No system HDR switch or calibration profile is modified.

## Documented paths reviewed

- Microsoft’s [Advanced Color guide](https://github.com/MicrosoftDocs/win32/blob/docs/desktop-src/direct3darticles/high-dynamic-range.md) covers HDR video with MediaPlayerElement, the composition and display calibration pipeline, DXGI detection and swap-chain color spaces. [AdvancedColorInfo](https://github.com/MicrosoftDocs/winrt-api/blob/docs/windows.graphics.display/advancedcolorinfo.md) concerns current state and capabilities. Neither describes a per-screen streaming-preference flag granting an ordinary libmpv swap chain PQ output.
- [Windows MediaPlayer](https://github.com/MicrosoftDocs/winrt-api/blob/docs/windows.media.playback/mediaplayer.md) offers a Windows playback path for local media through MediaSource. A separate presentation experiment would need to verify file and codec support, the OS video policy, calibrated output and actual highlights on this panel. No documented handoff was found for the existing gpu-next output to inherit that treatment.
- [Media Foundation Video Processor MFT](https://github.com/MicrosoftDocs/win32/blob/docs/desktop-src/medfound/video-processor-mft.md) handles conversion, scaling and tone mapping. The [D3D11 HDR metadata interface](https://github.com/MicrosoftDocs/sdk-api/blob/docs/sdk-api-src/content/d3d11_4/nf-d3d11_4-id3d11videocontext2-videoprocessorsetoutputhdrmetadata.md) lets a driver optimize processing. Neither establishes panel eligibility or a way to force video-only HDR. Windows video calibration is OS-managed. A calibrated SDR image is still SDR.
- Consequently the existing libmpv path remains the single local playback pipeline. No unverified Windows video-specific HDR mode is advertised.
