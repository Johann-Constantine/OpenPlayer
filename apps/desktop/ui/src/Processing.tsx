import type { useEnhancements } from './enhancements';
type Props = { state: ReturnType<typeof useEnhancements> };
const caution =
  'High load can increase power, GPU use, VRAM pressure and latency. Heat may cause throttling, dropped frames or unstable playback.';
export function LoadWarning({ state: s }: Props) {
  return (
    <div className="processing-warning">
      <p>{caution}</p>
      <button className="small" onClick={s.confirm}>
        Allow for this configuration
      </button>
    </div>
  );
}
export function Protection({ state: s }: Props) {
  return (
    <>
      <h4>Resource protection</h4>
      <label className="field">
        Workload policy
        <select value={s.protection} onChange={(e) => s.protect(e.target.value)}>
          <option value="automatic">Automatic protection</option>
          <option value="warn">Warn before reducing</option>
          <option value="manual">Manual · allow high load</option>
        </select>
      </label>
      <p>
        Manual skips load prompts and gives timing more time to settle. Memory, device and sustained playback
        limits always apply.
      </p>
      <p>{caution}</p>
    </>
  );
}
export function FrameGeneration({ state: s }: Props) {
  const m = s.motion,
    change = s.tuneMotion;
  return (
    <details className="generation">
      <summary>Frame Generation</summary>
      <label className="field">
        Provider
        <select aria-label="Provider" value={m.engine} onChange={(e) => change({ engine: e.target.value })}>
          <option value="auto">Auto · by decoder</option>
          <option value="ffmpeg">FFmpeg MCI · CPU</option>
          <option value="amf">AMD AMF · 2×</option>
          <option value="rife">RIFE v4.6 · external Vulkan</option>
        </select>
      </label>
      <label className="field">
        Output rate
        <select
          aria-label="Output rate"
          value={m.multiple}
          onChange={(e) => change({ multiple: Number(e.target.value) })}
        >
          {[2, 3, 4, 5, 6].map((x) => (
            <option key={x} value={x}>
              {x}×
            </option>
          ))}
          <option value={0}>Match display</option>
          <option value={1}>Custom FPS</option>
        </select>
      </label>
      {m.multiple === 1 && (
        <label className="field">
          Custom FPS
          <input
            type="number"
            aria-label="Custom FPS"
            key={m.custom}
            min="24"
            max="360"
            step="0.001"
            defaultValue={m.custom / 1000}
            onBlur={(e) => {
              change({ custom: Math.round(e.target.valueAsNumber * 1000) });
              e.target.value = String(m.custom / 1000);
            }}
          />
        </label>
      )}
      <label className="field">
        Maximum FPS · {m.maximum}
        <input
          aria-label="Maximum FPS"
          type="range"
          min="24"
          max="360"
          value={m.maximum}
          onChange={(e) => change({ maximum: e.target.valueAsNumber })}
        />
      </label>
      {m.engine !== 'amf' && (
        <label className="field">
          Scene cut threshold · {m.threshold}%
          <input
            aria-label="Scene cut threshold"
            type="range"
            min="1"
            max="50"
            value={m.threshold}
            onChange={(e) => change({ threshold: e.target.valueAsNumber })}
          />
        </label>
      )}
      {(m.engine === 'ffmpeg' || m.engine === 'auto') && (
        <label className="field">
          FFmpeg adaptive overlap and variable blocks
          <input
            type="checkbox"
            checked={m.quality}
            onChange={(e) => change({ quality: e.target.checked })}
          />
        </label>
      )}
      <p>
        Enable with Motion. Auto uses FFmpeg for software decoding or AMF on AMD. Lower thresholds reject more
        scene transitions. AMF manages cuts internally.
      </p>
      {m.engine === 'rife' && (
        <p>
          Experimental. Requires a trusted VapourSynth installation with RIFE and SCDetect, software decoding
          and OPENPLAYER_ENABLE_RIFE=1. Start with a short 360p clip.
        </p>
      )}
      <p>DLSS-G, XeSS-FG and NVIDIA FRUC have no verified video bridge in this build.</p>
    </details>
  );
}
