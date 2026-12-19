# Stage 4.6 Windows 11 x64 verification

These are pending physical checks for the i9-11900H, Intel graphics, RTX 3060 Laptop, 16 GB and internal display. Update from the [delivery report](STAGE_4_6_IMPLEMENTATION_REPORT.md). Test one setting at a time on AC power with a comfortable output level. Leave heavy stacked enhancement and experimental conversion off.

## Reproduce first

1. Start with Original, Motion off and the usual Windows playback device. Note player version, active decoder, display rate, renderer adapter and Windows Volume Mixer values. Turn on **Settings → Advanced → Audio & subtitles → Local audio trace**.
2. Play an affected file without touching volume. Record the time of a fluctuation. Repeat on a second file. Compare requested volume, mpv volume, session level, track, device policy, channels, rates, A/V offset, warning and reconfiguration counters. Copy the trace before shutdown.
3. On the same clip compare pause/resume, fullscreen transitions, changing profile, Smart Enhance on/off, Recommend and reopening another file. Try Motion separately only after normal playback is clean. Change the default device once if available, then restore it. Record the transition and any dropout. Do not assume a change of endpoint means a gain write.
4. Use wheel and keys from 50 to 80, drag rapidly, mute twice, reopen the player and compare the saved level. Check boosted limits with a very quiet signal only. Seek while paused, during a network stall, across chapters, near EOF, with changed speed and during file replacement. Verify stable target, decoded landing and smooth progress after restart.
5. Test Ctrl+I, right click, statistics and Settings on MP4, MKV, AVI and WebM. Check multiple tracks and SDR/PQ. Compare reported stream rate with `ffprobe -v error -show_format -show_streams -of json .\clip.mkv`. Compare the two clipboard reports in a local editor.

## Optional WASAPI meter

The script reads the default Windows **system mix**, which includes other applications. It does not use the microphone, save audio or send samples. Close other audio sources. Do not run during calls or sensitive playback. It prints only UTC time, level and warnings. Loopback can precede hardware or vendor DSP. First use the player trace alone.

With Python 3.12 x64 and FFmpeg on PATH, the following PowerShell 5.1 commands create an isolated test environment and a quiet 90-second reference video. Run from the repository root.

```powershell
$lab = Join-Path $env:TEMP ('OpenPlayer46-' + [guid]::NewGuid())
py -3.12 -m venv $lab
$python = Join-Path $lab 'Scripts\python.exe'
& $python -m pip install PyAudioWPatch==0.2.12.9
$clip = Join-Path $lab 'steady.mp4'
ffmpeg -nostdin -v error -f lavfi -i 'testsrc2=s=320x180:r=24:d=90' -f lavfi -i 'sine=frequency=440:sample_rate=48000:duration=90' -ac 2 -c:v libx264 -preset veryfast -c:a aac -b:a 192k $clip
Write-Output $clip
```

Open that clip, start quietly, keep volume fixed and run the command below in the same terminal. Compare steady sections over several seconds. Pause intentionally to mark a reference gap. Repeat a short run during the problem. Stop early with Ctrl+C. A persistent change in dBFS on a steady tone is evidence to correlate with the trace. Small codec, resampling and window differences are expected. Silence or no readings can mean an inactive endpoint.

```powershell
& $python .\scripts\measure-loopback.py --measure-system-mix --seconds 60
```

## Optional controlled PCM regression

These checks require the Windows Rust build environment, FFmpeg with the test encoders and the Python environment above. Use a fresh fixture directory. The launcher can provision the pinned mpv library. Close the player. Specify the active tested DLL if using a different installation.

```powershell
& $python -m pip install numpy
$env:OPENPLAYER_FIXTURES = Join-Path $lab 'fixtures'
$env:OPENPLAYER_MPV_DLL = [Environment]::GetEnvironmentVariable('OPENPLAYER_MPV_DLL','User')
if (-not $env:OPENPLAYER_MPV_DLL) { $env:OPENPLAYER_MPV_DLL = (Resolve-Path '.\target\release\mpv-2.dll').Path }
& $python .\scripts\check-media.py generate $env:OPENPLAYER_FIXTURES
cargo +stable-x86_64-pc-windows-msvc test --locked -p openplayer-playback measure_output -- --ignored --nocapture
if ($LASTEXITCODE) { throw 'PCM playback test failed' }
& $python .\scripts\check-media.py check $env:OPENPLAYER_FIXTURES
```

## Components and Motion

- In a clean account, start with **Manage optional components**. Check missing dependencies, cancel a download, retry the pinned playback update and restart. Install or verify the host, restart and try MVTools on the small SDR clip. Check 24 → 48 fps, working and filtered dimensions, CPU, drops and drift. Check the last stage and code on failure. See [repair](STAGE_4_6_DEPENDENCY_REPAIR.md).
- Check the NVIDIA driver and optical-flow capability before installing the optional plugin. Restart and explicitly test it alone. Record registration, initialization and measured output separately. A failed probe should preserve ordinary playback. Do not test AMD AMF on this laptop.
- Select Automatic Motion on the internal panel. Record requested rate, real engine, compute device, presentation rate, sizes, sync, pass time and drops. A high-refresh panel can legitimately have no eligible automatic route. Verify that Auto never selects CPU. Stop on pressure. Check B bypass, disable Motion, then verify that Auto Enhance alone leaves Motion off.
- Record power state, input dimensions/cadence, player version, driver, time and test step. Review copied text for privacy. Preserve the original installation until the verified replacement runs.
