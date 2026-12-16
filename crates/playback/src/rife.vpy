# Fixed mpv streaming graph. user_data contains five bounded integers from Rust.
import vapoursynth as vs

core = vs.core
n, d, target_n, target_d, cut = map(int, user_data.split("_") if isinstance(user_data, str) else user_data.split(b"_"))
clip = core.std.AssumeFPS(video_in, fpsnum=n, fpsden=d)
if clip.format.id not in (vs.YUV420P8, vs.YUV420P10):
    raise ValueError("Planar 4:2:0 required")
marked = core.misc.SCDetect(clip, threshold=cut / 100.0)
rgb = core.resize.Bicubic(marked, format=vs.RGBS, matrix_in_s="709", range_in_s="limited", range_s="full")
frames = core.rife.RIFE(rgb, model=23, fps_num=target_n, fps_den=target_d, gpu_thread=1, sc=True)
out = core.resize.Bicubic(frames, format=clip.format.id, matrix_s="709", range_in_s="full", range_s="limited", dither_type="ordered")
core.std.AssumeFPS(out, fpsnum=target_n, fpsden=target_d).set_output()
