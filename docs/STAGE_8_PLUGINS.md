# Stage 8 · Local WebAssembly tools

Right-click → **Extensions & MCP** → **Plugins**. Review an included example or choose a local JSON file. Check the fingerprint against a trusted source. Install disabled, review the requested input, choose Allow once or Allow for session, then Run now. Results appear as text in the player. The subtitle tool estimates a shift by comparing playback with the original cue timestamp entered in milliseconds. Positive means display later. It never edits media or subtitles.

Importing another version with the same ID replaces the installed copy after review. Roll back restores the previous version. Reimport a clean copy to repair a damaged entry. Both operations revoke the old grant and require another approval. Uninstall removes both versions. Search filters installed tools by name, publisher and category. The local catalog stores up to 16 entries in WebView profile storage. A damaged catalog entry is skipped on load. Opening the drawer validates saved code without executing it. No plugin runs at startup. `OPENPLAYER_SAFE_MODE=1` also denies Run now.

## Trust boundary

`Owner selection → bounded JSON → SHA-256 and ABI checks → user approval → typed numeric snapshot → fresh Wasmi instance → integer display`

* [Schema](../examples/extensions/manifest.schema.json) and three example packages are in `examples/extensions`. Validate again with OpenPlayer. The Rust parser enforces byte lengths, allowed label characters, a three-part u16 version and exact API version. The 24 KiB outer limit includes metadata. The base64 module is capped at 16,384 characters. There is no archive extraction.
* A module SHA-256 verifies bytes. The grant key covers all normalized manifest fields including the executable, permissions and publisher text. These hashes detect changes. They do not verify a publisher. Every imported package is unsigned. Trust only reviewed sources.
* Wasmi 2.0.6 interprets WebAssembly with validation, fuel, bounded recursion and stack. This avoids a JIT dependency. It supplies no WASI or host imports. Files, processes, secrets, clipboard, native libraries, network, arbitrary UI and direct player mutation are unavailable. No generated HTML is rendered. Each category permits one numeric tuple. Plugins never receive titles, paths, subtitle text or room data.
* One execution worker at a time. Each invocation has 50,000 fuel units, a 64 KiB memory ceiling, one memory, one instance, no tables and a 32-call recursion bound. The UI waits at most 500 ms for a worker. A timeout discards its result, and fuel limits any remaining execution. A trap or timeout revokes access. The worker cannot retain mutable state in the host. The interpreter runs inside the player process. There is no interactive cancellation of an already submitted single numeric calculation.
* Native Motion runtimes and embedded shaders retain separate verification and execution paths. No public catalog, trusted publisher signing service, online subtitle providers, direct DSP, arbitrary shaders, automatic actions or privileged guest code are exposed by this initial ABI.

## SDK 1

Export `run(i32,i32,i32) -> i32`. Return a whole number in the declared unit. Suffixes are display-only. Times are rounded to milliseconds.

| Category | First | Second | Third | Example |
| --- | --- | --- | --- | --- |
| timeline | position ms | duration ms | speed × 1000 | [remaining minutes](../examples/extensions/timeline.wat) |
| video_info | width px | height px | fps × 1000, zero if unknown | [frame area](../examples/extensions/video_info.wat) |
| subtitle_timing | position ms | reference cue ms | current primary delay ms | [offset](../examples/extensions/subtitle_timing.wat) |

To build a local example use [WABT](https://github.com/WebAssembly/wabt) `wat2wasm` (tested with 1.0.39). From the project root run these PowerShell commands. Use your own package ID and publisher for distribution.

```powershell
wat2wasm examples/extensions/timeline.wat -o "$env:TEMP\openplayer-test.wasm"
$package = Get-Content examples/extensions/timeline.json -Raw | ConvertFrom-Json
$package.id = 'example.time'
$package.publisher = 'Local example'
$package.module = [Convert]::ToBase64String([IO.File]::ReadAllBytes("$env:TEMP\openplayer-test.wasm"))
$package.sha256 = (Get-FileHash "$env:TEMP\openplayer-test.wasm" -Algorithm SHA256).Hash.ToLowerInvariant()
[IO.File]::WriteAllText("$env:TEMP\openplayer-test.json", ($package | ConvertTo-Json))
```

The modules and manifests are original MIT examples. Import the JSON and test while a local movie is open. For debugging run `cargo test --locked -p openplayer --test extensions` and inspect **Activity**. Tests cover real example output, denied access after a manifest change, tampering, oversized packages, fuel exhaustion, traps, memory limits, forbidden imports and recovery. The Chromium drawer test uses simulated IPC. Full WebView2 interaction still needs Windows verification.
