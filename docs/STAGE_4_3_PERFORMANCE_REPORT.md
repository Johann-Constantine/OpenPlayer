# Stage 4.3 performance report

## Offline A/B measurement

Run `python scripts/benchmark-motion.py --repeats 5` with FFmpeg on PATH. These are medians on the Linux cloud CPU using FFmpeg 7.1.5 (Debian), one filter thread, alternating trial order, 1 s of synthetic `testsrc2` at 24 fps, no audio and null output. All graphs emitted the same 45 frames including startup and end effects. The benchmark times the filter workload using FFmpeg's own benchmark clock. It excludes presentation, D3D11 transfers, audio, HUD, subtitle composition and user media.

| Source | MCI at 48 fps | Working size | Wall s | CPU s | Output frames/s | Peak RSS KiB |
|---|---|---|---:|---:|---:|---:|
| 320×180 | 4.2 default | 320×180 | 0.247 | 0.249 | 182.186 | 50,048 |
| 320×180 | 4.3 balanced | 320×180 | 0.208 | 0.211 | 216.346 | 50,048 |
| 640×360 | 4.2 default | 640×360 | 1.113 | 1.122 | 40.431 | 105,728 |
| 640×360 | 4.3 balanced | 640×360 | 0.962 | 0.969 | 46.778 | 105,728 |
| 640×360 | 4.3 Auto size | 480×270 | 0.494 | 0.504 | 91.093 | 76,800 |

At equal resolution the HEXBS search and OBMC path increased throughput by **18.7%** and **15.7%** respectively over the Stage 4.2 default search. At 360p this still falls short of 48 fps. Scaling first gave **2.25×** the old throughput and about 27% lower peak process RSS on this workload. It reduces spatial detail in the entire filtered image. The manual height cap and more expensive EPZS/AOBMC/VSBMC mode remain available. Different content, duration, process contention and builds can change the result substantially.

## Output checks

- `python scripts/check-motion.py` measured midpoint luma MAE **0.554** against the known translated image versus **6.044** for averaging. Repeated frames, scene cuts and fractional timing passed the synthetic checks. This result covers one motion pattern.
- Live 24 fps playback with audio in host libmpv and the pinned Windows DLL under Wine reached estimated post-filter rates of 48 and 59.94006 fps. A live switch back to 48 with a 160×90 working image passed. Sampled absolute A/V error was below 1 ms at the measurement points. These are timestamp samples with test outputs. They cannot establish audible sync, generated frame count or presentation jitter on a laptop.
- mpv smooths up to 100 filter durations. Changing from 59.94 to 48 produced stale mixed readings during settling. Recovery now allows at least 100 output intervals or three seconds for this counter while checking drift, drops and progress independently.
- [Settings evidence](STAGE_4_3_SETTINGS_AUDIT.md) covers rendered comparisons. The [technology audit](STAGE_4_3_TECHNOLOGY_AUDIT.md) explains why the bundled DLL cannot safely enable native display-rate Motion.

## Windows collection

From the checkout in Windows PowerShell, with an existing build closed, start a short opt-in run.

```powershell
$env:OPENPLAYER_BENCHMARK = '1'
.\Start-OpenPlayer.cmd
```

In a second shell during steady playback run the following. Select the intended process if several players are open.

```powershell
Get-Process -Name openplayer
.\scripts\Measure-Playback.ps1 -ProcessId (Get-Process -Name openplayer | Select-Object -First 1).Id -Seconds 15
```

Clear `Remove-Item Env:OPENPLAYER_BENCHMARK` in the launching shell after closing. The opt-in trace under `%TEMP%\OpenPlayer-<pid>-<time>.csv` records open, seek and effects requests and up to 1,200 video samples. A 32-entry nonblocking queue can omit samples under load. No filenames or logs are collected. Preserve the CSV before cleanup. Compare within a generation and settings ticket, exclude pauses, seeks and buffering from steady intervals, and difference cumulative drops. Use first video sample, first stable non-seeking progress and first evidenced Active sample to bound startup, seek recovery and activation respectively. Allow for polling delay. An unconfirmed vendor activation has no measured active latency.

The script writes `OpenPlayer-counters-*.csv` with elapsed time, cumulative CPU percentage of machine capacity, working set, process dedicated GPU memory summed across devices and observed nonzero Windows engine counters. Keep engine instances separate. Blank or absent counters mean unknown. The player trace's local device budget usage is a different measure. Use the same sampling interval and process scope for each application. Child renderers may require their own collection.

Optionally pass `-PresentCsv .\video.csv` with an existing [PresentMon](https://github.com/GameTechDev/PresentMon) 1.x export for the same process and one steady video swap chain, excluding the WebView. Include ProcessID, SwapChainAddress, MsBetweenPresents and Dropped where available. The script computes 1000 / mean positive interval, nearest-rank p50/p95/p99 ms and reported drops. Presents can include repeats. Verify displayed intervals and unique motion with a synchronized capture. Actual input-to-photon latency needs external measurement. Queue depth, decode latency, optical-flow utilization and temperatures can be unavailable through mpv. Use GPUView/ETW or vendor counters only where independently observable.

## Pending results

Windows 11, the PowerShell counter collector, PresentMon import, physical GPU output, thermals, end-to-end latency, native optional plugins and matched player comparisons remain **unmeasured**. The [hardware protocol](STAGE_4_3_HARDWARE_TESTING.md) specifies the seven content groups, controls, safety limits and reporting format. No estimates above substitute for those measurements.
