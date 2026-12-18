"""Create a tiny synthetic SDR fixture or check mpv's 640x360 window captures."""
from argparse import ArgumentParser
from pathlib import Path
from subprocess import run, PIPE

# Flat swatches and narrow dark lines. These are synthetic test colors.
COLORS = ["111117", "383645", "dda64a", "c45653", "926b95", "e7af9d", "888888", "f3f3ee"]


def fixture(path):
    graph = ["color=black:s=320x180:r=24:d=8"]
    for i, rgb in enumerate(COLORS):
        x = 40 * i
        graph.append(f"drawbox={x}:0:40:180:color=0x{rgb}:t=fill")
        graph.append(f"drawbox={x+18}:88:2:52:color=0x151515:t=fill")
    run(["ffmpeg", "-v", "error", "-nostdin", "-n", "-f", "lavfi", "-i", ",".join(graph),
         "-c:v", "libx264", "-crf", "10", "-pix_fmt", "yuv420p", str(path)], check=True)


def decode(path):
    pixels = run(["ffmpeg", "-v", "error", "-nostdin", "-i", str(path), "-f", "rawvideo",
                  "-pix_fmt", "rgb24", "pipe:1"], check=True, stdout=PIPE).stdout
    assert len(pixels) == 640 * 360 * 3

    return pixels


def audit(directory):
    """Check one-at-a-time uniform changes against a common, pixel-identical control."""
    reference = decode(directory / "smart-original.png")
    default = decode(directory / "smart-enhanced.png")
    assert reference != default
    for name in ("intensity", "detail", "threshold", "radius", "texture", "edges", "dark",
                 "saturation", "contrast", "luminance", "shadows", "highlights"):
        assert decode(directory / f"level-{name}-original.png") == reference, name
        result = decode(directory / f"level-{name}-enhanced.png")
        changed = sum(a != b for a, b in zip(default, result))
        assert changed and result != reference, name
        print(name, changed, "changed RGB samples vs Smart defaults")


def samples(path):
    pixels = decode(path)

    def rgb(x, y):
        offset = (y * 640 + x) * 3
        return pixels[offset:offset + 3]

    def luma(p):
        return sum(c * w for c, w in zip(p, (0.2126, 0.7152, 0.0722)))

    result = []
    for i in range(8):
        x = i * 80 + 38
        patch = [rgb(x + dx, 80 + dy) for dx in range(-8, 8) for dy in range(-8, 8)]
        y = sum(map(luma, patch)) / len(patch)
        spread = sum(max(p) - min(p) for p in patch) / len(patch)
        line = [pos for pos in range(x-12, x+12) if luma(rgb(pos, 215)) < (y + 21) / 2]
        result.append((y, spread, line))
    return result


def check(directory):
    before, after = [samples(directory / f"smart-{name}.png") for name in ("original", "enhanced")]
    for i, (a, b) in enumerate(zip(before, after)):
        print(COLORS[i], f"luma {a[0]:.1f} -> {b[0]:.1f}, RGB range {a[1]:.1f} -> {b[1]:.1f}")
        if i in (0, 7):
            assert abs(a[0] - b[0]) <= 3
        if i in (2, 3, 4):
            assert b[1] > a[1] + 3
        if i >= 2:
            assert a[2] and a[2] == b[2], (i, a[2], b[2])
    assert after[1][0] < before[1][0] - 3


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--fixture", type=Path)
    group.add_argument("--check", type=Path)
    group.add_argument("--audit", type=Path)
    args = parser.parse_args()
    if args.fixture:
        fixture(args.fixture)
    elif args.audit:
        audit(args.audit)
    else:
        check(args.check)
