# Stage 4.6 media inspection

Press **Ctrl+I**, right-click → **Media information**, use the button in playback statistics (**I**) or open **Settings → Video**. The summary covers resolution, codec/profile, video rate with provenance, nominal fps, depth, transfer classification, selected audio, size and a compression assessment. **Advanced information** opens ten expandable groups. The timeline remains available beneath the drawer.

## Source choice

The open demuxer already uses FFmpeg for these test formats. [libmpv track and packet properties](https://github.com/mpv-player/mpv/blob/af46702/DOCS/man/input.rst) expose normalized current-stream data, active playback parameters and timestamps. This path takes no file path, starts no second decoder and works with the opened stream. The UI samples optional details at 1 Hz only while requested. Normal analysis refreshes metadata approximately every four seconds and retains the existing bounded visual sampling. Replacement cancels pending visual work, clears rate history and rejects diagnostics for the old generation.

| Alternative | Trade-off |
|---|---|
| [MediaInfoLib](https://github.com/MediaArea/MediaInfoLib) | Broad container and encoder details. BSD-style terms with required notices. Adds another native distribution, file open and parser to maintain. |
| [FFprobe](https://ffmpeg.org/ffprobe.html) | Excellent fixture reference including coded size, packet cadence and codec tags. Binary terms depend on FFmpeg build. Spawning and probing each file duplicates demux work. Used in validation only. |
| [libavformat](https://ffmpeg.org/doxygen/trunk/group__lavf__decoding.html) | Direct access to codec parameters and extradata requires another versioned ABI and input context. The mpv DLL does not promise a public AVFormatContext. |

## Provenance

- File size comes from the stream size property. Overall rate is bytes × 8 / duration, including all streams and overhead. Loaded track count can include external subtitles. Metadata is a bounded allowlist including title, artist, writing and encoder tags and creation time. Raw metadata is never executed.
- Video bitrate prefers reported average demux bitrate and the selected stream's numeric BPS tag. The fallback is mpv's packet-derived `video-bitrate`. The reviewed implementation measures packet bits between keyframes against timestamp distance. Up to 15 advancing observations separated by at least two media seconds form a rolling sample mean. Long GOPs can yield repeated values. This is a sample of playback positions, not an exact file-wide average. No seek or total-minus-audio guess. A missing rate remains unknown. The older host library did not expose the MP4 demux bitrate seen in the updated Windows build.
- Bits/pixel/frame divides the video rate by source width × height × nominal FPS. No substitution of the interpolation target. The filtered FPS is a playback estimate. Differences can reflect VFR, filters or timing errors. They do not establish source VFR, CBR or VBR.
- Demux, decoded, display, fitted and filtered sizes can differ. Display dimensions include pixel aspect. The panel separates rotation, aspect, observed interlacing, pixel format, component depth, inferred subsampling, range, transfer, primaries, matrix, Dolby Vision level/profile, HDR10+ scene information, mastering xy and luminance fields where supplied. Reported PQ alone cannot identify a specific HDR implementation.
- Audio and subtitle rows use cached track data. They include ID, codec, profile, declared language and title, flags, origin, available layout, sample rate, bitrate and ReplayGain track gain/peak. Known codecs are classified conservatively. SDH and descriptive flags are metadata. Track titles can identify commentary. Encoded bit depth cannot safely be inferred from the mixer's float format.
- Some builds omit encoder level, coded padding, rate mode, peak rate, reference frames, mastering values or stream tags. Unknowns remain explicit or omitted. No keyframe index, full-file loudness analysis, container byte parser or inferred peak. Short segments are unreliable substitutes for integrated loudness. The optional system meter reports relative RMS.

**Copy diagnostics** builds an allowlisted technical report excluding file name, location, user tags, track titles and language strings. It retains technical codec, renderer and timing facts. **Copy with metadata** also includes the displayed name and selected embedded text. Review it before sharing. Neither copy sends data anywhere.
