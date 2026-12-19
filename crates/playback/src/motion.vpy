# Fixed graph for an explicitly trusted local VapourSynth installation.
import vapoursynth as vs

core = vs.core
args = user_data.decode("ascii") if isinstance(user_data, bytes) else user_data
n, d, target_n, target_d, cut, w, h, device, mv, quality = map(int, args.split("_"))
clip = core.std.AssumeFPS(video_in, fpsnum=n, fpsden=d)
if clip.format.id not in (vs.YUV420P8, vs.YUV420P10):
    raise ValueError("Planar 4:2:0 required")
if (clip.width, clip.height) != (w, h):
    clip = core.resize.Bicubic(clip, width=w, height=h)
if mv == 2:
    # Only flow estimation needs 8-bit luma. Keep the original planar depth for synthesis.
    import json
    import hashlib
    import os
    from pathlib import Path
    if os.environ.get("LOCALAPPDATA"):
        managed = Path(os.environ["LOCALAPPDATA"]) / "OpenPlayer/components/flow-badc0de"
        if (managed / "enabled").is_file():
            plugin = managed / "svpflow2_vs.dll"
            if hashlib.sha256(plugin.read_bytes()).hexdigest() != "53d2bd92c3b85547e1ea8aea87d95dd59312b05ef7ae03ad87ba9ad39e90e088":
                raise ValueError("Managed optical flow plugin failed verification")
            if not hasattr(core, "svp2"):
                core.std.LoadPlugin(path=str(plugin))
    if not hasattr(core, "svp2") or not hasattr(core.svp2, "SmoothFps_NVOF"):
        raise ValueError("Missing NVOF plugin. Initialization failed")
    vectors = clip if clip.format.id == vs.YUV420P8 else core.resize.Point(clip, format=vs.YUV420P8)
    options = {
        "rate": {"num": target_n, "den": target_d, "abs": True},
        "algo": 23,
        "scene": {"mode": 0, "blend": False, "limits": {"blocks": cut}},
        "nvof": {"gpuid": device, "q": 2 if quality else 0, "mirror": not quality,
                 "scale": 2 if not quality and w >= 640 and h >= 360 else 1},
    }
    out = core.svp2.SmoothFps_NVOF(clip, json.dumps(options), vec_src=vectors)
elif mv == 1:
    # Keep flow in planar YUV. Mask 1 avoids the extra references of mask 2.
    if not hasattr(core, "mv") or not hasattr(core.mv, "FlowFPS"):
        raise ValueError("Missing MVTools. Initialization failed")
    pyramid = core.mv.Super(clip, pel=2 if quality else 1)
    params = dict(blksize=16 if quality else 32, overlap=4, truemotion=True)
    backward = core.mv.Analyse(pyramid, isb=True, **params)
    forward = core.mv.Analyse(pyramid, isb=False, **params)
    out = core.mv.FlowFPS(clip, pyramid, backward, forward, num=target_n, den=target_d,
                          mask=1, blend=False, thscd1=cut * 40, thscd2=130)
else:
    if not hasattr(core, "misc") or not hasattr(core.misc, "SCDetect"):
        raise ValueError("Missing SCDetect. Initialization failed")
    if not hasattr(core, "rife") or not hasattr(core.rife, "RIFE"):
        raise ValueError("Missing RIFE. Initialization failed")
    marked = core.misc.SCDetect(clip, threshold=cut / 100.0)
    rgb = core.resize.Bicubic(marked, format=vs.RGBS, matrix_in_s="709",
                              range_in_s="limited", range_s="full")
    ordinal = {"gpu_id": device - 1} if device else {}
    frames = core.rife.RIFE(rgb, model=23, fps_num=target_n, fps_den=target_d,
                            gpu_thread=1, sc=True, **ordinal)
    out = core.resize.Bicubic(frames, format=clip.format.id, matrix_s="709",
                              range_in_s="full", range_s="limited", dither_type="ordered")
core.std.AssumeFPS(out, fpsnum=target_n, fpsden=target_d).set_output()
