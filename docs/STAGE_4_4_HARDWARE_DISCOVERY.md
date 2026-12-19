# Stage 4.4 hardware discovery

Open **Settings → Video → HDR evidence** for the current signal and **Advanced → Hardware** for adapter details. Rescan Hardware forces a new inventory. No hardware report or media goes to a server. Downloads require explicit action.

## What the scanner can establish

| Question | Evidence and boundaries |
|---|---|
| CPU and power | Local processor registry model/vendor, package topology via GetLogicalProcessorInformation, logical processors, x64 instruction detection, AC line status. The calibration measures one workload. Core count cannot predict available throughput. |
| Which GPU | DXGI enumeration records vendor/device IDs, description, LUID, dedicated/shared memory, software and remote flags. DXCore adds driver version and integrated/detachable flags where supported. Current local segment budgets and player usage are sampled separately. |
| Decode and rendering | Temporary D3D11 devices probe feature level and decoder profiles/formats at representative sizes. Positive configuration counts are candidates. The D3D12 probe checks device creation support at feature level 11_0. Actual decoder, surface and renderer evidence come from the playing session. |
| Compute | The system Vulkan loader must support 1.1. Match PhysicalDeviceIDProperties only with a valid device LUID. CUDA driver initialization and cuDeviceGetLuid associate an ordinal with the same adapter. No CUDA workload is submitted. Presence of NvOFAPICreateInstanceCuda indicates an API entry point. A session and successful synthesis still need testing. |
| Display | Current physical bounds, preferred target mode when exposed, refresh numerator/denominator, connector, DPI, rotation, display adapter, bits/channel, DXGI signal, chromaticities, SDR white and luminance where reported. Preferred mode is a proxy for native resolution. Fixed refresh and tearing support cannot establish panel VRR. |
| Hybrid | Match the display separately from mpv's D3D11 LUID or unique PCI identity. Renderer preference applies on restart. The decoder may run elsewhere. A CUDA ordinal does not identify a Vulkan device. |

## Refresh and privacy

`apps/desktop/src/discovery.rs` coalesces notifications for 250 ms on its worker. Startup, forced rescan and component changes run the full probe. Device events and a 60-second inventory interval check identity and driver before retaining expensive probe results. Display topology and budgets refresh independently. A missing driver version limits change detection, so a forced rescan bypasses reuse. Windows moves use the existing monitor overlap and tie handling. Stale or ambiguous displays lose overrides until identified.

The WebView2 local record `openplayer.machine.v44` contains a versioned hardware/display signature, engine capabilities and opt-ins, playback version, GPU preference, power state, limitations and, after a successful calibration, the verified CPU graph and timing. A mismatch discards the previous measurement. The schema revision must advance with incompatible planner changes. The local record only informs recommendations. The native engine rechecks capabilities on every launch. No executable path or external model is authorized by this cache.

Unknown or unavailable fields remain inconclusive. There is no continuous CPU headroom, VRR, per-engine GPU utilization or independent decoding-adapter telemetry. See [HDR investigation](STAGE_4_4_HDR_INVESTIGATION.md) and [tests](STAGE_4_4_HARDWARE_TESTING.md).
