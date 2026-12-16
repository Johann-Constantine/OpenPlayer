import { useEffect, useRef, useState } from 'react';
import { Check, Columns2, RotateCcw, X } from 'lucide-react';
import { api, type Snapshot } from './model';
import { preset, presets, limits, choices, type useEnhancements } from './enhancements';
import './enhance.css';

type State = ReturnType<typeof useEnhancements>;
const descriptions = {
  Original: 'Display-aware playback with no added effects.',
  Anime:
    'Anime4K for enlargement. Efficient uses CNN S. Balanced uses softer Fast B restoration and scaling.',
  Cinema: 'Spline36 or EWA Lanczos with native chroma scaling. Keeps denoising off to preserve grain.',
  'Low-bitrate': 'Debanding for web video. Balanced adds bilateral cleanup and LanczosSharp scaling.',
  Custom: 'Tune the individual stages in Advanced. Changes are saved locally.',
};
const blocked = [
  ['MX Player Smart Enhance', 'Android implementation unidentified'],
  ['RTX Video Super Resolution', 'Needs SDK texture access'],
  ['RTX Video HDR', 'Needs SDK and HDR output integration'],
  ['DLSS 5 LIGHTING MODE', 'No verified lighting-only API for video'],
];
export function Enhance({
  state: s,
  snapshot,
  compare,
  binding,
}: {
  state: State;
  snapshot?: Snapshot;
  compare: () => Promise<void>;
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
                (k === 'upscale' &&
                  ((v === 'fsrcnn' && e.chroma === 'krig') ||
                    (v.startsWith('fast') && e.restore) ||
                    (v === 'fastC' && e.denoise))) ||
                (k === 'chroma' && v === 'krig' && e.upscale === 'fsrcnn')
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
  const costly = e.upscale.startsWith('fast') || e.upscale === 'fsrcnn' || e.restore || e.chroma === 'krig';
  const effective = r?.effective;
  const code = effective && effective.upscale !== 'off' ? choices.upscale[effective.upscale] : null;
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
          onChange={() => choose(p.preset === 'Original' ? preset('Cinema') : { ...p, enabled: !s.enabled })}
        />
      </label>
      <div className="effect-summary" role="status">
        <strong>{s.status}</strong>
        {code && <> · {code}</>}
        <p>
          {s.safe
            ? 'A previous activation was interrupted. Enable to retry your saved selection.'
            : s.failure ||
              r?.reason ||
              (!snapshot?.playback.hasVideo
                ? 'Choose a preset for your next video.'
                : s.enabled
                  ? 'SDR processing · automatic workload protection'
                  : 'Stage 3 display settings remain in use.')}
        </p>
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
            <button
              className="small"
              onClick={() => choose(preset(p.preset === 'Custom' ? 'Cinema' : p.preset))}
            >
              Use Efficient
            </button>
            <button className="small" onClick={s.retry}>
              Retry
            </button>
          </div>
        )}
      </div>
      {!advanced ? (
        <>
          <div className="presets">
            {presets.map((item) => (
              <button
                className="small"
                key={item}
                aria-pressed={p.preset === item}
                onClick={() => {
                  if (item === 'Custom') {
                    choose({ ...p, preset: item, enabled: true });
                    expand(true);
                  } else choose(preset(item));
                }}
              >
                {item === p.preset && <Check />}
                {item}
              </button>
            ))}
          </div>
          <p>{descriptions[p.preset]}</p>
          {p.preset !== 'Original' && p.preset !== 'Custom' && (
            <div className="segments">
              {['Efficient', 'Balanced'].map((q, i) => (
                <button
                  key={q}
                  aria-pressed={p.balanced === !!i}
                  onClick={() => choose(preset(p.preset, !!i))}
                >
                  {q}
                </button>
              ))}
            </div>
          )}
        </>
      ) : (
        <>
          <h3>Reconstruction</h3>
          {option('chroma', 'Chroma')}
          {option('upscale', 'Neural upscaler')}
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
            Scaling and anti-ringing depend on source size and kernel. Dither applies at quantization. Zero
            restores the default.
          </p>
          <h3>Performance</h3>
          <p>
            {r?.memory
              ? 'DXGI local usage ' + r.memory[1] + ' of ' + r.memory[0] + ' MiB · tightest adapter budget'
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
          <details>
            <summary>Unavailable providers</summary>
            {blocked.map(([label, reason]) => (
              <div className="provider" key={label}>
                {label}
                <p>{reason}</p>
              </div>
            ))}
          </details>
        </>
      )}
      <div className="compare-actions">
        <button
          className="small"
          disabled={
            capturing ||
            !s.active ||
            !s.enabled ||
            !snapshot?.playback.paused ||
            !!snapshot.hdrOutput ||
            s.status === 'Failed'
          }
          onClick={async () => {
            capture(true);
            try {
              await compare();
            } finally {
              capture(false);
            }
          }}
        >
          <Columns2 />
          {capturing ? 'Capturing…' : 'Compare paused frame'}
        </button>
        <p>Pause to drag the split.{binding && ' Hold ' + binding + ' for Original.'}</p>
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

export type Pair = { bytes: ArrayBuffer; generation: number; position: number };
export async function captureFrame(media: Snapshot['playback']): Promise<Pair> {
  const bytes = await api<ArrayBuffer>('compare_frame', { generation: media.generation });
  return { bytes, generation: media.generation, position: media.position };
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
          alt={i ? 'Enhanced' : 'Original'}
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
        <span>Original</span>
        <button aria-label="Center divider" onClick={() => move(50)}>
          <RotateCcw />
        </button>
        <span>Enhanced</span>
        <button aria-label="Close comparison" onClick={close}>
          <X />
        </button>
      </div>
    </div>
  );
}
