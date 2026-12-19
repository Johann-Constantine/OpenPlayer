# Watch Together test procedure

## Reproduce the automated checks

Use a current stable Rust toolchain and Node.js. From the repository root run

```powershell
npm.cmd --prefix apps/desktop/ui ci
npm.cmd --prefix apps/desktop/ui run build
cargo test --locked --workspace
cargo test --locked -p openplayer-watch -- --nocapture
cargo clippy --locked --workspace --all-targets -- -D warnings
Push-Location apps/desktop/ui
npx.cmd playwright install chromium
npm.cmd run test:ui
Pop-Location
```

The QUIC tests run from the crate directory under Cargo. They create actual independent local endpoints. The simulation advances virtual time. It drops control snapshots rather than injecting IP packets into QUIC. The optional adapter test needs a real mpv library and a seekable local video over five seconds. Use the matching paths on the test machine.

```powershell
$env:OPENPLAYER_ROOM_FIXTURE = (Resolve-Path '.\sample.mp4').Path
if (-not $env:OPENPLAYER_MPV_DLL) { throw 'Launch once or set OPENPLAYER_MPV_DLL to the trusted library.' }
cargo test --locked -p openplayer watch_local_players -- --nocapture
Remove-Item Env:OPENPLAYER_ROOM_FIXTURE
```

Look for the two measured paused timestamps. The adapter test skips its media workload without that variable. No physical display timing is inferred from null audio and video outputs.

## Required owner-operated Windows 11 x64 exit check

Keep this gate open until evidence is available. Use three separate PCs, two independent Internet connections and the same revision, local file and mpv version. Use a legally available 35+ minute seekable file with visible frame numbers, chapters and two embedded subtitle languages. Record the actual frame rate. Keep Motion off on the RTX 3060 laptop.

1. Launch locally. Before opening a session, use Resource Monitor to confirm no Watch Together endpoint is active. Check offline sound, mute, seeking, Smart Enhance, display detection and fullscreen. Open and dismiss the drawer. Network behavior should be unchanged.
2. Host on network A. Join from A and B. For a direct run select direct-only when addresses are reachable, or use standard mode and verify both rows actually show Direct. For a relay run use a controlled test network blocking peer UDP while allowing HTTPS relay traffic. Verify Relay in the panel. A failed route or automatic direct upgrade is not a completed relay run. Record all path changes.
3. Verify wrong-copy rejection, cancellation, reselect, admission denial, removal, revoked and expired invites. Start again with all three ready. Verify paused join and late join during playback. Test two simultaneous seeks, host-only denial, individual permissions and request approval. Confirm audio levels, rendering profiles, fullscreen and independent language choices remain local. Toggle embedded subtitle following and delay. Check missing track behavior and external subtitle privacy.
4. Run at least **30 minutes per path**. Use a separate controlled traffic shaper on the test route. For example on a dedicated Linux bridge apply `tc qdisc add dev TEST_EGRESS root netem delay 150ms loss 2%` on the outbound interface toward one test peer, then verify counters with `tc -s qdisc show dev TEST_EGRESS`. Use only an interface with no existing root policy. Restore with `tc qdisc del dev TEST_EGRESS root`. Record direction, baseline and observed RTT, measured loss and retransmissions. Repeat with reverse direction. Exercise play, pause, speed, chapters, buffering policies and file replacement.
5. At minute 15 disconnect a guest for exactly **30 seconds**. Record when a new authenticated session snapshot arrives and when the displayed media is back within tolerance. Repeat with Wi-Fi/Ethernet switching, minimize, sleep/wake, forced guest exit and host exit. Close the host normally as a separate case. Confirm Leave returns to local playback and temporary speed changes stop.
6. Record visible frame numbers against a shared time reference. For separated locations use synchronized recording clocks with measured error substantially below the 150 ms threshold. Compare all three pairwise frame differences in milliseconds at least once per second, and frame-by-frame during recovery. Preserve raw observations including transients. Mark deliberate seeking, disconnect and buffering intervals separately. Do not infer presented skew solely from the estimated drift label.
7. Require **≤150 ms steady-state skew** and **≤3 seconds after successful rejoin**. Record failures, stalls, audible distortion, CPU, RAM, network bytes, drops and any clock uncertainty. Repeat without impairment for comparison. Do not publish invitation codes, IP addresses, local paths or participant identifiers.

| Revision / OS / mpv | Route and shaper | Minutes | Peak pairwise skew | Rejoin to tolerance | Result |
|---|---|---:|---:|---:|---|
| Pending | Direct | — | — | — | Open |
| Pending | Relay | — | — | — | Open |
