"""Generate and check synthetic Beta 2 fixtures. Requires full FFmpeg 7+ and ffprobe."""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path


def execute(*args, expect_failure=False):
    result = subprocess.run(args, capture_output=True, timeout=120)
    if (result.returncode == 0) == expect_failure:
        raise RuntimeError(f"{args!r} {result.stderr[-800:]!r}")
    return result.stdout


def check(folder):
    folder.mkdir()
    metadata = folder / "chapters.ffmeta"
    metadata.write_text(";FFMETADATA1\n" + "".join(
        f"[CHAPTER]\nTIMEBASE=1/1000\nSTART={a}000\nEND={b}000\ntitle={title}\n"
        for a, b, title in [(0, 4, "Cold open"), (4, 13, "Opening"),
                            (13, 27, "Episode"), (27, 36, "Ending"), (36, 40, "Post-credits")]
    ), encoding="utf-8")
    subtitle = folder / "سریال.srt"
    subtitle.write_text("1\n00:00:01,000 --> 00:00:03,000\nÇağrı و فارسی\n", encoding="utf-8")
    turkish = folder / "Türkçe.srt"
    turkish.write_text("1\n00:00:01,000 --> 00:00:03,000\nİyi akşamlar, Çağrı!\n", encoding="utf-8")
    base = ("ffmpeg", "-nostdin", "-v", "error", "-n", "-filter_threads", "1")
    video = ("-f", "lavfi", "-i", "testsrc2=s=320x180:r=24")
    audio = ("-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000")
    probe = ("ffprobe", "-v", "error", "-of", "json", "-show_streams", "-show_chapters", "-show_format")
    results = {}

    def fixture(name, codecs, args, duration=2):
        output = folder / name
        execute(*base, *args, "-threads", "2", "-t", str(duration), output)
        info = json.loads(execute(*probe, output))
        streams = info["streams"]
        names = [s["codec_name"] for s in streams]
        seconds = float(info["format"]["duration"])
        if names != codecs.split() or abs(duration - seconds) > .25:
            raise RuntimeError(f"{name} has {names} at {seconds:g}s")
        execute(*base, "-xerror", "-i", output, "-map", "0:v?", "-map", "0:a?", "-f", "null", "-")
        print(f"OK {name} {seconds:.3f}s {names}")
        results[name] = {"streams": names, "duration": seconds,
                         "sha256": hashlib.sha256(output.read_bytes()).hexdigest()}
        return info

    av = (*video, *audio)
    h264 = ("-c:v", "libx264", "-preset", "ultrafast", "-g", "48", "-c:a", "aac")
    episode = fixture("Çağrı & کارتون 50%.mkv", "h264 aac aac subrip subrip",
                      (*av, "-i", subtitle, "-i", turkish, "-f", "ffmetadata", "-i", metadata,
                       "-map", "0:v", "-map", "1:a", "-map", "1:a", "-map", "2:s",
                       "-map", "3:s", "-map_chapters", "4", "-metadata:s:s:0", "language=fas",
                       "-metadata:s:s:1", "language=tur", "-metadata:s:a:0", "language=tur",
                       "-metadata:s:a:1", "language=fas", *h264, "-c:s", "copy"), 40)
    if len(episode["chapters"]) != 5:
        raise RuntimeError("Missing chapter metadata")
    tracks = [s["tags"]["language"] for s in episode["streams"][1:]]
    if tracks != ["tur", "fas", "fas", "tur"]:
        raise RuntimeError(f"Unexpected language tracks {tracks}")
    fixture("trim.mp4", "h264 aac", (*av, *h264), 12)
    long_name = "Öykü-" + "آزمون-" * 14 + "portrait.mp4"
    rotated = fixture(long_name, "h264 aac", ("-display_rotation:v:0", "90", "-i", folder / "trim.mp4",
                                               "-map_metadata", "-1", "-c", "copy"), 12)
    side_data = rotated["streams"][0].get("side_data_list", [])
    if not any(item.get("rotation") == 90 for item in side_data):
        raise RuntimeError("Rotation metadata did not survive remux")
    tiny = fixture("one-frame.mp4", "h264", (*video, "-frames:v", "1", *h264), 1 / 24)
    if int(tiny["streams"][0]["nb_frames"]) != 1:
        raise RuntimeError("Expected one video frame")
    raw = fixture("anamorphic.mkv", "h264", (*video, "-vf", "setsar=3/4", "-map_metadata", "-1",
                                             "-fflags", "+bitexact", *h264))
    if raw["streams"][0]["display_aspect_ratio"] != "4:3" or raw["format"].get("tags", {}).get("title"):
        raise RuntimeError("Expected untitled 4:3 anamorphic media")
    fixture("vp9.webm", "vp9 opus", (*av, "-c:v", "libvpx-vp9", "-c:a", "libopus"))
    fixture("av1.mkv", "av1", (*video, "-c:v", "libaom-av1", "-cpu-used", "8"))
    hdr = fixture("pq.mkv", "hevc", (*video, "-pix_fmt", "yuv420p10le", "-c:v", "libx265",
                                    "-preset", "ultrafast", "-x265-params",
                                    "pools=2:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc"))
    if hdr["streams"][0].get("color_transfer") != "smpte2084":
        raise RuntimeError("Missing PQ tag")
    fixture("vfr.mov", "h264 aac", (*av, "-vf", "select='lt(t,1)+not(mod(n,2))'",
                                   "-fps_mode", "vfr", *h264))
    fixture("old.avi", "mpeg4 mp3", (*av, "-c:v", "mpeg4", "-c:a", "libmp3lame"))
    fixture("broadcast.ts", "mpeg2video mp2", (*av, "-vf", "tinterlace=interleave_top",
                                              "-r", "25", "-flags", "+ildct+ilme", "-c:v", "mpeg2video",
                                              "-c:a", "mp2"))
    for name, codec in (("lossless.flac", "flac"), ("voice.mp3", "libmp3lame"), ("pcm.wav", "pcm_s16le")):
        fixture(name, "mp3" if name.endswith(".mp3") else codec, (*audio, "-c:a", codec))
    fixture("two-hours.mp4", "h264", ("-f", "lavfi", "-i", "color=size=64x64:rate=1", *h264), 7200)
    damaged = folder / "broken.mp4"
    damaged.write_bytes((folder / "trim.mp4").read_bytes()[:256])
    execute(*probe, damaged, expect_failure=True)
    results[damaged.name] = {"expect_failure": True, "sha256": hashlib.sha256(damaged.read_bytes()).hexdigest()}
    print("OK rejected truncated input")
    (folder / "verified.json").write_text(json.dumps(results, indent=2, ensure_ascii=False), encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("new_folder", type=Path, help="New directory to keep generated synthetic fixtures")
    check(parser.parse_args().new_folder.resolve())
