# Capture and export

**Ctrl+S** retains quick PNG capture. Use **Ctrl+K** for clips, **Ctrl+Shift+G** for GIFs, or the **Frame** tab for saved stills. Mark In and Out, adjust by nominal frames or seconds, check the loop and output estimate, then choose a local destination. With variable frame rate use the timestamps to confirm the cut. A clipboard option copies the saved file as Windows CF_HDROP. Keep it on disk while pasting. Applications requiring raw pixel clipboard data may not accept it.

| Mode | Behavior |
| --- | --- |
| Accurate | Re-encode the interval. Use this for a close cut or text burn-in. |
| Fast copy | Retain streams without re-encoding. Keyframe boundaries can extend the clip. MKV can retain a selected embedded subtitle. |
| Small or custom | Check the chosen codec, resolution, bitrate, rate and audio track. A hardware encoder requires a compatible driver and device. |
| GIF | Palette processing, optional repeat, crop, size and frame rate. At most 30 seconds, 960 px and 25 fps. No audio. |
| Frame | mpv capture modes for source, subtitles and window, or FFmpeg SDR conversion for flagged BT.2020 PQ/HLG. No WebView controls in the image. |

The encoder reads the local original. It does not record the user's desktop or reproduce all playback effects, secondary captions, audio DSP or external fonts. Subtitle burn-in converts a selected text track to staged ASS and accounts for the playback delay. Preview complex typesetting, VFR and HDR carefully. Native GPU encoders and HDR appearance need physical checks.

The Rust job uses typed values, a verified executable, argument arrays, local input restrictions, free-space estimation, one export at a time and a same-directory staging folder. Re-encoded media is decoded to verify the output before finalization. Replacing existing output needs confirmation and a final metadata check. Temporary files are removed on normal completion, cancellation and handled errors. Do not export into folders writable by untrusted users. Forced process termination or concurrent directory changes require inspection. Normal playback is independent of the encoding position.

Run `cargo test -p openplayer real_export -- --ignored --nocapture` with full FFmpeg and FFprobe on PATH. The harness synthesizes a bilingual 12-second source, encodes all four paths, checks stream and duration evidence, exercises two synthetic HDR still graphs and cancels an active job. FFprobe is required by this test only. The player uses its bundled FFmpeg. See [tests and limitations](BETA_2_TESTING.md).
