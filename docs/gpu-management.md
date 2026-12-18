# GPU Management on Windows 11 x64

Open **Settings → Advanced → Hardware → GPU Management**. Choose Automatic, High performance, Power efficient or a specific local GPU. Preferences are private to OpenPlayer. They take effect on the **next launch**. Saving never recreates the running renderer or alters position, tracks, speed, volume, pause or effects. Relaunch follows ordinary player startup and resume behavior. No migration of a live session is attempted.

* Automatic leaves mpv's adapter unset. The two power choices ask IDXGIFactory6 for the first local hardware adapter in Windows' requested order. Manual entries use PCI vendor/device IDs and description. The native command validates against inventory. The startup path resolves again and passes only the scanned description to mpv. A LUID is local to a boot and is never saved as the preference.
* mpv matches a description prefix. The resolver rejects ambiguous prefixes, missing, remote or software adapters. On missing selection or immediate option failure the app reports fallback to Automatic. Option readback establishes a request only. If device creation fails later, select Automatic and reopen. To recover after a startup problem set `$env:OPENPLAYER_SAFE_MODE = '1'` for the launch. Clear that variable in the same shell after closing.
* Direct D3D11VA and D3D11 video processing share the rendering device. Choosing software decoding is separate under Video output. External RIFE and open-svpflow accept separate Vulkan and CUDA ordinals under Frame Generation. These are unverified requests. Numbering need not match DXGI. AMF and direct decoding use the D3D11 renderer device.

## Reading the evidence

DXGI, DXCore, D3D11 and DisplayConfig supply adapter identity, flags, memory capacities, driver version when available, feature level, tested decode configurations, display attachment and refresh. The discovery worker samples IDXGIAdapter3 local process usage and budget by LUID. These are process allocations and OS budgets, distinct from total dedicated capacity, physical free memory and GPU utilization. A missing per-device measurement falls back to the tightest known local budget. Refresh manually after hot-plug if needed.

The pinned mpv build exposes current VO/context, decoder, pixel formats, sizes and color tags through properties. Embedded playback does not expose an active adapter handle or LUID property. Bounded playback logging accepts D3D11 and libplacebo renderer messages. Match the 64-bit LUID against local DXGI inventory, check PCI IDs when present and accept only a unique PCI match when the LUID is absent. Contradictory, stale, remote and ambiguous evidence cannot confirm a GPU. Device loss clears evidence. Memory use alone never establishes a renderer. Direct decode attribution is labeled inferred. When a late initialization misses logging, identity can still be unknown.

| Symptom | Action |
|---|---|
| Intel owns the panel, NVIDIA renders | Normal hybrid configuration. Test an enlarged SDR clip. |
| NVIDIA installed, Intel renders | Choose NVIDIA explicitly. Relaunch and check Active renderer after starting playback. |
| Identity unavailable | Rescan, reopen a short local clip and check the evidence row. Report unknown rather than guessing. |
| Display is larger but scaling is unavailable | Enlarge the fitted video on both axes. Black bars and window size are excluded. |
| Wrong decoder or format | Check direct D3D11VA, NV12 or P010, SDR metadata and progressive frames. Hardware support varies by codec and driver. |
| Driver accepted, processing unconfirmed | Compare a paused frame with standard scaling. Check the vendor's own activity indicator if available. Extension acceptance alone is insufficient. |

Use **I** during playback or **Advanced → Diagnostics → Copy diagnostics**. The clipboard omits titles, paths, URLs, raw logs, device names, manual preference keys and driver strings. It retains vendor IDs and signal evidence. Driver version can be read locally under Hardware.
