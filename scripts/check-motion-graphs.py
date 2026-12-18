"""Exercise the fixed graph with a recording VS4 API. No native code or drivers loaded."""
import json
import runpy
import sys
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import MagicMock

SCRIPT = Path(__file__).resolve().parents[1] / "crates/playback/src/motion.vpy"


def run(engine, quality, depth, device):
    core = MagicMock()
    vs = SimpleNamespace(core=core, YUV420P8=8, YUV420P10=10, RGBS=32)
    sys.modules["vapoursynth"] = vs
    node = SimpleNamespace(format=SimpleNamespace(id=depth), width=1280, height=720)
    core.std.AssumeFPS.side_effect = [node, MagicMock()]
    resized = SimpleNamespace(format=node.format, width=640, height=360)
    core.resize.Bicubic.return_value = resized
    args = f"24000_1001_60000_1001_12_640_360_{device}_{engine}_{quality}"
    runpy.run_path(str(SCRIPT), init_globals={"video_in": node, "user_data": args.encode()})
    core.resize.Bicubic.assert_any_call(node, width=640, height=360)
    end = core.std.AssumeFPS.call_args
    assert end.kwargs == {"fpsnum": 60000, "fpsden": 1001}
    if engine == 0:
        core.misc.SCDetect.assert_called_once_with(resized, threshold=0.12)
        op = core.rife.RIFE.call_args.kwargs
        assert op["model"] == 23 and op["fps_num"] == 60000 and op["fps_den"] == 1001
        assert op.get("gpu_id") == (device - 1 if device else None)
        assert core.resize.Bicubic.call_args.kwargs["format"] == depth
    elif engine == 1:
        assert core.mv.Super.call_args.kwargs["pel"] == 1 + quality
        assert [c.kwargs["isb"] for c in core.mv.Analyse.call_args_list] == [True, False]
        flow = core.mv.FlowFPS.call_args.kwargs
        assert flow["thscd1"] == 480 and not flow["blend"] and flow["num"] == 60000
    else:
        call = core.svp2.SmoothFps_NVOF.call_args
        assert call.args[0] is resized
        assert core.resize.Point.called == (depth == 10)
        op = json.loads(call.args[1])
        assert op["rate"] == {"num": 60000, "den": 1001, "abs": True}
        assert op["scene"]["limits"]["blocks"] == 12
        assert op["nvof"] == {"gpuid": device, "q": 2 * quality,
                               "mirror": not quality, "scale": 2 - quality}


if __name__ == "__main__":
    for backend in range(3):
        for high in range(2):
            for bits in [8, 10]:
                run(backend, high, bits, high * 2)
    print("12 external graph contracts passed. Native plugins not executed.")
