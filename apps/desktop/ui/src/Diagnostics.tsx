import { useEffect, useState } from 'react';
import { Copy, Trash2 } from 'lucide-react';
import { api, native, type Snapshot } from './model';

type Metric = number | null;
export type Sample = {
  generation: number;
  configuredHwdec: string | null;
  renderer: string | null;
  backend: string | null;
  scaler: string | null;
  toneMapping: string | null;
  transfer: string | null;
  sourceTransfer: string | null;
  pixelFormat: string | null;
  bitDepth: Metric;
  codecProfile: string | null;
  outputWidth: Metric;
  outputHeight: Metric;
  decoderDrops: Metric;
  mistimed: Metric;
  avSync: Metric;
  cacheSeconds: Metric;
  vsyncJitter: Metric;
  measuredRefresh: Metric;
};
export function useDiagnostics(enabled: boolean, generation?: number) {
  const [sample, set] = useState<Sample>();
  useEffect(() => {
    if (!enabled || !native) return;
    let stopped = false;
    let timer = 0;
    async function poll() {
      const data = await api<Sample>('diagnostics').catch(() => undefined);
      if (stopped) return;
      set(data);
      timer = window.setTimeout(poll, 1000);
    }
    void poll();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [enabled, generation]);
  return enabled && sample?.generation === generation ? sample : undefined;
}

export type Log = { text: string; time: string; level: 'Info' | 'Warning' | 'Error'; count: number };
export function appendLog(list: Log[], message: string, level: Log['level']): Log[] {
  const text = /[\\/?]|(?:token|authorization|password|cookie)\s*[:=]/i.test(message)
    ? 'Private message omitted'
    : message.replace(/\s+/g, ' ').slice(0, 300);
  const time = new Date().toTimeString().slice(0, 8);
  const previous = list.slice(0, 8).find((e) => e.text === text && e.level === level);
  return [
    { time, text, level, count: (previous?.count ?? 0) + 1 },
    ...list.filter((e) => e !== previous),
  ].slice(0, 80);
}
export function activeDecoder(media?: Snapshot['playback']) {
  if (!media?.hasVideo) return 'No video';
  return media.decoder || (media.decoderKnown ? 'Software' : 'Unknown');
}
const profileNames: Record<string, string> = {
  balanced: 'Balanced',
  highResolution: 'High resolution',
  highRefresh: 'High refresh',
  compatibility: 'Compatibility',
};
export const profileName = (profile: string) => profileNames[profile] ?? profile;
const names: Record<string, string> = {
  'auto-safe': 'Automatic (auto-safe)',
  sw: 'Software',
  d3d11va: 'D3D11VA',
};
function reason(s: Snapshot) {
  if (s.profileError) return 'Profile application failed. See session log.';
  if (s.requestedDecoder === 'sw') return 'Software selected in preferences';
  if (!s.hardware.graphics.some((g) => !g.software) && s.requestedDecoder !== 'd3d11va')
    return 'No hardware adapter detected by DXGI';
  if (!s.playback.hasVideo) return 'Waiting for video';
  if (s.playback.decoder) return 'Hardware decoding active';
  if (!s.playback.decoderKnown) return 'Decoder unavailable';
  return 'mpv is using software. The driver or codec reason is unknown.';
}
const size = (w?: Metric, h?: Metric) => (w && h ? w + ' × ' + h : 'Unknown');
const rate = (v?: Metric) => (v ? v.toFixed(2) + ' Hz' : 'Unknown');
type Rows = [string, string | number | null | undefined][];
function groups(s: Snapshot, d?: Sample): Record<string, Rows> {
  const p = s.playback,
    v = p.details;
  return {
    Video: [
      ['Codec', v.codec],
      ['Codec profile', d?.codecProfile],
      ['Source', size(v.width, v.height)],
      ['Output surface', size(d?.outputWidth, d?.outputHeight)],
      ['Source rate', v.fps ? v.fps.toFixed(3) + ' fps' : null],
      ['Pixel format', d?.pixelFormat],
      ['Decoded bit depth', d?.bitDepth],
      ['Source transfer', d?.sourceTransfer],
    ],
    Decoding: [
      ['Requested', names[s.requestedDecoder]],
      ['mpv hwdec', d?.configuredHwdec],
      ['Active', activeDecoder(p)],
      ['Status', reason(s)],
      ['Decoding GPU', null],
    ],
    Rendering: [
      ['Renderer', d?.renderer],
      ['Configured API', d?.backend],
      ['Rendering GPU', null],
      ['Player profile', profileName(s.profile)],
      ['Upscaler', d?.scaler],
      ['Display refresh', rate(s.display?.refreshHz)],
      ['Output request', s.hdrOutput ? 'HDR · PQ' : 'SDR · BT.709'],
      ['Target transfer', d?.transfer],
      ['Tone mapping policy', d?.toneMapping],
    ],
    Performance: [
      ['Output drops', v.dropped],
      ['Decoder drops', d?.decoderDrops],
      ['Mistimed frames', d?.mistimed],
      ['Frame interval', v.fps ? (1000 / v.fps).toFixed(2) + ' ms (source)' : null],
      ['Measured refresh', rate(d?.measuredRefresh)],
      ['VSync jitter', d?.vsyncJitter?.toFixed(5)],
      ['A/V offset', d?.avSync != null ? (d.avSync * 1000).toFixed(1) + ' ms' : null],
      ['Buffering', p.fileName ? (v.buffering ? 'Yes' : 'No') : null],
      ['Buffered', d?.cacheSeconds != null ? d.cacheSeconds.toFixed(2) + ' s' : null],
    ],
  };
}
function Values({ rows }: { rows: Rows }) {
  return (
    <dl>
      {rows.map(([label, value]) => (
        <div key={label}>
          <dt>{label}</dt>
          <dd>{value ?? 'Unknown'}</dd>
        </div>
      ))}
    </dl>
  );
}
export function Hardware({ s, sample }: { s: Snapshot; sample?: Sample }) {
  const d = s.display;
  return (
    <>
      <h4>Processor</h4>
      <p>
        {s.hardware.cpu} · {s.hardware.logicalCores} logical cores
      </p>
      <h4>Detected adapters</h4>
      {s.hardware.graphics.map((g, i) => (
        <div className="adapter" key={i}>
          <strong>{g.name}</strong>
          <span>
            {g.software
              ? 'Software'
              : g.integrated == null
                ? 'Hardware · type unknown'
                : g.integrated
                  ? 'Integrated'
                  : 'Dedicated'}
          </span>
        </div>
      ))}
      {!s.hardware.graphics.length && <p>No adapters reported</p>}
      <p>Detection does not indicate which GPU is playing this file.</p>
      <h4>Current playback</h4>
      <Values rows={groups(s, sample).Decoding} />
      <h4>Active display</h4>
      <Values
        rows={[
          ['Name', d?.name?.replace(/^.*DISPLAY(\d+)$/i, 'Display $1')],
          ['Connection', d?.connector],
          ['Resolution', size(d?.width, d?.height)],
          ['Refresh rate', rate(d?.refreshHz)],
          ['Reported peak', d?.peakNits ? d.peakNits + ' nits' : null],
          ['Windows mode', d ? (d.hdrActive ? 'HDR' : 'SDR') : null],
          ['HDR support', d?.hdrSupported == null ? null : d.hdrSupported ? 'Supported' : 'SDR only'],
          ['Wide gamut', d?.wideGamut == null ? null : d.wideGamut ? 'Yes' : 'No'],
          [
            'RGB primaries',
            d?.primaries?.map((pair) => pair.map((n) => n.toFixed(3)).join(', ')).join(' · '),
          ],
        ]}
      />
      <h4>Connected displays</h4>
      {s.connectedDisplays.map((screen, i) => (
        <p key={i}>
          {screen.name} · {screen.connector ?? 'Unknown'}
        </p>
      ))}
    </>
  );
}
export function Stats({ snapshot: s, sample: d }: { snapshot: Snapshot; sample?: Sample }) {
  const p = s.playback,
    v = p.details;
  return (
    <div className="stats panel" aria-label="Playback statistics">
      <strong>
        {p.version ?? 'libmpv'} · {profileName(s.profile)}
      </strong>
      <div>
        {size(v.width, v.height)} · {v.codec ?? '—'} {d?.codecProfile} · {v.fps?.toFixed(2) ?? '—'} fps
      </div>
      <div>
        {s.requestedDecoder ?? '—'} → {activeDecoder(p)} · {d?.renderer ?? '—'} · {d?.backend ?? '—'}
      </div>
      <div>
        {rate(s.display?.refreshHz)} · {s.hdrOutput ? 'PQ' : 'SDR'} target · {d?.pixelFormat ?? '—'}
      </div>
      <div>
        Drops (output / decoder) {v.dropped ?? '—'} / {d?.decoderDrops ?? '—'} · A/V{' '}
        {d?.avSync != null ? (d.avSync * 1000).toFixed(1) + ' ms' : '—'}
      </div>
    </div>
  );
}
export function Diagnostics({
  s,
  sample,
  logs,
  clear,
}: {
  s: Snapshot;
  sample?: Sample;
  logs: Log[];
  clear: () => void;
}) {
  const [feedback, set] = useState('');
  const sections = Object.entries(groups(s, sample));
  async function copy() {
    // Never include media titles, raw warnings, local paths, or URLs in clipboard diagnostics.
    const lines = sections.flatMap(([name, rows]) => [
      name,
      ...rows.map(([key, val]) => key + ' · ' + (val ?? 'Unknown')),
    ]);
    try {
      await navigator.clipboard.writeText([s.playback.version, ...lines].join('\n'));
      set('Copied without file names or logs.');
    } catch {
      set('Clipboard unavailable. Select the readings to copy them.');
    }
  }
  return (
    <>
      <div className="line">
        <button className="small" onClick={copy}>
          <Copy />
          Copy diagnostics
        </button>
      </div>
      {feedback && <p role="status">{feedback}</p>}
      {sections.map(([name, rows]) => (
        <details key={name} open={name === 'Decoding'}>
          <summary>{name}</summary>
          <Values rows={rows} />
        </details>
      ))}
      <h4>Session log</h4>
      <button className="small" onClick={clear}>
        <Trash2 />
        Clear log
      </button>
      <div className="log">
        {logs.length
          ? logs.map((l, i) => (
              <div key={i}>
                <time>{l.time}</time> <b data-level={l.level}>{l.level}</b> {l.text}
                {l.count > 1 ? ' ×' + l.count : ''}
              </div>
            ))
          : 'No events yet'}
      </div>
    </>
  );
}
