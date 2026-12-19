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
export function Spatial({ value, change }: { value?: string; change: (spatial: string) => void }) {
  return (
    <>
      <label className="field">
        Motion quality
        <select
          aria-label="Motion quality"
          value={value ?? 'preserve'}
          onChange={(e) => change(e.target.value)}
        >
          <option value="preserve">Preserve Resolution</option>
          <option value="balanced">Balanced</option>
          <option value="smooth">Prioritize Smoothness</option>
        </select>
      </label>
      <p>
        {value === 'smooth'
          ? 'CPU and external engines cap the whole picture at 720p and may shrink it under load.'
          : value === 'balanced'
            ? 'Source size with reduced search effort.'
            : 'Keeps source size. CPU processing may be too slow for HD.'}
      </p>
    </>
  );
}
function Resolution({ state: s }: Props) {
  const snap = s.snapshot,
    r = s.report,
    p = r?.provider,
    a = snap?.analysis;
  const src = p?.decoded ?? a?.source,
    gpu = r?.displayMotion?.scale;
  const presentation = a?.fit ?? r?.output;
  const working = p?.working ?? (p?.engine?.includes('AMF') ? src : undefined);
  const half =
    p?.engine?.includes('NVIDIA Optical Flow') &&
    (!s.motion.quality || s.motion.spatial === 'balanced') &&
    working &&
    working[0] >= 640 &&
    working[1] >= 360;
  const size = (x?: number[] | null) => x?.join(' × ') || 'Unconfirmed';
  return (
    <dl>
      {[
        ['Decoded source', size(src)],
        [
          'Estimation',
          gpu
            ? size(presentation?.map((n) => Math.round((n * gpu) / 100))) + ' · requested'
            : half
              ? size(working?.map((n) => Math.round(n / 2))) + ' · requested'
              : p?.engine?.includes('AMF') || p?.engine?.includes('RIFE')
                ? 'Engine managed'
                : size(working),
        ],
        ['Synthesis', gpu ? size(presentation) + ' · fitted estimate' : size(working)],
        ['Original frame input', size(working ?? src)],
        ['Presentation', size(presentation)],
        ['Fitted scale', a?.ratios.map((n) => n.toFixed(3) + '×').join(' / ') ?? 'Unknown'],
      ].map(([k, v]) => (
        <div key={k}>
          <dt>{k}</dt>
          <dd>{v}</dd>
        </div>
      ))}
    </dl>
  );
}
export function MotionRoute({ state: s }: Props) {
  const p = s.report?.provider,
    d = s.report?.displayMotion,
    m = s.motion;
  const gpu = !!d?.status && s.report?.requested?.provider !== 'motion';
  const fps = (n?: number | null) => (n != null ? n.toFixed(2) : '—');
  const source = p?.sourceFps ?? s.snapshot?.playback.details.fps;
  const requested =
    m.displayMotion || m.multiple === 0
      ? p?.refresh
      : m.multiple === 1
        ? m.custom / 1000
        : source && source * m.multiple;
  const status = gpu ? d?.status : p?.status;
  if (!m.displayMotion && s.provider !== 'motion')
    return <p>Motion is off. Select Motion to inspect the live engine.</p>;
  return (
    <div className="path-status">
      <strong>
        {m.displayMotion ? 'Display' : m.engine === 'auto' ? 'Automatic' : m.engine} →{' '}
        {gpu ? 'GPU display interpolation' : p?.engine || 'No engine confirmed'}
      </strong>
      <p>
        {status || 'Waiting'} · {gpu ? 'Rendering GPU' : p?.compute || 'Device unconfirmed'} ·{' '}
        {s.snapshot?.playback.decoder || 'No hardware decoder confirmed'}
      </p>
      <p>
        Source {fps(source)} · Requested {fps(requested)} · Target {fps(gpu ? p?.refresh : p?.targetFps)} fps
      </p>
      <p>
        {gpu
          ? 'Display sync ' +
            (d?.synced ? 'confirmed' : 'pending') +
            ' · Motion pass ' +
            fps(d?.motionMs) +
            ' ms'
          : 'Measured filter cadence ' + fps(p?.measuredFps) + ' fps'}{' '}
        · Drops {p?.drops ?? '—'}
      </p>
      {!gpu && p?.wallEstimate != null && (
        <p>Wall-clock estimate · {fps(p.wallEstimate)} fps from media progress</p>
      )}
      <p>
        {gpu ? d?.reason : p?.reason} {s.report?.route}
      </p>
      <details>
        <summary>Frame sizes and timing</summary>
        <Resolution state={s} />
        <p>
          Filter output {p?.filtered?.join(' × ') || 'unconfirmed'} · Budget {fps(s.report?.frameMs)} ms ·
          Deadline misses {p?.deadlineMisses ?? '—'}
        </p>
        <p>Cadence comes from frame timestamps. Unique generated frames per second are unavailable.</p>
      </details>
    </div>
  );
}
export function FrameGeneration({ state: s }: Props) {
  const m = s.motion,
    change = s.tuneMotion;
  return (
    <details className="generation">
      <summary>Frame Generation</summary>
      <MotionRoute state={s} />
      <label className="field">
        GPU Motion · match display
        <input
          type="checkbox"
          checked={m.displayMotion}
          onChange={(e) => change({ displayMotion: e.target.checked })}
        />
      </label>
      {m.displayMotion ? (
        <>
          <p>
            Uses the rendering GPU and display clock. Replaces fixed-rate Motion and can follow D3D11 scaling.
            Needs native mpv motion support. No external plugins.
          </p>
          <label className="field">
            Flow resolution · {m.motionScale}%
            <input
              aria-label="Flow resolution"
              type="range"
              min="50"
              max="100"
              value={m.motionScale}
              onChange={(e) => change({ motionScale: e.target.valueAsNumber })}
            />
          </label>
          <label className="field">
            Motion trust · {m.trust}%
            <input
              aria-label="Motion trust"
              type="range"
              min="-95"
              max="100"
              value={m.trust}
              onChange={(e) => change({ trust: e.target.valueAsNumber })}
            />
          </label>
          <label className="field">
            Trace steps · {m.steps}
            <input
              aria-label="Trace steps"
              type="range"
              min="0"
              max="16"
              value={m.steps}
              onChange={(e) => change({ steps: e.target.valueAsNumber })}
            />
          </label>
          <p>
            Lower trust blends uncertain motion. More steps track small objects at higher cost. Effective flow
            · {s.report?.displayMotion?.scale ?? '—'}% · Motion time ·{' '}
            {s.report?.displayMotion?.motionMs?.toFixed(2) ?? '—'} ms
          </p>
        </>
      ) : (
        <>
          <label className="field">
            Provider
            <select
              aria-label="Provider"
              value={m.engine}
              onChange={(e) => change({ engine: e.target.value })}
            >
              <option value="auto">Auto · GPU only</option>
              <option value="ffmpeg">FFmpeg MCI · CPU</option>
              <option value="amf">AMD AMF · 2×</option>
              <option value="nvof">NVIDIA Optical Flow · external</option>
              <option value="mvtools">MVTools FlowFPS · external CPU</option>
              <option value="rife">RIFE v4.6 · external Vulkan</option>
            </select>
          </label>
          {m.engine !== 'amf' && (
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
          )}
          {m.engine !== 'amf' && m.multiple === 1 && (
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
          {m.engine !== 'amf' && (
            <>
              <Spatial value={m.spatial} change={(spatial) => change({ spatial, height: 0 })} />
              <label className="field">
                Working resolution
                <select
                  aria-label="Working resolution"
                  value={m.height}
                  onChange={(e) => change({ height: Number(e.target.value) })}
                >
                  <option value={0}>Follow quality preference</option>
                  {[180, 270, 360, 540, 720, 1080].map((h) => (
                    <option key={h} value={h}>
                      Up to {h}p
                    </option>
                  ))}
                </select>
              </label>
              <p>
                An explicit cap resizes the whole picture before interpolation. Lower settings reduce detail
                and CPU cost. The renderer scales it back to fit.
              </p>
              <label className="field">
                Adaptive rate
                <input
                  type="checkbox"
                  checked={m.autoRate}
                  onChange={(e) => change({ autoRate: e.target.checked })}
                />
              </label>
              <p>
                Allow a lower target for the current speed, screen or sustained overload. Saved FPS stays
                unchanged.
              </p>
            </>
          )}
        </>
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
      {!m.displayMotion && m.engine !== 'amf' && (
        <label className="field">
          Scene cut threshold · {m.engine === 'mvtools' ? m.threshold * 40 : m.threshold + '%'}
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
      {!m.displayMotion && m.engine !== 'rife' && (
        <label className="field">
          {m.engine === 'amf'
            ? 'AMF native search instead of performance'
            : m.engine === 'auto'
              ? 'Higher quality · native AMF search'
              : m.engine === 'nvof'
                ? 'Full-resolution bidirectional optical flow'
                : m.engine === 'mvtools'
                  ? 'MVTools half-pixel search and smaller blocks'
                  : 'FFmpeg adaptive overlap and variable blocks'}
          <input
            type="checkbox"
            disabled={m.spatial === 'balanced'}
            checked={m.spatial !== 'balanced' && m.quality}
            onChange={(e) => change({ quality: e.target.checked })}
          />
        </label>
      )}
      {!m.displayMotion && (
        <>
          <p>
            Auto checks display-rate GPU processing and direct AMD AMF 2×. Select FFmpeg or MVTools explicitly
            to use CPU interpolation.
          </p>
          {m.engine === 'mvtools' && (
            <p>
              Install VapourSynth + MVTools under Manage optional components. Restart to use the verified
              host. Threshold uses block differences, not a frame percentage.
            </p>
          )}
          {m.engine === 'nvof' && (
            <>
              <label className="field">
                CUDA device
                <select value={m.cudaDevice} onChange={(e) => change({ cudaDevice: Number(e.target.value) })}>
                  {Array.from({ length: 16 }, (_, i) => (
                    <option key={i} value={i}>
                      CUDA #{i}
                    </option>
                  ))}
                </select>
              </label>
              <p>
                Install the Optical Flow chain under Manage optional components, restart or configure
                OPENPLAYER_ENABLE_NVOF=1 externally. Fast uses mirrored flow and half-size estimation from 640
                × 360. CUDA numbering is independent of DXGI.
              </p>
            </>
          )}
          {m.engine === 'rife' && (
            <>
              <label className="field">
                Vulkan compute device
                <select value={m.device} onChange={(e) => change({ device: Number(e.target.value) })}>
                  <option value={0}>Plugin default</option>
                  {Array.from({ length: 16 }, (_, i) => (
                    <option key={i} value={i + 1}>
                      Vulkan #{i}
                    </option>
                  ))}
                </select>
              </label>
              <p>
                Vulkan numbering is independent from Windows GPU Management. Use only a known plugin ordinal.
                Requires trusted VapourSynth, RIFE, SCDetect, software decoding and OPENPLAYER_ENABLE_RIFE=1.
              </p>
            </>
          )}
        </>
      )}
      <p>DLSS-G, XeSS-FG and NVIDIA FRUC have no verified video bridge in this build.</p>
    </details>
  );
}
