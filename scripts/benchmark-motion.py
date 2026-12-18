"""Bounded offline comparison of OpenPlayer MCI graphs. No player or GPU needed."""
import argparse
import json
import re
import statistics
import subprocess


def measure(source, graph):
    args = ["ffmpeg", "-nostdin", "-hide_banner", "-benchmark", "-filter_threads", "1",
            "-f", "lavfi", "-i", source, "-an", "-vf", graph, "-fps_mode", "passthrough",
            "-f", "null", "-"]
    log = subprocess.run(args, timeout=45, check=True, capture_output=True, text=True).stderr
    cpu, system, wall = map(float, re.search(
        r"utime=([.\d]+)s stime=([.\d]+)s rtime=([.\d]+)s", log).groups())
    frames = int(re.findall(r"frame=\s*(\d+)", log)[-1])
    rss = re.search(r"maxrss=(\d+)KiB", log)
    return dict(frames=frames, wall_s=wall, cpu_s=cpu + system, filter_fps=frames / wall,
                maxrss_kib=int(rss[1]) if rss else None)


def run(repeats):
    base = "minterpolate=fps=48/1:mi_mode=mci:scd=fdiff:scd_threshold=10"
    balanced = base + ":me=hexbs:mc_mode=obmc"
    graphs = {"4.2": base, "4.3_same_size": balanced,
              "4.3_auto": "scale=480:270:flags=fast_bilinear," + balanced}
    records = []
    for size in ("320x180", "640x360"):
        src = f"testsrc2=s={size}:r=24:d=1"
        for i in range(repeats):
            jobs = list(graphs.items())[:2 if size == "320x180" else 3]
            for label, graph in jobs[::-1] if i % 2 else jobs:
                records.append(dict(source=src, variant=label, **measure(src, graph)))
    for size in sorted(set(r["source"] for r in records)):
        for label in graphs:
            group = [r for r in records if r["source"] == size and r["variant"] == label]
            if group:
                assert len({r["frames"] for r in records if r["source"] == size}) == 1
                print(size, label, json.dumps({k: round(statistics.median(r[k] for r in group), 3)
                      for k in ("frames", "wall_s", "cpu_s", "filter_fps", "maxrss_kib")
                      if all(r[k] is not None for r in group)}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repeats", type=int, choices=range(1, 11), default=3)
    print(subprocess.check_output(["ffmpeg", "-version"], text=True).splitlines()[0])
    run(parser.parse_args().repeats)
