# Windows private release engineering

Beta 2 packages the desktop application with the pinned FFmpeg tool. There is no public release or automatic update feed.

## Repeat on Windows

Prefer a new x64 Windows 11 test account and a clean checkout of the reviewed commit. Install Build Tools for Visual Studio 2022 with Desktop development with C++, Windows SDK, WebView2 Evergreen, rustup, Git, Node 24.22.3, Python 3.12.10 and 7-Zip on PATH. These are build requirements only. Keep the default Cargo target directory. Preserve a clean copy of earlier outputs before each run. Staging `target/beta/app` and `target/beta/out` must start empty.

Run in PowerShell 7.4+ from the root. Set the optional signing environment only as described in [Code signing](CODE_SIGNING.md). Confirm `git rev-parse HEAD` against the reviewed SHA and check `git status --porcelain` is empty before building.

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$target = 'x86_64-pc-windows-msvc'
rustup toolchain install 1.100.1 --profile minimal
rustup override set 1.100.1
cargo fetch --locked --target $target
python -m pip install pefile==2024.8.26 cmake==3.31.6
npm ci --prefix scripts/release
npm ci --prefix apps/desktop/ui
Push-Location apps/desktop/ui
npx --no-install playwright install chromium
npm run test:ui
npm run build:distribution
Pop-Location
$env:TAURI_CONFIG = '{"build":{"devUrl":null,"beforeDevCommand":null}}'
$env:RUSTFLAGS = "--remap-path-prefix=$pwd=OpenPlayer --remap-path-prefix=$HOME=build -C strip=symbols -C target-feature=+crt-static"
cargo test --locked --workspace --features openplayer/distribution --target $target
cargo build --locked --release --target $target -p openplayer --features distribution
python scripts/release/package.py $target
./scripts/release/check-media.ps1 -Target $target
python scripts/release/sources.py
./scripts/release/verify.ps1
```

To check only runtime downloads, licenses, the loader build and PE dependencies, run `python scripts/release/package.py $target --preflight` after the UI build. It uses temporary staging and keeps the pinned downloads for reuse. The manual Windows job performs this check before compiling Rust. A failing packaging check annotates the failing step in the source without copying raw commands or temporary URLs.

The release script prepares the Windows NSIS 3.13 toolchain inside a temporary build directory. [Tauri's Windows archive](https://github.com/tauri-apps/binary-releases/releases/tag/nsis-3.13) contains only x86 target resources. The script uses the matching [Debian nsis-common 3.13 package](https://deb.debian.org/debian/pool/main/n/nsis/) for the Windows amd64 Unicode stubs and plug-ins. It verifies both archives by SHA-256, reads only the matching target files from the pinned Debian archive, points Tauri at that compiler for this process and verifies the architecture of a test installer. The installed player has no dependency on Debian or the NSIS compiler. Keep these versions in sync and recheck source, stubs, plug-in licenses and PE headers on any upgrade.

The verification script `verify.ps1` **installs, upgrades, uninstalls and reinstalls** under the current account. Use a disposable account with WebView2. It refuses an existing installation. Run [native checks](BETA_2_TESTING.md) before sharing. Preserve `target/beta/out`, full commit, build environment and test evidence together. Never publish staging directories, test clips, private logs or credentials.

The [Windows checks workflow](../.github/workflows/windows-checks.yml) runs automatically on application, dependency, extension example and check-workflow changes targeting main, including pull requests. It has read-only permissions and no packaging, signing or upload steps.

In Actions choose **Windows private beta → Run workflow** on the reviewed branch/tag. Check the resolved SHA. Only manual dispatch is enabled. The job uses read-only repository permissions and uploads for seven days only if the repository is private. Anyone with repository read access may be able to download those artifacts. For a public repo use an access-controlled private mirror or the local build above. The workflow never posts releases or messages. The hosted runner, SDK and timestamps can change. Expect functional repeatability, not identical hashes across builds.

## Runtime and audit

* The development launcher and `OPENPLAYER_MPV_DLL` are still available for developer builds. The distribution feature includes Tauri custom protocol, resolves libmpv-2.dll beside the executable even from another working directory, and turns off benchmark traces and external conversion. Vite distribution mode omits external rendering controls. The release executable contains the frontend, icon, scanner, GLSL shader sources, media information and iroh room implementation.
* No development launcher, shell, PATH search for mpv, Python, system FFmpeg dependency, model archive or private files enter the payload. The optional component manager can use separately verified, previously activated components. Failures fall back to the installed runtime. Ordinary playback uses local files. Online streams, manual update checks, downloads and room connections require user action.
* The packager verifies the mpv archive and extracted DLL and the Microsoft NuGet SDK and x64 loader by SHA-256. The build uses a clean, commit-checked Khronos loader and headers. mpv imports vulkan-1.dll even on the D3D11 path. The loader does not install GPU drivers. FFmpeg, libplacebo and codec support live inside this mpv build. The GNU build imports Windows system/UCRT libraries. No standalone VC runtime is required by its import tables. Use static CRT in MSVC builds. New unrecognized imports stop packaging. If later needed, use only the [official supported Microsoft x64 redistributable](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist), verify its signature, detect compatible installations and retest a clean VM before shipping.
* The x64 per-user NSIS template checks the Microsoft machine and user Evergreen registration before copying files. If missing it offers the [Microsoft download](https://developer.microsoft.com/microsoft-edge/webview2/) and Retry. Silent setup exits with 2. A missing or broken runtime also triggers native guidance on launch. No bootstrapper is executed from an arbitrary URL. Windows supplies system APIs including DXCore. The minimum installer build is 19041. Prefer updated Windows 11.
* The template installs twelve allowlisted files plus its own uninstaller under `%LOCALAPPDATA%\Programs\OpenPlayer\app`. It registers an HKCU uninstall entry, creates a Start link and offers a desktop link and Open With registration. It never writes UserChoice. The registration passes a quoted local file path. Silent smoke switches are `/S /DESKTOP /OPENWITH`. Do not run the silent test against a personal installation.
* The portable package can be extracted to a local folder and uses the same profile. Keep all files together in a folder only trusted users can write. User settings live in WebView2 local storage for `org.openplayer.desktop` under LocalAppData and the GPU preference under Roaming AppData. Managed components live under LocalAppData\OpenPlayer. Optional uninstall cleanup targets local storage, GPU preference and common browser caches only. Residual WebView data, optional components and unrecognized files are preserved.
* No new firewall, UAC, Defender, root store or SmartScreen changes. No automatic downloads at launch. The release allowlist, dependency texts and import checks do not constitute malware scanning or legal clearance. Retain corresponding source and review [third-party terms](../THIRD_PARTY_NOTICES.md) before redistribution.

## Future versions and recovery

Use one stable app ID, origin and installation path. Update the Tauri version, installer DISPLAY_VERSION, package basename, test filename, notices, guide and release notes together. Increment the fourth numeric Windows component monotonically. For example `0.1.0-beta.1+1`, `0.2.0-beta.2+2`, `0.2.0-beta.3+3`, `0.2.0-rc.1+4` and `0.2.0+5`. Cargo and npm libraries retain their own internal versions. Beta 2 adds a language with an English fallback and separate studio and extension keys. For incompatible future settings, back up and validate the old data, migrate a copy, preserve unknown fields, validate the new result and commit only on success. Test restoration with both versions.

Close the player before updating. Setup stages files before renaming directories, attempts rollback on a failed switch and can recover the previous folder after interruption. Re-run setup to repair. Inspect unknown leftovers manually. Do not recursively delete the install root. Downgrade detection uses the Installed Apps build value. For a deliberate rollback back up preferences, uninstall keeping settings, and use a verified compatible earlier package. An interrupted update, locked files and disk exhaustion still need native fault testing. The About action checks stable GitHub release metadata on request only. A future updater must verify a separately signed manifest, version and platform, payload hashes and a trusted signer before applying an approved update.

## Cross-build used for the private sample

The Linux build used Windows GNU x64, MinGW, CMake 3.31.6, NSIS 3.11 with amd64-unicode support and the locked Tauri CLI 2.13.1. Use the same frontend, a null development URL in TAURI_CONFIG, path remapping, stripped symbols and the Rust command above with `x86_64-pc-windows-gnu`. The GNU toolchain wrapper suppressed bulk exports on iroh's ancillary cdylib to stay within linker limits. That DLL is never packaged. For the loader use the same checked source pins in package.py. Install the headers to a private prefix and cross-build with CMAKE_SYSTEM_NAME=Windows, the x86_64-w64-mingw32 C/C++/windres tools, CMAKE_BUILD_TYPE=Release, CMAKE_PREFIX_PATH pointing to that prefix, BUILD_TESTS=OFF, USE_MASM=OFF, BUILD_DLL_VERSIONINFO=1.4.321.0 and shared linker flags `-static-libgcc -Wl,--no-insert-timestamp`. Copy the result to target/beta/vulkan-1.dll before running package.py with the GNU target. MSVC builds generate their own loader. Do not use the GNU sample as evidence of MSVC validation.

## Optional MSIX

On Windows with x64 SDK MakeAppx and SignTool installed, configure a trusted code-signing profile as above. Run `./scripts/release/msix.ps1` after package.py and before verify.ps1. A signed workflow dispatch invokes this step. The script checks the signed executable and staging hashes, reads the publisher from its certificate, generates tile assets from the application icon, packages a full-trust x64 desktop application, signs and verifies it, then records the MSIX digest. Keep AppxManifest.xml and the script version gate in step with package.py. Test MSIX installation, WebView2 startup, data redirection, upgrades and removal separately on a clean Windows account. Do not mix install technologies for upgrade testing. Linux has neither this Windows SDK environment nor approved publisher credentials.

## Review archive

After packaging, run `python scripts/release/sources.py` from the tested checkout. The helper collects the release commit, Vulkan trees, exact Rust runtime archives and frontend packages checked against their lockfiles, media base snapshots and recipe metadata. The separate ZIP gets an entry in SHA256SUMS.txt. It must not be treated as a complete GPL source release. Keep the original payload manifest, use a clean source cache after a changed upstream response, and reconcile the binary build configuration with the recipe and all linked components before any onward distribution. This collection step is for the private reviewer, outside the automatic build job.
