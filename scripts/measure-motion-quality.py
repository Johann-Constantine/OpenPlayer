"""Short spatial audit on synthetic 24 Hz video. Needs FFmpeg and NumPy."""
import argparse
import subprocess
import time
import numpy as np

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--height", type=int, choices=[720, 1080], default=720)
H = parser.parse_args().height
W = H * 16 // 9
source = f"testsrc2=s={W}x{H}:rate=24:duration=0.5"


def render(chain):
    start = time.perf_counter()
    raw = subprocess.check_output([
        "ffmpeg", "-nostdin", "-loglevel", "error", "-filter_threads", "1",
        "-f", "lavfi", "-i", source, "-vf", chain + ",format=yuv420p,extractplanes=y",
        "-fps_mode", "passthrough", "-f", "rawvideo", "-",
    ])
    frames = np.frombuffer(raw, dtype=np.uint8).reshape(-1, H, W)
    return frames.astype(np.float32), len(frames) / (time.perf_counter() - start)


def blocks(x):
    return x.reshape(-1, H // 8, 8, W // 8, 8).transpose(0, 1, 3, 2, 4).reshape(-1, 64)


def ssim(x, y):
    x, y = blocks(x), blocks(y)
    a, b = x.mean(1), y.mean(1)
    cov = ((x - a[:, None]) * (y - b[:, None])).mean(1)
    return np.mean((2*a*b+6.5025)*(2*cov+58.5225) /
                   ((a*a+b*b+6.5025)*(x.var(1)+y.var(1)+58.5225)))


def edge(x):
    return np.abs(np.diff(x, axis=2)).mean()


ref, _ = render("null")
for height in (180, 270, H):
    graph = "minterpolate=fps=48:mi_mode=mci:scd=fdiff:scd_threshold=10:me=hexbs:mc_mode=obmc"
    if height != H:
        graph = f"scale={height*16//9}:{height}:flags=fast_bilinear,{graph},scale={W}:{H}:flags=spline"
    video, rate = render(graph)
    original = video[::2]
    expected = ref[:len(original)]
    mse = np.mean((original-expected)**2)
    psnr = 10*np.log10(255**2/mse) if mse else np.inf
    same = np.count_nonzero(np.all(video[1:] == video[:-1], axis=(1, 2)))
    print(f"{height}p {len(original)} originals, PSNR {psnr:.2f}, SSIM {ssim(original,expected):.5f}, "
          f"gradient {edge(original)/edge(expected):.3f}, texture {blocks(original).std(1).mean()/blocks(expected).std(1).mean():.3f}, "
          f"{same}/{len(video)-1} duplicates, {rate:.2f} output fps")
    if height == H:
        assert len(original) >= 8 and mse == 0
