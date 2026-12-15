import { useEffect, useState } from 'react';
import { Copy, Trash2 } from 'lucide-react';
import { api, native, type ScreenInfo, type Snapshot } from './model';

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
  sourcePrimaries: string | null;
  targetPrimaries: string | null;
  targetPeak: string | null;
  voTransfer: string | null;
  voPrimaries: string | null;
  context: string | null;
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
  if (s.profileError) return 'Profile application failed. See Video output.';
  if (s.requestedDecoder === 'sw') return 'Software selected in preferences';
  if (s.hardware.graphics.length && !s.hardware.graphics.some((g) => !g.software))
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
      ['Source primaries', d?.sourcePrimaries],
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
      ['Active GPU context', d?.context],
      ['Rendering GPU', null],
      ['Player profile', profileName(s.profile)],
      ['Requested upscaler', s.plan?.scaler],
      ['Configured upscaler', d?.scaler],
      ['Display refresh', rate(s.display?.refreshHz)],
      ['Windows mode', windowsHdr(s.display)],
      ['Display resolution', size(s.display?.width, s.display?.height)],
      ['Peak reported', s.display?.peakNits ? s.display.peakNits + ' nits' : null],
      ['Windows SDR white', s.display?.whiteNits ? s.display.whiteNits + ' nits' : null],
      ['Requested peak', s.plan?.hdr ? (s.plan.peak ?? 'Auto') : '100 nits'],
      ['Selection', s.plan?.reason],
      ['Color decision', s.plan?.colorReason],
      ['Output request', s.plan?.hdr ? 'HDR · PQ / BT.2020' : 'SDR · BT.709'],
      ['Configured primaries', d?.targetPrimaries],
      ['Configured peak', d?.targetPeak],
      ['Renderer transfer', d?.voTransfer],
      ['Renderer primaries', d?.voPrimaries],
      ['Swap chain', null],
      ['Target transfer', d?.transfer],
      ['Tone mapping policy', d?.toneMapping],
    ],
    Scanner: [
      ['Initial discovery', s.scan?.count ? s.scan.initialMs.toFixed(1) + ' ms' : null],
      ['Last scan', s.scan?.count ? s.scan.lastMs.toFixed(1) + ' ms' : null],
      ['Scan count', s.scan?.count],
      ['Fallback interval', s.scan?.stale ? '2 s' : '10 s'],
      ['Power', s.scan?.battery == null ? null : s.scan.battery ? 'Battery' : 'Plugged in'],
      ['Last settings apply', s.applyMs == null ? null : s.applyMs.toFixed(2) + ' ms'],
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
export function ScannerAction({ retry = false }: { retry?: boolean }) {
  const [message, feedback] = useState('');
  async function request() {
    try {
      await api(retry ? 'retry_profile' : 'rescan_hardware');
      feedback(
        retry
          ? 'Retried. Check the current playback status.'
          : 'Refresh requested. Scan count updates when ready.',
      );
    } catch {
      feedback('Unable to reach the player.');
    }
  }
  return (
    <>
      <button className="small" onClick={request}>
        {retry ? 'Retry configuration' : 'Rescan hardware'}
      </button>
      {message && <p role="status">{message}</p>}
    </>
  );
}

const hex = (n: number) => (n != null ? '0x' + n.toString(16).padStart(4, '0') : null);
const windowsHdr = (d?: ScreenInfo | null) => (d?.hdrActive == null ? null : d.hdrActive ? 'HDR' : 'SDR');
function displayRows(d: ScreenInfo): Rows {
  return [
    ['Name', d.name],
    ['Manufacturer code', d.manufacturer],
    ['Connection', d.connector],
    ['Location', d.external == null ? null : d.external ? 'External' : 'Built in'],
    ['Display adapter', d.adapterIndex != null ? '#' + (d.adapterIndex + 1) + ' · ' + d.adapter : null],
    ['Resolution', size(d.width, d.height)],
    ['Preferred mode', size(d.preferred?.[0], d.preferred?.[1])],
    ['Refresh rate', rate(d.refreshHz)],
    ['Exact Hz', d.refresh?.join(' / ')],
    ['DPI · scaling', d.dpi ? d.dpi + ' · ' + Math.round((d.dpi / 96) * 100) + '%' : null],
    ['Rotation', d.rotation != null ? d.rotation + '°' : null],
    ['Windows mode', windowsHdr(d)],
    ['HDR support', d.hdrSupported == null ? null : d.hdrSupported ? 'Supported' : 'Unavailable'],
    ['Output color space', d.colorSpace],
    ['Bits per channel', d.bits],
    ['SDR white', d.whiteNits ? d.whiteNits + ' nits' : null],
    ['Reported peak', d.peakNits ? d.peakNits + ' nits' : null],
    ['Reported minimum', d.minNits == null ? null : d.minNits + ' nits'],
    ['Wide gamut', d.wideGamut == null ? null : d.wideGamut ? 'Yes' : 'No'],
    ['RGB primaries', d.primaries?.map((pair) => pair.map((n) => n.toFixed(3)).join(', ')).join(' · ')],
  ];
}
export function Hardware({ s, sample }: { s: Snapshot; sample?: Sample }) {
  const h = s.hardware;
  return (
    <>
      <ScannerAction />
      {s.scan?.stale && (
        <p role="status">Waiting for a consistent display list. Missing readings will appear as unknown.</p>
      )}
      <h4>Active display</h4>
      {s.display ? (
        <>
          <strong>
            {s.display.mirrored ? 'Mirrored group' : s.display.name} ·{' '}
            {size(s.display.width, s.display.height)}
          </strong>
          <p>
            {s.plan?.reason} {s.plan?.colorReason}
          </p>
          <details>
            <summary>Display and color details</summary>
            <Values rows={displayRows(s.display)} />
          </details>
        </>
      ) : (
        <p>Waiting for display information</p>
      )}
      <h4>Connected displays</h4>
      {s.connectedDisplays.map((d, i) => (
        <details key={i}>
          <summary>
            {i === s.activeIndex && !d.mirrored ? 'Active · ' : ''}
            {d.mirrored ? 'Mirrored · ' : ''}
            {i + 1}. {d.name} · {d.connector ?? 'Unknown'}
          </summary>
          <Values rows={displayRows(d)} />
        </details>
      ))}
      <p>
        Windows reports the transport and color information. A USB-C dock can appear as DisplayPort.
        Brightness readings are uncalibrated.
      </p>
      <h4>Processor</h4>
      <strong>{h.cpu || 'Unknown'}</strong>
      <p>
        {[
          h.manufacturer,
          h.architecture,
          h.physicalCores ? h.physicalCores + ' cores' : 'Physical cores unknown',
          h.logicalCores ? h.logicalCores + ' logical processors' : null,
        ]
          .filter(Boolean)
          .join(' · ')}
      </p>
      <h4>Detected adapters</h4>
      {h.graphics.map((g, i) => (
        <div key={i}>
          <div className="adapter">
            <strong>
              #{i + 1} · {g.name}
            </strong>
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
          <details>
            <summary>Adapter and decode capabilities</summary>
            <Values
              rows={[
                ['Manufacturer', g.vendor],
                ['Vendor ID', hex(g.vendorId)],
                ['Device ID', hex(g.deviceId)],
                ['Driver', g.driver],
                ['Dedicated video memory', g.dedicatedMib + ' MiB'],
                ['Shared system memory', g.sharedMib + ' MiB'],
                ['Detachable', g.detachable == null ? null : g.detachable ? 'Yes' : 'No'],
                ['Remote adapter', g.remote ? 'Yes' : 'No'],
                [
                  'D3D11 probe',
                  g.featureLevel
                    ? 'Device created · FL ' + g.featureLevel
                    : g.software
                      ? 'Skipped'
                      : 'Unavailable',
                ],
              ]}
            />
            <h4>Driver-reported decoding</h4>
            {g.decode?.length ? (
              <>
                <Values
                  rows={g.decode.map((c) => [
                    c.profile + ' · ' + c.format,
                    c.sizes.map(([w, h]) => size(w, h)).join(', ') || 'Size unknown',
                  ])}
                />
                <p>
                  NV12 is 8-bit and P010 is 10-bit. Both are 4:2:0. Listed sizes are driver samples. Unlisted
                  sizes may work.
                </p>
              </>
            ) : (
              <p>{g.decode ? 'No matching formats reported.' : 'Video capabilities unknown.'}</p>
            )}
          </details>
        </div>
      ))}
      {!h.graphics.length && <p>No adapters reported</p>}
      <p>The display adapter, decoder and renderer may use different GPUs.</p>
      <h4>Current playback</h4>
      <Values rows={groups(s, sample).Decoding} />
      <p>{s.plan?.decodeHint}</p>
      <h4>Scanner</h4>
      <Values rows={groups(s, sample).Scanner} />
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
        {rate(s.display?.refreshHz)} · {s.hdrOutput == null ? 'Unknown' : s.hdrOutput ? 'PQ' : 'SDR'} target ·{' '}
        {d?.pixelFormat ?? '—'}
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
