# OpenPlayer 0.1.0 Beta 1 · engineering report

**Decision** — Private owner evaluation build produced. Hold external distribution pending the source compliance check and native acceptance. The installer and portable application are unsigned. No Windows Defender, SmartScreen, certificate reputation or native Windows verdict is available. No sample was submitted to a third-party scanner.

## Provenance and delivery

The verified [package revision](https://github.com/Johann-Constantine/OpenPlayer/commit/0109fe2bdc17fa843f248076660d85484a5639c0) is `0109fe2bdc17fa843f248076660d85484a5639c0`, based on Stage 5 `3669049eab5a5c027c7127b44da926add87188d0`. This report follows packaging. No Stage 6 work. No public release, invitation or recipient transfer.

Download the installer or ZIP using the private file links in the owner's original task. The delivery folder there is `/workspace/shared/downloads/OpenPlayer-Beta-1/`. These files do not live in Git. Subsequent builds write `target/beta/out/`. Use the installer for everyday testing. The ZIP must be fully extracted. The manifest covers the other six files. The following table includes the manifest's own digest.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| INSTALL-EN.txt | 1,361 | `592edd199b9b51a92232f5970611a236fa365cc340cf7129bdf34b302de986e6` |
| INSTALL-TR.txt | 1,763 | `bc6d8a952344138110888407af07330b74f4aac5a0357df98f39e55cd447dffb` |
| OpenPlayer-Beta-1-Portable-x64.zip | 59,632,151 | `eaef5b135b8464c0186ddeb95d7e5b751b761681f0717afb854e060a283c337a` |
| OpenPlayer-Beta-1-Setup-x64.exe | 59,730,466 | `8a21d74c7c4be083daa7a2086f2afc5db6d39b7db1d67aba9b60af17fcecc0a0` |
| RELEASE_NOTES.md | 1,182 | `bc4e240404a83c23a28f23e2bc35c48565a56e46928f5651355cb4a23031a2d0` |
| SHA256SUMS.txt | 534 | `b8d6e33a954f68f480a8fa90c1092d0b2b58c734fa0490784a991b36826cbfb6` |
| THIRD_PARTY_NOTICES.txt | 3,533,486 | `aeeca941c4dc24f2b2c40e7bf9fb8d1c5e99ab2f7520ac3d124f622072b17ecd` |

## Included and excluded software

* The installed and portable payloads each contain exactly eight files. OpenPlayer is an optimized x64 GUI executable with the local React interface, Rust scanning and watch engine, app icon, media information and shader resources. Installer adds uninstall.exe. The other four nonbinary files are both guides, release notes and notices.
* libmpv-2.dll is mpv v0.42.0-269-gafd386480 from shinchiro's 20261210 development archive, with FFmpeg and libplacebo integrated. Vulkan loader 1.4.321.0 satisfies a hard DLL import even for D3D11. Microsoft WebView2Loader.dll is the verified x64 SDK 1.0.3800.47 loader. Supported Windows system DLLs and Evergreen WebView2 are prerequisites. No standalone VC++ redistributable appears in this build's import graph.
* The main archive and DLL hashes, SDK hashes and Khronos source pins are enforced by [package.py](../scripts/release/package.py). Its PE checks reject unexpected imports and incorrect machine or product metadata. The release executable contains the built asset name and no development server URL or cloud checkout path. The setup script uses a flat manifest and stages upgrades separately. It makes no changes to firewall or antivirus policy and does not take default associations.
* No mpv executable, extra codec installer, Python host, development toolchain, credentials, APKs, private media, optional Motion packages, research archives, converter or NVIDIA runtime is in the allowlist. Watch Together needs no extra engine. The launcher and developer runtime override remain separate.
* The app retains the existing automatic startup scan, hardware policy and local preferences. Distribution disables benchmark logging and external rendering. Existing preferences prevail on upgrade. No version migration was required. Manual updates only.
* The project code is MIT. The selected playback runtime is GPL covered. The notices include shader sources and licenses, dependency notices and primary source/build links. Complete corresponding source for the entire upstream codec build was not established. Obtain the exact source bundle and provide equivalent access or rebuild with a fully archived dependency set before onward distribution. Review additional terms in [third-party notices](../THIRD_PARTY_NOTICES.md).

## Evidence from the cloud build

Linux cross-build with Rust 1.100.1 Windows GNU x64, Node 24.22.3, Tauri CLI 2.13.1, NSIS 3.11 amd64-unicode and Wine64/Xvfb. No physical Windows machine was attached. Wine needed its own system zlib support, which is not an OpenPlayer DLL. The output uses ordinary NSIS compression and standard ZIP.

| Check | Actual result |
| --- | --- |
| Rust workspace | 65 Linux tests passed and 5 ignored in the default run. Windows-target distribution Clippy with warnings denied passed. Rust formatting passed. |
| Frontend | TypeScript, Vite distribution build and all 52 Chromium tests passed. Browser tests use simulated Tauri IPC. Two cover Watch Together. |
| Release process | The manual workflow passed actionlint 1.7.9. No hosted Windows run or signing credentials were used. Package and ZIP contents and hashes checked. |
| Setup | Inspected the branded welcome page under Wine. Silent installation with missing WebView2 returned 2. A simulated Evergreen registry entry allowed installer testing without a real WebView. Both optional shortcuts, Installed Apps and quoted Open With command were checked. Installed files matched staging byte for byte. |
| Upgrade and removal | Same-version repair, uninstall, reinstall without optional shortcuts and second uninstall passed. A preference sentinel and unrelated Unicode-named media sentinel survived. A separate simulated Local AppData under a path containing Turkish characters and spaces passed install and removal. A synthetic higher build blocked downgrade. Full Windows user creation and a real cross-version upgrade remain open. |
| Direct startup | Launching the installed and extracted executable from unrelated working directories showed the native missing-WebView2 dialog. The full WebView2 UI was not run. |
| Playback | Win64 test harnesses loaded each exact package DLL. MP4 and MKV H.264/AAC fixtures with Unicode names, HEVC Main10 PQ metadata, seeking, pause, speed, volume and generated external SRT selection passed. The extracted portable path contained Turkish letters and a space. Win32 D3D11 child-window, topology scan, scaler change and screenshot smoke passed in Wine with one virtual adapter and display, software decode and no usable physical sound output. |
| Watch Together | All eight Windows watch tests passed in Wine. They covered QR and invitation generation, expiration and replay handling, three real local QUIC peers, a separate room, approval, mismatched media, cancellation, reconnect, authority, caption consent, closure and simulated drift. Two real local mpv clients exercised seek, 1.25× speed, playback, pause and independent volume. Installed DLL pause positions were 3.208 and 3.125 s. Portable DLL positions were 3.125 and 3.167 s. These are local snapshots, not WAN guarantees. |
| Security | Both packages and all contents unscanned by Defender. No detection result exists. The Microsoft SDK loader is vendor-supplied. OpenPlayer, setup and uninstall have no trusted project signature. No independent malware clearance. |

## Outstanding verification and next builds

Complete the [Windows acceptance record](BETA_1_TESTING.md), including shortcuts launched through Explorer, WebView provisioning, offline native playback, audible output, independent enhancements, audio and subtitle preferences on two actual computers, Windows Firewall prompts, standard-mode relay, disconnect and reconnect, physical HDR and GPU decoding. Verify opt-in profile cleanup, locked-file handling and preservation through actual upgrades. See [known issues](BETA_1_KNOWN_ISSUES.md).

For future beta builds follow [the exact PowerShell commands and version sequence](RELEASE_ENGINEERING.md) or dispatch **Windows private beta** against the reviewed revision. Set up an authorized identity only per [code signing](CODE_SIGNING.md). Retain the tested SHA, artifact hashes and native scan and acceptance evidence together. Public release requires a separate decision.
