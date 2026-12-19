# Portable plugin maintenance during Stage 5

The owner accepted Stage 4.6 audio stability, volume, timeline, hardware detection, Auto Enhance, media information, upscaling and HDR classification. Plugin installation remains unresolved. Physical Motion verification is pending.

The reported **Python 3.12.10 · VapourSynth R82 · MVTools 29 failed** message identifies the isolated Python validation process. It occurs after download, extraction and staged tree validation. It does not establish whether Python started, the binding loaded, MVTools produced a frame or the optional NVIDIA registration succeeded. A working mpv bridge alone cannot establish any of those. The collapsed details prevent a definitive root-cause finding.

## Repair and diagnostics

- The old DLL directory cookie expired immediately after binding import. The updated probe holds it throughout core initialization, delayed filter loads, vector analysis, frame retrieval and optional registration. The verified module directory is located relative to the actual interpreter. This addresses a possible Windows loader discrepancy.
- Python uses isolated, no-bytecode, UTF-8 mode. Reports distinguish stdlib/ctypes, DLL directory, runtime import versus load errors, binding, core discovery, explicit verified plugin loading, vector analysis and frame request. An uncaught exception emits its class and available Win32 error number separately, even when the traceback contains private paths.
- The component panel reopens on failure. Technical information expands automatically, including single-line errors. **Copy installation report** includes the component, loaded player, bridge and GPU Motion controls, stage and permitted evidence. Copying removes lines with path, URL, control, token and other sensitive delimiters. Review before sharing. Nothing is uploaded.
- Archive, wheel, plugin and tree hashes, reparse-point checks, process deadlines, verified cache reuse, rollback and activation markers are unchanged. A failed child does not mark the host enabled. Motion stays manual.

## Windows retest

Close other instances. Launch the new build. In Settings → Video → Manage optional components, select Install or Verify & repair for VapourSynth + MVTools first. If it fails, save the copied report, including the last OP line and exit code. Verify the trusted Microsoft x64 runtime only if the evidence points to a dependency. Windows error 126 can also refer to a transitive dependency. Check quarantine history, write permissions and file locks without disabling security protections. See the [repair procedure](STAGE_4_6_DEPENDENCY_REPAIR.md).

On success restart and recheck the host before installing the optional optical flow component. Record component states before and after restart and repeat after cancellation. Do not use sustained interpolation workloads on the owner’s laptop. Wine tests with the pinned binaries cover real tiny FlowFPS output, missing-plugin rejection, injected import failures, registration and a separate libmpv VS probe. Native Windows security software, loader policy, hardware acceleration, smoothness and thermal behavior require separate evidence.
