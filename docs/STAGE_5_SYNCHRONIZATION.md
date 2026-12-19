# Synchronization and timing

The room clock uses monotonic milliseconds since each session began. Wall time is used only for invite expiry. With guest send and receive times G0 and G3, and host receipt and reply times H1 and H2, estimate

- RTT = (G3 − G0) − (H2 − H1)
- Host offset = ((H1 − G0) + (H2 − G3)) / 2
- Estimated downstream transit = max(0, G3 + offset − H2)

Recompute each exchange. Use a 1/8 moving update for RTT and absolute deviation, 1/4 for offset on typical samples and 0.03 for unusually slow ones. Reset after large discontinuities and on rejoin. Unequal upstream and downstream delay biases this estimate. The reported delivery estimate excludes input queueing, decode, presentation and display latency.

The host timestamps mpv’s media position and publishes intended speed and state. A guest projects a playing anchor by elapsed host time multiplied by intended rate. Pause and end anchors remain fixed. Explicit seek and replay increment the seek serial. Chapter changes and relative jumps use the existing absolute seek path. The serialized protocol has no forward/backward relative operation that could apply twice.

| Absolute measured drift | Guest response |
|---|---|
| Under 80 ms | Return to intended speed |
| 80 to under 250 ms | Correct by ±1.5% |
| 250 through 750 ms | Correct by ±5%, holding the stronger band down to 200 ms |
| Above 750 ms | Exact seek, with 1.5 s cooldown for automatic repeats |

A fresh join, explicit jump or pause can align above 65 ms. While seeking or buffering, suppress repeated seeks and rate trims. Never write volume or audio-device properties. Use normal mpv pitch correction and bound speed to the player’s 0.25–4× range. At a rate limit one correction direction may be constrained. End of file pauses the timeline. A host resume from EOF starts at zero.

A sustained unready or buffering interval is 1.2 s. Wait mode holds a new play request immediately if an admitted participant is unready. An explicit pause replaces the prior resume intent. The room can also continue or leave the pause decision to the host.

The strict match combines room-keyed full-file BLAKE3, duration within 100 ms and nominal FPS within 0.01. Identical bytes bind embedded subtitle content. Opt-in following requires the matching embedded ID, sanitized language and room-keyed title, plus the file match. Delay is relative to the media timeline. No subtitle text or external file is synchronized. These controls do not provide speech alignment or subtitle search.
