"""Small, diskless FFmpeg MCI fixture. Requires ffmpeg on PATH and Python 3."""
import re
import subprocess

W, H = 160, 96
N = W * H


def moving(left):
    # A bright, textured patch translates eight pixels between source frames.
    y = bytearray([16]) * N
    for row in range(24, 72):
        for col in range(48):
            y[row * W + left + col] = 190 + (row * col * 7) % 45
    return bytes(y)


def generate(source, rate):
    args = [
        "ffmpeg", "-nostdin", "-hide_banner", "-f", "rawvideo", "-s", f"{W}x{H}",
        "-pix_fmt", "yuv420p", "-r", "24", "-i", "pipe:0", "-vf",
        f"minterpolate=fps={rate}:mi_mode=mci:scd=fdiff:scd_threshold=10:me=hexbs:mc_mode=obmc,showinfo",
        "-fps_mode", "passthrough", "-f", "rawvideo", "pipe:1",
    ]
    result = subprocess.run(args, input=b"".join(y + bytes([128]) * (N // 2) for y in source),
                            capture_output=True, check=True, timeout=10)
    pts = [float(t) for t in re.findall(rb"pts_time:([-0-9.e+]+)", result.stderr)]
    frames = [result.stdout[i:i+N] for i in range(0, len(result.stdout), N * 3 // 2)]
    assert len(pts) == len(frames)
    for i, t in enumerate(pts):
        assert abs(i / rate - t) < 0.00001
    return frames, pts


def error(a, b):
    return sum(abs(x - y) for x, y in zip(a, b)) / N


def center(y):
    return sum((i % W) * (v - 16) for i, v in enumerate(y)) / (sum(y) - N * 16)


if __name__ == "__main__":
    source = [moving(x) for x in range(8, 88, 8)]
    frames, pts = generate(source, 48)
    a, b = source[4:6]
    mid = frames[9]
    blend = bytes((x + y) // 2 for x, y in zip(a, b))
    expected = moving(44)
    print("PTS", pts[8:11], "centers", list(map(center, frames[8:11])))
    print("Midpoint MAE vs expected, blend MAE vs expected", error(mid, expected), error(blend, expected))
    assert frames[8] == a and frames[10] == b
    assert abs(center(mid) - center(expected)) < 1
    assert error(mid, expected) < error(blend, expected) * 0.75
    # Flat holds on either side of a hard cut must not crossfade.
    dark, bright = bytes([16]) * N, bytes([235]) * N
    cut, _ = generate([dark]*5 + [bright]*5, 48)
    assert set(cut) == {dark, bright}
    print("Holds and hard cut passed")
    # Fractional timing and independent targets, including rates that do not
    # land on each input frame. Validate timestamps and scene cuts at each.
    from fractions import Fraction
    for target in (Fraction(60000, 1001), 60, 72, 96, 120, 144):
        motion, times = generate(source, target)
        assert len(motion) > len(source)
        assert any(image not in source for image in motion)
        cut, _ = generate([dark]*5 + [bright]*5, target)
        assert set(cut) == {dark, bright}
        print("Target", target, "frames", len(times), "final PTS", times[-1])
