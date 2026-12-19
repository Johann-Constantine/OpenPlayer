import { useEffect, useState } from 'react';
import { activeDecoder, Values, type Sample } from './Diagnostics';
import type { Snapshot, Track } from './model';
import { compression } from './recommend';

type Rows = [string, string | number | undefined | null][];
const yes = (v?: boolean | null) => (v == null ? undefined : v ? 'Yes' : 'No');
const rate = (v?: number | null) =>
  v && v > 0 ? (v >= 1e6 ? (v / 1e6).toFixed(2) + ' Mbps' : (v / 1000).toFixed(1) + ' kbps') : undefined;
const size = (w?: number | string | null, h?: number | string | null) => (w && h ? w + ' × ' + h : undefined);
const join = (...xs: (string | undefined | null)[]) => xs.filter(Boolean).join(' · ') || undefined;

function track(t: Track, safe: boolean): string {
  const audio = t.kind === 'audio';
  const kind = audio
    ? /^(flac|alac|wavpack_lossless|truehd|mlp|ape|pcm_)/i.test(t.codec)
      ? 'Lossless'
      : /^(aac|mp3|ac3|eac3|opus|vorbis|mp2)$/i.test(t.codec)
        ? 'Lossy'
        : 'Compression unknown'
    : /dvd_subtitle|dvb_subtitle|hdmv_pgs|vobsub|xsub/i.test(t.codec)
      ? 'Image'
      : /^(ass|ssa|subrip|srt|webvtt|mov_text|text)$/i.test(t.codec)
        ? 'Text'
        : 'Type unknown';
  return (
    join(
      t.codec,
      t.profile,
      safe ? undefined : t.language,
      safe ? undefined : t.title,
      kind,
      ...t.flags,
      t.external == null ? undefined : t.external ? 'External' : 'Embedded',
      audio ? rate(t.bitrate) || 'Bitrate unknown' : undefined,
      t.channels,
      t.trackGain != null ? 'ReplayGain ' + t.trackGain.toFixed(2) + ' dB' : undefined,
      t.trackPeak != null ? 'Peak ' + t.trackPeak.toFixed(3) : undefined,
      t.channelCount ? t.channelCount + ' channels' : undefined,
      t.sampleRate ? t.sampleRate + ' Hz' : undefined,
    ) || 'Unknown'
  );
}

