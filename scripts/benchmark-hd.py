"""One second per trial. Measures processing throughput, never presentation."""
import argparse
import subprocess
import math
import runpy
import statistics
from pathlib import Path

measure = runpy.run_path(str(Path(__file__).with_name("benchmark-motion.py")))["measure"]

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--fixtures", type=Path, help="Create four short H.264/AAC files for the libmpv test")
fixtures = parser.parse_args().fixtures
if fixtures:
    fixtures.mkdir(parents=True, exist_ok=True)

for height, source, target in [(720,24,48), (720,30,60), (1080,24,48), (1080,24,60),
                                (1080,30,60), (1440,24,48), (2160,24,48)]:
    size = f"{height * 16 // 9}x{height}"
    if fixtures:
        if height <= 1080 and not (source == 24 and target == 60):
            subprocess.run([
                "ffmpeg", "-nostdin", "-n", "-loglevel", "error", "-f", "lavfi", "-i",
                f"testsrc2=s={size}:r={source}:d=4", "-f", "lavfi", "-i", "sine=d=4",
                "-c:v", "libx264", "-preset", "ultrafast", "-threads", "2", "-c:a", "aac",
                str(fixtures / f"{height}-{source}.mp4"),
            ], check=True, timeout=40)
        continue
    cap = 270 * math.sqrt(48 / target)
    w, h = (round(cap * n / 2) * 2 for n in (16/9, 1))
    graph = (f"scale={w}:{h}:flags=fast_bilinear,minterpolate=fps={target}/1:"
             "mi_mode=mci:scd=fdiff:scd_threshold=10:me=hexbs:mc_mode=obmc")
    runs = [measure(f"testsrc2=s={size}:r={source}:d=1", graph) for _ in range(3)]
    assert min(r["frames"] for r in runs) >= target - 6
    print(size, source, target, (w, h), {k: round(statistics.median(r[k] for r in runs), 3)
                                        for k in runs[0] if runs[0][k] is not None}, flush=True)
