# Beta 1 acceptance record

See [release report](BETA_1_RELEASE_REPORT.md) for the exact revision, hashes and evidence. The following Windows tests remain open. Use a clean, fully patched Windows 11 x64 VM first, then two physical machines. Record the Windows build, WebView2 runtime, GPU, driver, security product and artifact hash. Never include personal paths, room codes or private video in bug reports.

## Native checks to complete

- [ ] Verify the SHA-256 of both packages against a separately obtained manifest. Scan the final installer, downloaded archive, extracted portable directory and installed directory with Microsoft Defender. Record engine, definition version, date, result and any threat ID. Keep all protections enabled.
- [ ] Use a standard account with spaces and Turkish characters, no development tools, no mpv/FFmpeg, no extra codec packs and no project environment settings. Run downloaded setup from Explorer. Check product metadata, scaling, Cancel, both shortcut choices, optional launch, Start and desktop links, taskbar and Installed Apps.
- [ ] Test with current Evergreen and no internet. There should be no setup downloads. On a separate image missing Evergreen, confirm the Microsoft page, Retry and Cancel. Test a stale registration and broken runtime. Never remove a shared runtime from a working computer for this test.
- [ ] Launch from a different directory, from Open With, and after choosing the default handler yourself. Verify the previous default is unchanged without explicit selection. Drag in multiple clips. Exercise long paths where supported and quoted Unicode paths. Repeat on Windows 10 x64 with DXCore if available.
- [ ] Verify offline H.264 MP4, HEVC Main10, MKV with multiple audio tracks, ASS/SRT, seeks, replay, pause and restart. Confirm visible frames, audible audio, subtitle timing and pitch. Inspect live adapter selection, D3D11VA and software fallback, HDR/SDR, monitor movement, hardware protection and overlays. Expect no optional downloads. Confirm automatic GPU and decoder, recommended enhancements, motion off, no active room or benchmark.
- [ ] Customize GPU, theme, subtitles, shortcuts and an enhancement. Close and restart. Install over the existing build, check settings and managed components, then test with a real older build when available. Try running-player, low-disk, locked-file and interrupted upgrades. Never test power interruption on the only copy of a profile.
- [ ] Uninstall with and without preference cleanup. Check shortcuts, HKCU handler, Installed Apps, media and component preservation. Reinstall. Extract and run the portable folder in a non-ASCII path. Confirm the documented shared profile behavior.

## Two-person Watch Together

1. Use different home networks. Start both players with local playback first. Confirm no room until Create or Join. Deny network permission on a test account and verify offline playback continues. Restore only the normal user-approved policy.
2. Host a private room with approval enabled. Inspect QR generation and try the text invitation. Reject one request, approve another. Try an expired invitation, then regenerate. Verify a renamed identical file succeeds and a different cut fails.
3. Confirm each participant sees the same room and verified media. Record Direct or Relay. Test standard mode, direct-only on reachable peers and a naturally relay-dependent route. Do not change firewall settings to force relay.
4. Play for 30 minutes. Alternate pause, resume, seek, speed, buffering and end-of-file. Test Host only and Everyone permissions. Change volume, enhancement profile, audio and local subtitles independently. Opt into subtitle following and opt back out. Record drift, stalls and correction times.
5. Interrupt and restore one network connection. Verify recovery and current timeline. Leave, rejoin, then close the room as host. Check that old invitations no longer work, local playback continues and the application exits cleanly.

## Detection handling

Stop on a warning, record exact text and hash, isolate the affected artifact and compare supply-chain data. Distinguish reputation warnings from a detection. Use [Microsoft Security Intelligence submissions](https://www.microsoft.com/en-us/wdsi/filesubmission) as a software developer only after owner approval for the specific sample. Do not submit private binaries to public scanners, restore quarantined items, create exclusions or weaken security controls.
