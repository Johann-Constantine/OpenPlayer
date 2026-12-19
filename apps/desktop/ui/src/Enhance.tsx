import { useEffect, useRef, useState } from 'react';
import { Check, Columns2, RotateCcw, X } from 'lucide-react';
import { api, type Snapshot } from './model';
import {
  preset,
  presets,
  limits,
  choices,
  providers,
  isHdr,
  type Provider,
  type useEnhancements,
} from './enhancements';
import './enhance.css';
import { LoadWarning, FrameGeneration } from './Processing';

type State = ReturnType<typeof useEnhancements>;
const descriptions = {
  Original: 'Display-aware playback with no added effects.',
  Anime:
    'Anime4K for enlargement. Efficient uses CNN S. Balanced uses softer Fast B restoration and scaling.',
  Cinema: 'Spline36 or EWA Lanczos with native chroma scaling. Keeps denoising off to preserve grain.',
  'Low-bitrate': 'Debanding for web video. Balanced adds bilateral cleanup and LanczosSharp scaling.',
  Custom: 'Tune the individual stages in Advanced. Changes are saved locally.',
};
type Reference = 'original' | 'standard' | 'smart';
export function VideoProviders({ state: s, advanced }: { state: State; advanced: boolean }) {
  const { provider, selectProvider } = s;
  const combined = provider === 'nvidiaHdr';
  const scaling = combined || provider === 'standard' || provider === 'nvidia' || provider === 'intel';
  const info = s.report?.provider;
  const fps = (n: number | null) => n?.toFixed(3) ?? '—';
  return (
    <>
      <h3>Video processing · experimental</h3>
      <p>Choose one processor before the shader stages. Switch it off to restore the saved upscaler.</p>
      <label className="field">
        Upscaling
        <select
          aria-label="Upscaling"
          disabled={!scaling && provider !== 'off'}
          value={combined ? 'nvidia' : scaling ? provider : 'off'}
          onChange={(ev) => selectProvider(ev.target.value as Provider)}
        >
          {(['off', 'standard', 'nvidia', 'intel'] as const).map((v) => (
            <option key={v} value={v}>
              {providers[v]}
            </option>
          ))}
        </select>
      </label>
      <label className="field">
        RTX Video HDR
        <input
          type="checkbox"
          checked={isHdr(provider)}
          disabled={
            s.selected.smartOn || provider === 'intel' || provider === 'motion' || provider === 'standard'
          }
          onChange={(ev) =>
            selectProvider(
              ev.target.checked ? (provider === 'nvidia' ? 'nvidiaHdr' : 'hdr') : combined ? 'nvidia' : 'off',
            )
          }
        />
      </label>
      <label className="field">
        Motion
        <select
          aria-label="Motion"
          disabled={s.motion.displayMotion || (provider !== 'off' && provider !== 'motion')}
          value={provider === 'motion' ? 'motion' : 'off'}
          onChange={(ev) => selectProvider(ev.target.value as Provider)}
        >
          <option value="off">Original</option>
          <option value="motion">
            {s.motion.engine === 'amf'
              ? '2×'
              : s.motion.multiple === 0
                ? 'Match display'
                : s.motion.multiple === 1
                  ? s.motion.custom / 1000 + ' fps'
                  : s.motion.multiple + '×'}{' '}
            · {s.motion.engine === 'auto' ? 'Auto' : s.motion.engine}
          </option>
        </select>
      </label>
      {scaling && (
        <>
          <p>
            {info?.reason || s.report?.reason || s.report?.route || 'Checking fitted size and renderer.'}{' '}
            {s.snapshot?.analysis?.ratios.map((n) => n.toFixed(2) + '×').join(' / ')}
          </p>
          {provider === 'nvidia' &&
            s.snapshot?.hardware?.graphics
              ?.filter(
                (g) => g.vendorId === 0x10de && !g.remote && !g.software && info?.vendor !== g.vendorId,
              )
              .map((g) => (
                <button
                  key={g.name}
                  className="small"
                  disabled={s.snapshot?.exporting}
                  onClick={async () => {
                    try {
                      await api('restart_gpu', { key: g.vendorId + '-' + g.deviceId + '-' + g.name });
                    } catch (e) {
                      window.alert(String(e));
                    }
                  }}
                >
                  Close playback and restart on {g.name}
                </button>
              ))}
        </>
      )}
      {isHdr(provider) && (
        <p>Requires an NVIDIA renderer and an active Windows HDR display. Native HDR is left unchanged.</p>
      )}
      {provider === 'motion' && (
        <p>
          Smoother movement · high cost. Auto prefers compatible AMD hardware, then CPU motion compensation. A
          smaller working image softens detail.
        </p>
      )}
      {s.report?.interaction && <p className="caution">{s.report.interaction}</p>}
      {s.enabled && !s.held && s.report?.displayMotion?.status && (
        <p>
          GPU Motion · {s.report.displayMotion.status} · {s.report.displayMotion.reason}
        </p>
      )}
      {combined && (
        <p>
          Combined mode needs NV12 or P010 SDR, enlargement and both driver acknowledgements. 10-bit HDR
          conversion is experimental.
        </p>
      )}
      {scaling && !combined && (
        <p>NV12 or P010 SDR. D3D11 replaces neural enlargement. RTX and Intel quality follow the driver.</p>
      )}
      {isHdr(provider) && <p>SDR shaders pause while PQ output is requested.</p>}
      {s.smartEnabled && (s.selected.effects.restore || scaling || s.selected.effects.upscale !== 'off') && (
        <p className="caution">
          Overlapping detail passes can introduce halos. Check color, shadows and highlights with B.
        </p>
      )}
      {s.enabled && provider === 'motion' && info?.working && (
        <p>Working at {info.working.join(' × ')} · Lower resolutions soften the picture.</p>
      )}
      {s.enabled && info?.status && (
        <p>
          {info.status} · {info.reason}
        </p>
      )}
      {s.enabled && s.report?.shaderStatus && (
        <p>
          Shaders · {s.report.shaderStatus} {s.report.shaderReason}
        </p>
      )}
      {(s.status === 'Confirmation required' || info?.status === 'Confirmation required') && (
        <LoadWarning state={s} />
      )}
      {advanced && provider !== 'off' && s.enabled && info?.capabilities && (
        <>
          <h3>Live signal</h3>
          <p>
            Processor · {s.report?.processorState} · Shaders · {s.report?.shaderState}
          </p>
          <p>
            Loaded filters ·{' '}
            {[
              info.capabilities.d3d11vpp && 'D3D11',
              info.capabilities.amfFrc && 'AMF FRC',
              info.capabilities.vapoursynth && 'VapourSynth bridge',
              info.capabilities.minterpolate && 'minterpolate',
            ]
              .filter(Boolean)
              .join(' · ') || 'None detected'}
            <br />
            D3D11 adapter ·{' '}
            {info.vendor
              ? (({ 0x10de: 'NVIDIA', 0x8086: 'Intel', 0x1002: 'AMD' } as Record<number, string>)[
                  info.vendor
                ] ?? info.vendor.toString(16))
              : 'Unknown'}
          </p>
          <p>
            {info.engine || 'Waiting for compatible video'}{' '}
            {info.factor && '· ' + info.factor.toFixed(3) + '×'}
            <br />
            Source · {info.decoded?.join(' × ') ?? '—'}
            <br />
            After filter · {info.filtered?.join(' × ') ?? '—'} · {info.transfer ?? '—'} /{' '}
            {info.primaries ?? '—'}
            <br />
            Fitted area · {s.report?.output?.join(' × ') ?? '—'} · Target · {info.target ?? '—'}
          </p>
          {provider === 'motion' && (
            <p>
              Compute · {info.compute || info.engine || 'Negotiating'}
              <br />
              Working size · {info.working?.join(' × ') ?? 'Source'}
              <br />
              Source · {fps(info.sourceFps)} fps
              <br />
              Requested · {fps(info.targetFps)} fps
              <br />
              After filter · {fps(info.measuredFps)} fps estimated
              <br />
              Display · {fps(info.refresh)} Hz
              <br />
              Drops · {info.drops ?? '—'} · A/V offset · {info.avMs?.toFixed(1) ?? '—'} ms
              <br />
              At playback speed · {info.wallFps?.toFixed(2) ?? '—'} fps · Missed samples ·{' '}
              {info.deadlineMisses ?? 0}
              <br />
              Generated frame count and processing latency unavailable.
            </p>
          )}
        </>
      )}
    </>
  );
}
export function Enhance({
  state: s,
  tune,
  snapshot,
  compare,
  binding,
}: {
  state: State;
  tune: () => void;
  snapshot?: Snapshot;
  compare: (reference: Reference) => Promise<void>;
  binding?: string;
}) {
  const [advanced, expand] = useState(false);
  const [name, rename] = useState('');
  const [index, select] = useState(-1);
  const [confirm, ask] = useState(false);
  const [capturing, capture] = useState(false);
  const { selected: p, report: r, library, choose, edit } = s;
  const e = p.effects;
  const named = library.named;
  const current = named[index];
  const unique = name.trim() && !named.some((n) => n.name.toLowerCase() === name.trim().toLowerCase());
  function update(list: typeof named) {
    s.save({ ...library, named: list });
    select(-1);
    rename('');
  }
  function option(k: keyof typeof choices, label: string) {
    return (
      <label className="field">
        {label}
        <select value={e[k]} onChange={(ev) => edit({ [k]: ev.target.value })}>
          {Object.entries(choices[k]).map(([v, text]) => (
            <option
              key={v}
              value={v}
              disabled={
                k === 'upscale' && ((v.startsWith('fast') && e.restore) || (v === 'fastC' && e.denoise))
              }
            >
              {text}
            </option>
          ))}
        </select>
      </label>
    );
  }
  function slider(k: keyof typeof limits, label: string, disabled = false) {
    return (
      <label className="field">
        {label} · {e[k]}
        <input
          aria-label={label}
          type="range"
          min={0}
          max={limits[k]}
          value={e[k]}
          disabled={disabled}
          onChange={(ev) => edit({ [k]: ev.target.valueAsNumber })}
        />
      </label>
    );
  }
  const isolated = isHdr(s.provider);
  const hdr = s.enabled && !s.held && !!r?.effective && !!snapshot?.hdrOutput;
  const temporal = hdr || (s.enabled && !s.held && s.appliedProvider === 'motion' && !s.picture);
  const vendor = s.provider === 'nvidia' || s.provider === 'intel';
  const references: Reference[] = ['original'];
  if (s.appliedProvider === 'nvidia' || s.appliedProvider === 'intel') references.push('standard');
  if (s.smartEnabled && r?.effective?.smart) references.push('smart');
  const costly =
    !isolated && (e.upscale.startsWith('fast') || e.upscale === 'fsrcnn' || e.restore || e.chroma === 'krig');
  const effective = r?.effective;
  const code =
    s.provider !== 'off'
      ? providers[s.provider]
      : effective && effective.upscale !== 'off'
        ? choices.upscale[effective.upscale]
        : null;
  return (
    <div className="enhance">
      <div className="segments">
        {['Simple', 'Advanced'].map((x, i) => (
          <button key={x} aria-pressed={advanced === !!i} onClick={() => expand(!!i)}>
            {x}
          </button>
        ))}
      </div>
      <label className="field">
        <strong>Enable enhancements</strong>
        <input
          type="checkbox"
          checked={s.enabled}
          onChange={() =>
            s.provider === 'off' && !s.motion.displayMotion && !p.smartOn && p.preset === 'Original'
              ? s.usePreset(preset('Cinema'))
              : choose({ ...p, enabled: !s.enabled })
          }
        />
      </label>
      <div className="effect-summary" role="status">
        <strong>{s.status}</strong>
        {code && <> · {code}</>}
        <p>
          {s.safe
            ? 'A previous activation was interrupted. Enable to retry your saved selection.'
            : s.failure ||
              (s.enabled && !s.held && r?.reason) ||
              (!snapshot?.playback.hasVideo
                ? 'Choose a preset for your next video.'
                : s.enabled
                  ? 'SDR processing · workload protection'
                  : 'Stage 3 display settings remain in use.')}
        </p>
        {advanced && s.enabled && !s.held && r?.compatibility && <p>{r.compatibility}</p>}
        {r?.output && (
          <small>
            {r.output.join(' × ')} · {r.frameMs?.toFixed(2) ?? '—'} ms per frame
          </small>
        )}
        {s.enabled && costly && (
          <p className="caution">Higher GPU workload. Try Efficient if playback stutters.</p>
        )}
        {s.enabled && (costly || r?.reason) && (
          <div className="line">
            {!isolated && (
              <button
                className="small"
                onClick={() => s.usePreset(preset(p.preset === 'Custom' ? 'Cinema' : p.preset))}
              >
                Use Efficient
              </button>
            )}
            <button className="small" onClick={s.retry}>
              Retry
            </button>
          </div>
        )}
      </div>
      <div className="smart-summary">
        <label className="field">
          Smart Enhance
          <input type="checkbox" checked={s.smartEnabled} onChange={s.toggleSmart} />
        </label>
        <p>{s.smartDescription}</p>
        <button className="small" onClick={tune}>
          Adjust Smart Enhance
        </button>
      </div>
      {advanced && <VideoProviders state={s} advanced />}
      {!advanced ? (
        <>
          <div className="presets">
            {presets.map((item) => (
              <button
                className="small"
                key={item}
                aria-pressed={!isolated && !p.smartOnly && p.preset === item}
                onClick={() => {
                  if (item === 'Custom') {
                    choose({ ...p, provider: isolated ? 'off' : s.provider, preset: item, enabled: true });
                    expand(true);
                  } else s.usePreset(preset(item));
                }}
              >
                {!isolated && !p.smartOnly && item === p.preset && <Check />}
                {item}
              </button>
            ))}
          </div>
          {!isolated && !p.smartOnly && <p>{descriptions[p.preset]}</p>}
          {!isolated && p.preset !== 'Original' && p.preset !== 'Custom' && (
            <div className="segments">
              {['Efficient', 'Balanced'].map((q, i) => (
                <button
                  key={q}
                  aria-pressed={p.balanced === !!i}
                  onClick={() => s.usePreset(preset(p.preset, !!i))}
                >
                  {q}
                </button>
              ))}
            </div>
          )}
          <VideoProviders state={s} advanced={false} />
        </>
      ) : (
        <>
          {!isolated && (
            <>
              <h3>Reconstruction</h3>
              {option('chroma', 'Chroma')}
              {vendor || s.provider === 'standard' ? (
                <p>Turn off D3D11 scaling to edit neural enlargement.</p>
              ) : (
                option('upscale', 'Neural upscaler')
              )}
              <p>
                Fast A restores blurred lines. B is softer. C combines denoise and enlargement. Choose one
                upscaler.
              </p>
              <label className="field">
                Anime4K soft restoration
                <input
                  type="checkbox"
                  checked={e.restore}
                  disabled={e.upscale.startsWith('fast')}
                  onChange={() => edit({ restore: !e.restore })}
                />
              </label>
              <h3>Compression cleanup</h3>
              <label className="field">
                Bilateral noise reduction
                <input
                  type="checkbox"
                  checked={e.denoise}
                  disabled={e.upscale === 'fastC'}
                  onChange={() => edit({ denoise: !e.denoise })}
                />
              </label>
              {slider('deband', 'Deband threshold')}
              {slider('grain', 'Deband grain', !e.deband)}
              <h3>Resizing and output</h3>
              {option('scale', 'Final scaler')}
              {slider('antiring', 'Anti-ringing')}
              {r?.adaptiveSupported === false ? (
                <p>Adaptive sharpen unavailable under Wine.</p>
              ) : (
                slider('sharpen', 'Adaptive sharpen · experimental')
              )}
              {option('dither', 'Dithering')}
              <p>
                Scaling and anti-ringing depend on source size and kernel. Dither applies at quantization.
                Zero restores the default.
              </p>
            </>
          )}
          <FrameGeneration state={s} />
          <h3>Performance</h3>
          <p>
            {r?.memory
              ? 'DXGI local usage ' + r.memory[1] + ' of ' + r.memory[0] + ' MiB · local budget'
              : 'DXGI local budget unknown'}{' '}
            · estimated extra {r?.estimateMib ?? 0} MiB
          </p>
          <p>
            GPU pass totals · p50 / p95 / p99
            <br />
            {r?.percentiles
              ? r.percentiles.map((n) => n.toFixed(2)).join(' / ') + ' ms · ' + r.samples + ' samples'
              : 'Waiting for usable playback timings'}
          </p>
          <p>Configured order · {r?.order?.join(' → ') || 'Display default'}</p>
          <p>Observed renderer passes · {r?.observed?.join(', ') || 'None confirmed yet'}</p>
        </>
      )}
      <div className="compare-actions">
        {temporal ? (
          <p>
            {!hdr
              ? 'Enable picture adjustments to compare the same paused frame.'
              : 'The PNG divider cannot preserve HDR.'}{' '}
            Use playback bypass.
          </p>
        ) : (
          references.map((reference) => (
            <button
              key={reference}
              className="small"
              disabled={
                capturing ||
                !s.active ||
                !s.enabled ||
                !snapshot?.playback.paused ||
                !!snapshot.hdrOutput ||
                isHdr(s.appliedProvider) ||
                !!s.failure ||
                (s.status === 'Failed' && !s.picture)
              }
              onClick={async () => {
                capture(true);
                try {
                  await compare(reference);
                } finally {
                  capture(false);
                }
              }}
            >
              <Columns2 />
              {capturing
                ? 'Capturing…'
                : reference === 'standard'
                  ? 'Compare with standard scaling'
                  : reference === 'smart'
                    ? 'Compare Smart Enhance'
                    : s.appliedProvider === 'motion'
                      ? 'Compare picture only'
                      : 'Compare paused frame'}
            </button>
          ))
        )}
        <p>
          {!temporal &&
            (s.active && s.enabled ? 'Pause to drag the split.' : 'Enable a picture adjustment to compare.')}
          {binding && ' Hold ' + binding + ' for Original.'}
        </p>
      </div>
      <label className="field">
        Only for this file
        <input type="checkbox" disabled={!s.id} checked={s.perFile} onChange={s.override} />
      </label>
      <p>
        {s.perFile
          ? 'Changes override global preferences for this file.'
          : 'Changes apply globally unless a file has an override.'}
      </p>
      <details>
        <summary>Saved profiles</summary>
        <select
          aria-label="Saved profile"
          value={index}
          onChange={(ev) => {
            const i = Number(ev.target.value);
            select(i);
            rename(named[i]?.name ?? '');
          }}
        >
          <option value={-1}>Current settings</option>
          {named.map((n, i) => (
            <option value={i} key={n.name}>
              {n.name}
            </option>
          ))}
        </select>
        <input
          placeholder="Profile name"
          aria-label="Profile name"
          maxLength={48}
          value={name}
          onChange={(ev) => rename(ev.target.value)}
        />
        <div className="line">
          <button
            className="small"
            disabled={!unique || named.length >= 50}
            onClick={() => update([...named, { name: name.trim(), profile: p }])}
          >
            Save current
          </button>
          {current && (
            <>
              <button className="small" onClick={() => choose(current.profile)}>
                Apply
              </button>
              <button
                className="small"
                disabled={!unique}
                onClick={() => update(named.map((n, i) => (i === index ? { ...n, name: name.trim() } : n)))}
              >
                Rename
              </button>
              <button
                className="small"
                disabled={!unique || named.length >= 50}
                onClick={() => update([...named, { ...current, name: name.trim() }])}
              >
                Duplicate
              </button>
              <button className="small" onClick={() => update(named.filter((_, i) => i !== index))}>
                Delete
              </button>
            </>
          )}
        </div>
        {current && <p>Enter a new name to rename or duplicate the selection.</p>}
      </details>
      <div className="line">
        <button className="small" onClick={() => choose(preset('Original'))}>
          <RotateCcw />
          Reset current
        </button>
        <button
          className="small"
          onClick={() => {
            if (confirm) {
              s.reset();
              select(-1);
              rename('');
            }
            ask(!confirm);
          }}
        >
          {confirm ? 'Erase all profiles and overrides' : 'Reset all'}
        </button>
        {confirm && <button onClick={() => ask(false)}>Cancel</button>}
      </div>
    </div>
  );
}

