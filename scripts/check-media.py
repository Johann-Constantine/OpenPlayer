"""Generate local fixtures or compare libmpv PCM output with FFmpeg in 100 ms windows."""

import argparse
from pathlib import Path
import subprocess

import numpy as np


def ff(*args):
    return subprocess.check_output(["ffmpeg", "-v", "error", "-nostdin", "-y", *args])


def generate(folder):
    folder.mkdir(exist_ok=True, parents=True)
    sources = [
        ("tone.wav", "aevalsrc=0.2*sin(2*PI*1000*t):s=48000", 2),
        ("pink.flac", "anoisesrc=c=pink:a=0.2:s=44100:seed=33", 2),
        (
            "steps.wav",
            r"aevalsrc=if(lt(t\,1)\,0.1\,if(lt(t\,2)\,0.3\,0))*sin(2*PI*440*t):s=48000",
            2,
        ),
        (
            "speech.opus",
            "aevalsrc=(0.12+0.1*sin(2*PI*4*t))*sin(2*PI*170*t)|0.09*sin(2*PI*340*t):s=48000",
            2,
        ),
        (
            "surround.flac",
            "aevalsrc=0.1*sin(2*PI*400*t)|0.1*sin(2*PI*480*t)|0.1*sin(2*PI*700*t)|0|0.05*sin(2*PI*920*t)|0.05*sin(2*PI*1000*t):c=5.1:s=48000",
            6,
        ),
    ]
    for name, source, channels in sources:
        ff(
            "-f",
            "lavfi",
            "-i",
            source,
            "-ac",
            str(channels),
            "-t",
            "3",
            folder / ("input-" + name),
        )
    for level in [50, 80, 125]:
        (folder / f"input-level{level}.wav").write_bytes(
            (folder / "input-tone.wav").read_bytes()
        )
    sub = folder / "fixture.srt"
    sub.write_text("1\n00:00:00,000 --> 00:00:01,000\nFixture\n")
    for name, codec, args in [
        ("h264.mp4", "libx264", []),
        (
            "multi-hevc.mkv",
            "libx265",
            [
                "-pix_fmt",
                "yuv420p10le",
                "-x265-params",
                "pools=none:log-level=error:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc",
                "-color_trc:v",
                "smpte2084",
                "-color_primaries:v",
                "bt2020",
                "-colorspace",
                "bt2020nc",
                "-c:s",
                "srt",
                "-metadata:s:a:1",
                "language=jpn",
            ],
        ),
        ("av1.mkv", "libaom-av1", ["-cpu-used", "8"]),
        ("vp9.webm", "libvpx-vp9", ["-deadline", "realtime"]),
        ("legacy.avi", "mpeg4", []),
        (
            "vfr.mp4",
            "libx264",
            ["-vf", r"select=if(lt(t\,1)\,1\,mod(n\,2))", "-fps_mode", "vfr"],
        ),
    ]:
        multi = "multi" in name
        ff(
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=192x128:r=24:d=3",
            "-i",
            folder / "input-tone.wav",
            *(
                ["-i", sub, "-map", "0:v", "-map", "1:a", "-map", "1:a", "-map", "2:s"]
                if multi
                else []
            ),
            "-c:v",
            codec,
            "-c:a",
            "libopus" if name.endswith("webm") else "aac",
            *args,
            folder / ("input-video-" + name),
        )


def decode(path):
    return np.frombuffer(
        ff("-i", path, "-map", "0:a:0", "-ac", "2", "-ar", "48000", "-f", "f32le", "-"),
        "<f4",
    )


def check(folder):
    files = sorted(folder.glob("input-*"))
    assert len(files) == 14
    for path in files:
        ref = decode(path)
        out = decode(folder / ("render-" + path.name + ".wav"))
        n = min(len(ref), len(out)) // 9600
        assert n >= 28 and abs(len(ref) - len(out)) < 9600, (path, len(ref), len(out))

        def rms(x):
            return np.sqrt(np.mean(x[: 9600 * n].reshape(n, -1, 2) ** 2, axis=1))[1:-1]

        level = int(path.stem[11:]) if path.name.startswith("input-level") else 75
        desired, actual = rms(ref) * (level / 100) ** 3, rms(out)
        signal = desired > 0.0001
        delta = 20 * np.log10(actual[signal] / desired[signal])
        print(path.name, n, "windows, gain error range (dB)", delta.min(), delta.max())
        assert np.all(actual[~signal] < 0.0001)
        assert np.max(np.abs(delta)) < 0.12


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["generate", "check"])
    parser.add_argument("folder", type=Path)
    opts = parser.parse_args()
    (generate if opts.mode == "generate" else check)(opts.folder)
