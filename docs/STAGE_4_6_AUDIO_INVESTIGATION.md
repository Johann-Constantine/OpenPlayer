# Stage 4.6 audio investigation

The owner heard repeated changes across files without touching the controls. The HUD race has a concrete explanation. It cannot explain the reported sound by itself. There is no physical capture of the affected endpoint yet.

## Signal path and write audit

| Layer | Evidence and behavior |
|---|---|
| Launch | `Player::initialize` ignores mpv user configuration and initializes 75% with a 100% limit. After applying the user's limit the HUD restores saved volume and an explicit mute once. The polling loop persists confirmed sound state. Opening another file keeps the same player. |
| Runtime gain | The three player volume entry points are startup, direct input and a downward limit clamp. `apply_options` caches the previous limit and languages. Only a changed limit can invoke a clamp. User mute writes a boolean. Changing tracks or language preferences can change the mix. Loading resets track selection and timing offsets. |
| Decoder | ReplayGain and its fallback are explicitly off or zero. AC-3 DRC is explicitly zero. No app normalization, AGC, compressor or dialogue processing runs. This sets a predictable default. It does not prove any of these features caused the original symptom. |
| Synchronization | Pitch correction stays enabled. User speed and delay, output format negotiation, channel rematrixing and resampling remain available. Display Motion requests display-resample and restores prior timing settings when removed. This can change timing and resampling. It does not write volume. |
| Video path | Decoder changes, quality profiles, HDR mapping, shader setup, frame sampling and pressure recovery have no direct player gain writes. A busy renderer can starve audio, cause gaps or force resync. A reconfiguration event can mean format negotiation and is not proof of an endpoint reset. |
| Windows | Shared audio is requested. No forced endpoint, session writes, master volume change or ducking policy change. Under shared WASAPI, mpv's `ao-volume` and `ao-mute` query ISimpleAudioVolume. The device policy `auto` can follow Windows. It does not reveal the physical endpoint name. Other drivers and unavailable readings show Unknown. |

Reviewed [mpv audio gain](https://github.com/mpv-player/mpv/blob/af46702/player/audio.c), [WASAPI controls](https://github.com/mpv-player/mpv/blob/af46702/audio/out/ao_wasapi.c) and [decoder](https://github.com/mpv-player/mpv/blob/af46702/audio/decode/ad_lavc.c). With no mute, zero extra dB and no ReplayGain, amplitude scales as `(volume / 100)³`. 50% means one eighth amplitude. Boost can clip a loud source. Test it only with a low-level fixture.

## Verification

`scripts/check-media.py` makes 14 fixtures in a dedicated test directory. `measure_output` loads the real library and writes stereo WAV through mpv's PCM output. The check decodes input and output through FFmpeg at 48 kHz, comparing each channel's RMS in 100 ms windows. It checks length, excludes the two boundary windows, tolerates 0.12 dB, and requires silence below 0.0001 RMS. This is a relative gain check with a shared decoder family. It is neither a perceptual loudness score nor a Windows speaker measurement.

The test set includes 1 kHz tone, seeded pink noise, two known amplitudes and silence, a speech-like envelope, 5.1 with separate channel frequencies, 44.1/48 kHz and PCM, FLAC, Opus and AAC. The H.264 test pauses, requests analysis, changes the presentation scaler and resumes. Native lifecycle and Motion tests separately check volume, mute, seek, track and file changes, timing and write counts. They do not measure acoustic output during these transitions. See the [measurements](STAGE_4_6_PERFORMANCE_REPORT.md).

## Isolate a real incident

Use **Advanced → Audio & subtitles → Local audio trace**. It samples once a second while enabled, retaining up to 120 changed states with UTC timestamps in RAM. No samples, file names or media titles are captured. Copy before quitting. The log can include a device identifier. A/V offset accompanies changes. Counters are cumulative per player. Underrun warnings are matching log messages, not a hardware glitch counter. Fast changes can escape sampling.

1. Compare requested and confirmed gain, mute, last write source and count. A new unexplained app write merits a reproduction with its timestamp.
2. If player gain holds steady, compare session volume, filter list, format, audio track and reconfigurations. Check Windows Volume Mixer, communications attenuation, endpoint switches, spatial sound and vendor loudness enhancements individually. Keep original settings to restore after each controlled comparison.
3. Correlate drops, underrun warnings and drift with video changes. Repeat with Original, no Motion. Distinguish brief gaps from sustained gain changes.
4. Use the [opt-in loopback procedure](STAGE_4_6_HARDWARE_TESTING.md). Stable player volume does not rule out DSP, downstream gain or dynamics in the source. Changing music or dialogue alone cannot isolate the cause.
