# Direct Stream · Original quality

**Experimental.** Use two Beta 2 players. Start with a short, trusted video you may share. The default room still synchronizes independently opened, matching files. For original streaming the host enables **Direct connections only** and **Approve new participants** when creating the room. After verifying a local video, choose **Share current video**. Check the estimated bandwidth, admit the intended participant and have them choose **Watch direct stream**. They do not need a local copy. Do not approve anyone who should not receive the complete file.

```text
Host's verified open handle → bounded byte blocks → encrypted iroh QUIC
                                                        ↓
Guest mpv ← random loopback URL + HTTP ranges ← approved guest
     ↕
Stage 5 playhead, authority, buffering and drift correction
```

## Why this transport

[mpv stream handling](https://mpv.io/manual/stable/#protocols) supports seekable HTTP input. [iroh](https://docs.iroh.com/) already supplies authenticated QUIC connections and reliable streams. Normal sync remains the lowest bandwidth choice. The original path requires no live encoder and preserves source resolution, HDR metadata, audio and embedded tracks. Each guest decodes and processes locally. An incompatible decoder or limited uplink can still make this mode unusable. Neither desktop capture nor an external listener is needed.

Each offer belongs to the current media generation and carries a random ID. The host retains the verified file handle, never accepts a requested filesystem path, and checks the peer, session link, recent presence and host approval before and after each read. There are up to four auxiliary requests per link and at most 1 MiB per block. Seek and read are serialized across duplicated Windows handles. Control packets do not wait on transcoding. A guest accepts locally on 127.0.0.1 with a random 128-bit path, exact Host, single byte range, no Origin and up to six socket tasks. This local URL is private to playback. Treat the host and its media as trusted input. The guest is not independently hashing an entire remote file before playing it.

The bitrate indicator is file bytes × 8 / duration. Factor in protocol overhead, peaks and the number of guests. A 12 Mbps average movie with three viewers needs more than 36 Mbps sustained host upload. Requests are block based. High round-trip time limits throughput. No rate ladder, adaptive remux, shared transcode, hardware encoder negotiation, public media relay, external subtitle transfer or live camera feed is present. Direct-only can fail across NAT. Use ordinary matching-file rooms as fallback. See [networking](STAGE_5_NETWORKING.md).

**Stop sharing**, host file replacement, leaving or losing authorization blocks new reads. Already sent or in-flight data can persist. Rejoin explicitly and select the stream again if disconnected. Admission applies to future members too. The host should close sharing before admitting new users. This is file delivery without copy protection.

## Reproduction and next gates

Run `cargo test --locked -p openplayer-watch`. The direct test uses real loopback QUIC to read a range and revoke it. With OPENPLAYER_MPV_DLL and OPENPLAYER_ROOM_FIXTURE set to a matching runtime and seekable test movie, set OPENPLAYER_ROOM_STREAM=1 and run `cargo test --locked -p openplayer watch_local_players -- --nocapture`. Unset the stream flag to compare local sync. See the [acceptance guide](BETA_2_TESTING.md). Separate networks, congestion, hot joins at large offsets and multiple simultaneous streaming viewers remain physical gates.

For adaptive delivery evaluate FFmpeg remux first, then timestamp-aligned rendition groups with bounded queues and explicit quality changes. Request a hardware encoder only after device and codec probes. Compare frame drops, media clock, memory, power and transport throughput before adding a fallback. Preserve originals whenever bandwidth permits.
