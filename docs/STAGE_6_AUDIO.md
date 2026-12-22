# Audio routing, presets and local measurement

## Listening

Open **Subtitles & audio → Audio**. The default follows the system device and uses the existing mpv gain and volume controls. Choose an enumerated endpoint or System default. Refresh after plugging in a device. A rejected device write requests automatic routing. Asynchronous device failures and physical Bluetooth reconnection need additional verification. Channel choices request automatic safe negotiation, stereo downmix, 5.1 or 7.1. Check the reported output layout and sample rate because the device may negotiate something different. Adjust audio delay in milliseconds to compensate for the output path.

Use **Apply sound** to audition a preset. **Bypass all** removes the studio processing chain and leaves user volume, speed, routing and delay alone. It does not erase a saved startup preset. In **Startup preferences**, Apply & save stores the selected sound and caption settings locally. Forget removes startup restoration. No analysis is scheduled at launch and no filter is written from polling.

## Signal path

- Original with normalization off uses an empty filter chain. Selections translate to fixed FFmpeg filters in libmpv. No user filter strings or shell commands are accepted.
- Five parametric bands at 80, 250, 1000, 3000 and 8000 Hz use Q=1. Custom gain is bounded to ±9 dB. Dialogue clarity reduces low frequencies and adds presence. Voice boost adds compression. Night reduces bass and treble and compresses peaks. Both compressors use a 15 ms attack and 350 ms release. Music, Cinema, Headphones and Bass use EQ alone. These operate across channels without attempting speech separation. Dedicated center-channel processing remains open.
- Active non-normalized presets end with a limiter at 0.86 amplitude, 5 ms attack, 100 ms release and automatic makeup disabled. Normalization uses dynamic [FFmpeg loudnorm](https://ffmpeg.org/ffmpeg-filters.html#loudnorm) instead. The default target is −23 LUFS, adjustable from −30 to −14, with −1.5 dBTP true peak target and 11 LU range. Output after normalization is resampled to 48 kHz. This filter adds lookahead and can increase startup and seek latency. Exact end-to-end latency depends on hardware and is not measured here.
- The limiter and normalization precede player gain. Volume boost, downmixing or endpoint processing can raise the final level. Leave volume at or below 100% for comparisons. Dynamic normalization cannot guarantee exact integrated loudness on every track or fragment.
- **Measure audio** runs [FFmpeg ebur128](https://ffmpeg.org/ffmpeg-filters.html#ebur128-1) on up to four hours of the selected original local audio. The report shows integrated loudness, maximum short-term loudness and true peak. It excludes player effects, gain and the sound device. Analysis runs separately from playback and can be canceled.

## Validation

The local Linux libmpv test used null audio/video outputs with an H.264/AAC fixture and bilingual external captions. It verified independently selected secondary captions, secondary delay, primary delay and time scale, six speeds from 0.5× to 2× with pitch correction enabled, stereo layout request, Voice and loudnorm graph installation and removal. To repeat, set `OPENPLAYER_MPV_DLL` and `OPENPLAYER_TEST_MEDIA` and run `cargo test -p openplayer-playback native_audio_studio -- --ignored`. The FFmpeg fixture check in [local captions](STAGE_6_SUBTITLES.md) measured −21.8 LUFS integrated and short-term maximum, −16.5 dBTP true peak.

An independent synthetic check of the default normalization graph yielded **−23.0 LUFS integrated, −19.3 dBTP true peak** on this steady tone.

```sh
ffmpeg -hide_banner -nostats -f lavfi -i "sine=frequency=440:duration=12:sample_rate=48000" -af "loudnorm=I=-23:TP=-1.5:LRA=11:linear=false,aresample=48000,ebur128=peak=true" -f null -
```

Keep physical Windows 11 checks open. Route a channel-identification clip to real stereo, 5.1 and 7.1 outputs, switch the system default, disconnect headphones, reconnect Bluetooth, seek across speech and transients, switch speed and measure recorded PCM against bypass. Check audible pitch, intelligibility, pumping, A/V offset, clipping and post-seek latency. Repeat EBU measurements on varied speech and high-crest-factor material against −23 ±1 LUFS and a −1 dBTP ceiling. The tone test alone does not establish those results.