export function MediaInfo({ s, sample: d }: { s: Snapshot; sample?: Sample }) {
  const [message, say] = useState('');
  const [advanced, set] = useState(false);
  const p = s.playback,
    v = p.details,
    a = s.analysis,
    i = d?.info ?? {};
  const audio = v.tracks.filter((t) => t.kind === 'audio'),
    subs = v.tracks.filter((t) => t.kind === 'sub');
  const selected = audio.find((t) => t.id === v.audioId);
  const bytes = Number(i['file-size']);
  const reported =
    a?.reportedRate ||
    Number(i['current-tracks/video/demux-bitrate'] || i['current-tracks/video/metadata/BPS']);
  const current = a?.rollingRate || Number(i['video-bitrate']);
  const videoRate = reported > 0 ? reported : a?.bitrate || current;
  const basis =
    reported > 0
      ? 'reported'
      : a?.rateSamples
        ? 'sample mean · ' + a.rateSamples + ' windows'
        : 'rolling estimate';
  const c = compression(s);
  const color =
    v.transfer === 'pq'
      ? 'HDR · PQ'
      : v.transfer === 'hlg'
        ? 'HDR · HLG'
        : /^bt\.1886|^srgb|^gamma|^bt\.709/.test(v.transfer || '')
          ? 'SDR'
          : undefined;
  const fmt = d?.pixelFormat || a?.format;
  const fps = v.fps;
  const bpp =
    videoRate > 0 && fps && v.width && v.height ? videoRate / (v.width * v.height * fps) : undefined;
  const basic: Rows = [
    ['Resolution', size(v.width, v.height)],
    ['Video codec', join(v.codec, d?.codecProfile || a?.profile)],
    ['Video bitrate', videoRate > 0 ? rate(videoRate) + ' · ' + basis : undefined],
    ['Nominal FPS', fps?.toFixed(3)],
    ['Color depth', v.depth ? v.depth + ' bit' : undefined],
    ['Dynamic range', color],
    ['Audio', selected && join(selected.codec, selected.channels)],
    ['File size', bytes > 0 ? (bytes / 1048576).toFixed(2) + ' MiB' : undefined],
    ['Compression', c.assessment],
  ];
  function groups(safe: boolean): Record<string, Rows> {
    const tracks = (xs: Track[]): Rows =>
      xs.length ? xs.map((t) => ['Track ' + t.id, track(t, safe)]) : [['Tracks', 'None reported']];
    const general: Rows = [
      ['Duration', p.duration ? p.duration.toFixed(3) + ' s' : undefined],
      ['Seekable', yes(v.seekable)],
    ];
    if (!safe)
      general.unshift(
        ['File', p.fileName],
        ['Title', i['metadata/title']],
        ['Artist', i['metadata/artist']],
        ['Created', i['metadata/creation_time']],
      );
    const container: Rows = [
      ['Format', i['file-format']],
      ['Bytes', bytes > 0 ? bytes : undefined],
      ['Overall · calculated', bytes > 0 && p.duration ? rate((8 * bytes) / p.duration) : undefined],
      ['Loaded streams', i['track-list/count']],
      ['Chapters', i['chapter-list/count']],
      ['Version / rate mode', undefined],
    ];
    if (!safe)
      container.push(
        ['Container encoder', i['metadata/encoder']],
        ['Video encoder', i['current-tracks/video/metadata/ENCODER']],
        ['Writing application', i['metadata/writing_application']],
        ['Writing library', i['metadata/writing_library']],
        ['Gain tags', join(i['metadata/replaygain_track_gain'], i['metadata/R128_TRACK_GAIN'])],
      );
    return {
      General: general,
      Container: container,
      Video: [
        ['Codec ID', i['current-tracks/video/codec']],
        ['Level', i['current-tracks/video/codec-level']],
        ['Codec description', i['current-tracks/video/codec-desc']],
        ['Demux dimensions', size(i['current-tracks/video/demux-w'], i['current-tracks/video/demux-h'])],
        ['Decoded', size(i['video-dec-params/w'], i['video-dec-params/h'])],
        ['Display', size(i.dwidth, i.dheight)],
        ['Pixel / display aspect', join(i['video-params/par'], i['video-params/aspect'])],
        ['Rotation', i['video-params/rotate']],
        ['Interlaced frame', i['video-frame-info/interlaced']],
        ['Estimated filter FPS', i['estimated-vf-fps']],
        ['Source cadence mode', undefined],
      ],
      'Audio tracks': tracks(audio),
      'Subtitle tracks': tracks(subs),
      'HDR and color information': [
        ['Pixels', fmt],
        [
          'Chroma',
          /420|nv12|p01[026]/i.test(fmt || '')
            ? '4∶2∶0'
            : /422/.test(fmt || '')
              ? '4∶2∶2'
              : /444/.test(fmt || '')
                ? '4∶4∶4'
                : undefined,
        ],
        ['Range', i['video-params/colorlevels']],
        ['Primaries', v.primaries],
        ['Transfer', v.transfer],
        ['Matrix', i['video-params/colormatrix']],
        ['Dolby Vision profile', i['current-tracks/video/dolby-vision-profile']],
        ['Dolby Vision level', a?.dolbyVisionLevel ?? i['current-tracks/video/dolby-vision-level']],
        ['HDR10+ scene average', i['video-params/scene-avg']],
        ...['red', 'green', 'blue', 'white'].map((k): Rows[number] => [
          'Mastering ' + k + ' xy',
          join(i['video-params/prim-' + k + '-x'], i['video-params/prim-' + k + '-y']),
        ]),
        ...(['min-luma', 'max-luma', 'max-cll', 'max-fall'] as const).map((key): Rows[number] => [
          key + ' · nits',
          Number(i['video-params/' + key]) > 0 ? i['video-params/' + key] : undefined,
        ]),
      ],
      'Encoding characteristics': [
        ['Reported video', rate(reported)],
        ['Rolling video', rate(current)],
        ['Bits / pixel / frame', bpp?.toFixed(4)],
        ['Peak / mode', undefined],
        ['Encoded audio depth', undefined],
      ],
      'Playback pipeline': [
        ['Renderer', join(d?.renderer, d?.context)],
        ['Filter output', s.enhancement?.provider?.filtered?.join(' × ')],
        ['Window', size(d?.outputWidth, d?.outputHeight)],
        ['Dropped', v.dropped],
        ['Audio output', join(d?.audio?.['current-ao'], d?.audio?.['audio-out-params/channels'])],
      ],
      'Hardware acceleration': [
        ['Decoder', activeDecoder(p)],
        [
          'Renderer adapter',
          s.rendererIndex != null ? s.hardware.graphics[s.rendererIndex]?.name : undefined,
        ],
        ['Output HDR', yes(s.hdrOutput)],
      ],
      'Enhancement analysis': [
        ['Fitted size', a?.fit.join(' × ')],
        ['Frames sampled', a?.samples],
        ['Evidence', c.reason],
        ['Picture', s.enhancement?.status],
        ['Motion', s.enhancement?.provider?.engine || undefined],
      ],
    };
  }
  async function copy(safe: boolean) {
    const parts = Object.entries({ Summary: basic, ...groups(safe) }).map(([name, rows]) =>
      [name, ...rows.map(([k, v]) => k + ' — ' + (v ?? 'Unknown'))].join('\n'),
    );
    try {
      await navigator.clipboard.writeText(parts.join('\n\n'));
      say(safe ? 'Copied without file names, titles and tags.' : 'Copied with file name and metadata.');
    } catch {
      say('Clipboard unavailable.');
    }
  }
  if (!p.fileName) return <p>Open media to inspect its streams.</p>;
  return (
    <div className="inspection">
      <h3 dir="auto">{p.fileName}</h3>
      <Values rows={basic} />
      <div className="presets">
        <button className="small" onClick={() => void copy(true)}>
          Copy diagnostics
        </button>
        <button className="small" onClick={() => void copy(false)}>
          Copy with metadata
        </button>
      </div>
      <p role="status">{message || 'Diagnostics omit names, paths and embedded titles and tags.'}</p>
      <button className="small" aria-expanded={advanced} onClick={() => set(!advanced)}>
        {advanced ? 'Simple view' : 'Advanced information'}
      </button>
      {advanced &&
        Object.entries(groups(false)).map(([key, rows]) => (
          <details className="generation" key={key}>
            <summary>{key}</summary>
            <Values rows={rows} />
          </details>
        ))}
    </div>
  );
}

