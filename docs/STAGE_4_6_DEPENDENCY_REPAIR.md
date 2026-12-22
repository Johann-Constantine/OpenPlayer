# Stage 4.6 portable host repair

The owner saw one generic failure. The previous validator discarded child exit status and stderr and mapped every cause to the same message. That defect is confirmed. The original failing operation cannot be recovered from that message.

## Verification sequence

1. **Manage optional components → Verify & repair** checks the full local tree against the pinned digest. A matching tree still has to pass live probes. Missing or changed trees rebuild in a fresh directory. Host archives are reused only after exact size and SHA-256 verification. A download failure leaves earlier verified archives available for retry.
2. Windows system curl uses HTTPS and the distribution manifest. System tar extracts the fixed members, wheel and plugin into the staged interpreter. The fixed `python312._pth` includes Lib, DLLs, Lib/site-packages and the tools directory. The entire tree must match before executing Python. See [manifest and sources](../apps/desktop/src/components/host.rs).
3. Python 3.12.10 runs with `-I -B` in that directory without the inherited extra plugin path. The child checks isolation, pointer size and the Microsoft DLL imports, scopes the DLL search path for the VS binding, imports R82, checks API 4 and discovers MVTools 29. If needed it loads the verified plugin by absolute path. It gets an actual 192×128 FlowFPS frame. Optical Flow adds a separate plugin registration and function check.
4. A fresh player child rechecks the installed tree, preloads the versioned Python DLL and probes the selected libmpv at 320×180 for 48 fps output timing. Verification runs before the enabled marker is committed. A failed replacement restores the previous tools tree. If Windows locks the swap, close other instances and restart. A backup outside the temporary extraction directory survives a failed rollback.
5. Restart to load the verified host in the real player. Existing external VS or RIFE overrides take priority. The native plugin registration check does not prove a CUDA device can synthesize a frame. The optional host and the NVIDIA DLL have separate activation markers. A later NVIDIA failure can leave a verified host installed.

**Technical information** shows the process stage, exit code in decimal and hex, elapsed time and permitted stderr lines. The reader drains continuously and retains the last 4096 bytes. It selects at most six lines of 180 characters each, excluding paths, URLs and common sensitive delimiters. Review before sharing. File errors before process creation have no exit code. Cancellation, deadline, launch failure, package mismatch, bad architecture and post-install restart have different meanings.

| Last observation | Next check |
|---|---|
| HTTPS or extraction | Check connectivity, free space, write access, system tools and quarantine history. Do not disable endpoint protection. |
| Tree mismatch | Retry repair. Check removed files or modified local components. Do not manually mix versions. |
| No Python milestone | Check launch error, x64 image and interpreter dependencies. `0xC0000135` means a required DLL could not load. `0xC000007B` indicates invalid image format. |
| Runtime missing | Use the official signed x64 redistributable below. |
| Binding, MVTools, optical flow or playback verification | Use the last successful milestone, first error, loaded mpv version and restart state. Check for an external VS override before comparing against a clean account. |

PE imports in the pinned host include VCRUNTIME140, VCRUNTIME140_1 and MSVCP140. Their presence in the import table does not establish a missing runtime on the owner's system. The in-app button copies the [Microsoft installer URL](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist). If diagnostics implicate the runtime, run the following in PowerShell 5.1 and follow the Install or Repair wizard.

```powershell
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$file = Join-Path $env:TEMP 'OpenPlayer-vc_redist.x64.exe'
Invoke-WebRequest -UseBasicParsing -Uri 'https://aka.ms/vs/17/release/vc_redist.x64.exe' -OutFile $file
$sig = Get-AuthenticodeSignature -FilePath $file
if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation,') { throw 'Unexpected runtime signature' }
Start-Process -FilePath $file -Wait
```

The app does not silently run a system installer. The cloud tests covered the staged verified binaries, injected errors, cancellation, timeout, partial trees, corrupt cache rejection, swap rollback and live probes. A clean Windows account using real Windows curl, tar, security software and WebView2 is still required.

## Beta 2 follow-up

All five upstream archives still matched both size and SHA-256 during the release audit. Rebuilding Python 3.12.10, the R82 wheel and MVTools 29 produced exactly 1,359 files with tree SHA-256 `c59bebed2540b3f5d3b0d96f0ba6ee497a688b5642fe6725858600a1da19ff9b`. The portable x64 application passed its two isolated child checks under Wine. The interpreter and FlowFPS test passed with the reconstructed files, including the negative missing-plugin, Python error and missing-runtime simulations. Registration of the optional NVIDIA plugin succeeded. Optical-flow generation on actual NVIDIA hardware remains open.

An isolated optional libmpv check failed with LoadLibraryExW when the test executable lacked vulkan-1.dll and the environment had no working system copy. The same caller and DLL passed with the packaged loader beside the caller. Both mpv DLLs and FFmpeg import this library even when presenting via D3D11. Leave the packaged files together. For developer builds the media tools script can reuse a matching private Beta 2 loader when the system copy is absent. Never install a DLL from a search result. If the error instead occurs at Python initialization or plugin registration, use the earlier stage-specific guidance. There is no evidence tying this isolated missing-loader result to the owner's machine.
