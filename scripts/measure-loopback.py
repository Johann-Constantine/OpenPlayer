"""Opt-in Windows WASAPI mix meter. No samples are written or transmitted."""

import argparse
import array
import datetime
import math
import time


def level(data):
    samples = array.array("h", data)
    if not samples:
        return "empty"
    power = sum(x * x for x in samples) / len(samples) / (32768**2)
    return f"{10 * math.log10(power):.2f} dBFS" if power else "silent"


def measure(seconds):
    import pyaudiowpatch as pa

    def callback(data, count, timing, status):
        stamp = datetime.datetime.now(datetime.timezone.utc).isoformat(
            timespec="milliseconds"
        )
        print(stamp, level(data), "stream warning" if status else "", flush=True)
        return None, pa.paContinue

    with pa.PyAudio() as engine:
        device = engine.get_default_wasapi_loopback()
        if not device["isLoopbackDevice"]:
            raise RuntimeError("No WASAPI loopback available")
        rate = int(device["defaultSampleRate"])
        channels = int(device["maxInputChannels"])
        print(
            "Default Windows mix, all applications,", rate, "Hz,", channels, "channels"
        )
        with engine.open(
            format=pa.paInt16,
            channels=channels,
            rate=rate,
            input=True,
            input_device_index=device["index"],
            frames_per_buffer=rate // 4,
            stream_callback=callback,
        ) as stream:
            deadline = time.monotonic() + seconds
            while stream.is_active() and time.monotonic() < deadline:
                time.sleep(0.1)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--measure-system-mix", action="store_true", required=True)
    parser.add_argument(
        "--seconds", type=int, choices=range(1, 301), default=60, metavar="1-300"
    )
    measure(parser.parse_args().seconds)