export function useAudioTrace(sample: Sample | undefined, enabled: boolean, s?: Snapshot) {
  const [lines, set] = useState<string[]>([]);
  useEffect(() => {
    if (!enabled || !sample?.audio) return;
    const { 'audio-bitrate': _rate, 'audio-speed-correction': _speed, ...audio } = sample.audio;
    const record = JSON.stringify({
      generation: sample.generation,
      ...audio,
      ...sample.events,
      decoder: activeDecoder(s?.playback),
      profile: s?.profile,
      full: s?.fullscreen,
      motion: s?.enhancement?.provider?.engine,
      picture: s?.enhancement?.status,
    });
    const entry =
      new Date().toISOString() +
      ' ' +
      record +
      ' Δ ' +
      (sample.avSync == null ? 'unknown' : (sample.avSync * 1000).toFixed(1) + ' ms');
    set((prev) => (prev[0]?.includes(record) ? prev : [entry, ...prev.slice(0, 119)]));
  }, [
    enabled,
    sample,
    s?.profile,
    s?.fullscreen,
    s?.playback.decoder,
    s?.enhancement?.provider?.engine,
    s?.enhancement?.status,
  ]);
  return { lines, clear: () => set([]) };
}

export function AudioInfo({
  d,
  volume,
  enabled,
  toggle,
  trace,
}: {
  d?: Sample;
  volume?: number;
  enabled: boolean;
  toggle: () => void;
  trace: ReturnType<typeof useAudioTrace>;
}) {
  const a = d?.audio ?? {},
    e = d?.events;
  const [msg, say] = useState('');
  const audio = (key: string) =>
    join(a[key + '/channels'], a[key + '/samplerate'] && a[key + '/samplerate'] + ' Hz', a[key + '/format']);
  return (
    <div className="inspection">
      <h4>Audio diagnostics</h4>
      <Values
        rows={[
          ['Requested volume', volume == null ? undefined : Math.round(volume) + '%'],
          ['Backend volume', a.volume && Number(a.volume).toFixed(1) + '%'],
          ['Muted', a.mute],
          ['Windows session', a['ao-volume'] && Number(a['ao-volume']).toFixed(1) + '%'],
          ['Session muted', a['ao-mute']],
          ['Output / device policy', join(a['current-ao'], a['audio-device'])],
          ['Source', audio('audio-params')],
          ['Output', audio('audio-out-params')],
          ['User filters', a.af === '' ? 'None' : a.af],
          ['ReplayGain', a.replaygain],
          ['Gain · dB', a['volume-gain']],
          ['AC-3 DRC', a['ad-lavc-ac3drc']],
          ['A/V offset', d?.avSync != null ? (1000 * d.avSync).toFixed(1) + ' ms' : undefined],
          ['Volume writes', e && join(String(e.writes), e.origin)],
          ['Underrun warnings', e?.underruns],
          ['Audio reconfigurations', e?.reconfigs],
        ]}
      />
      <label className="field">
        Local audio trace
        <input type="checkbox" checked={enabled} onChange={toggle} />
      </label>
      <p>State changes only, sampled once a second. Up to 120 entries in memory. No sound is recorded.</p>
      {trace.lines.length > 0 && (
        <>
          <button
            className="small"
            onClick={() =>
              navigator.clipboard.writeText(trace.lines.join('\n')).then(
                () => say('Copied'),
                () => say('Clipboard unavailable'),
              )
            }
          >
            Copy trace
          </button>{' '}
          <button
            className="small"
            onClick={() => {
              trace.clear();
              say('');
            }}
          >
            Clear trace
          </button>{' '}
          {msg}
          <details>
            <summary>{trace.lines.length} changes</summary>
            {trace.lines.map((line) => (
              <p key={line}>{line}</p>
            ))}
          </details>
        </>
      )}
    </div>
  );
}