export type Pair = {
  right: string;
  left: string;
  bytes: ArrayBuffer;
  generation: number;
  position: number;
};
export async function captureFrame(
  media: Snapshot['playback'],
  reference: Reference,
  provider: Provider,
  ticket: number,
): Promise<Pair> {
  const bytes = await api<ArrayBuffer>('compare_frame', { generation: media.generation, reference, ticket });
  const left =
    reference === 'smart'
      ? 'Smart off'
      : reference === 'standard'
        ? 'Standard'
        : provider === 'motion'
          ? 'Picture off'
          : 'Original';
  const right =
    reference === 'smart'
      ? 'Smart on'
      : provider === 'off' || provider === 'motion'
        ? 'Enhanced'
        : providers[provider] + ' request';
  return { bytes, right, left, generation: media.generation, position: media.position };
}
export function Wipe({ pair, close }: { pair: Pair; close: () => void }) {
  const [split, move] = useState(50);
  const [images, show] = useState<string[]>([]);
  const range = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const offset = new DataView(pair.bytes).getUint32(0, true) + 4;
    const urls = [pair.bytes.slice(4, offset), pair.bytes.slice(offset)].map((b) =>
      URL.createObjectURL(new Blob([b], { type: 'image/png' })),
    );
    show(urls);
    range.current?.focus();
    const exit = () => close();
    window.addEventListener('resize', exit);
    return () => {
      window.removeEventListener('resize', exit);
      urls.forEach((url) => URL.revokeObjectURL(url));
    };
  }, [pair]);
  return (
    <div className="wipe">
      {images.map((url, i) => (
        <img
          key={url}
          alt={i ? pair.right : pair.left}
          src={url}
          style={i ? { clipPath: 'inset(0 0 0 ' + split + '%)' } : undefined}
        />
      ))}
      <div className="divider" style={{ left: split + '%' }} />
      <input
        ref={range}
        aria-label="Comparison divider"
        type="range"
        value={split}
        onChange={(ev) => move(ev.target.valueAsNumber)}
        onDoubleClick={() => move(50)}
      />
      <div className="line">
        <span>{pair.left}</span>
        <button aria-label="Center divider" onClick={() => move(50)}>
          <RotateCcw />
        </button>
        <span>{pair.right}</span>
        <button aria-label="Close comparison" onClick={close}>
          <X />
        </button>
      </div>
    </div>
  );
}
