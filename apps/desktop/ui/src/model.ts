import { invoke, isTauri } from '@tauri-apps/api/core';

export type Track = {
  id: number;
  kind: 'audio' | 'sub';
  language: string;
  codec: string;
  channels: string;
  title: string;
  flags: string[];
  trackGain?: number;
  trackPeak?: number;
  profile?: string;
  channelCount?: number;
  bitrate?: number;
  sampleRate?: number;
  external?: boolean;
};
export type Chapter = { time: number; title: string };
export type ScreenInfo = {
  key: string | null;
  name: string;
  manufacturer: string | null;
  adapter: string | null;
  adapterIndex: number | null;
  width: number;
  height: number;
  preferred: number[] | null;
  refresh: number[] | null;
  refreshHz: number | null;
  dpi: number | null;
  rotation: number | null;
  hdrUser?: boolean | null;
  colorQuery?: string;
  colorMode?: string;
  colorLimited?: boolean | null;
  dxgiPq?: boolean | null;
  advancedColor?: boolean | null;
  hdrActive: boolean | null;
  hdrSupported: boolean | null;
  peakNits: number | null;
  minNits: number | null;
  whiteNits: number | null;
  bits: number | null;
  colorSpace: string | null;
  connector: string | null;
  external: boolean | null;
  mirrored: boolean;
  wideGamut: boolean | null;
  primaries: number[][] | null;
};
type Adapter = {
  luid?: number[];
  name: string;
  software: boolean;
  integrated: boolean | null;
  detachable: boolean | null;
  remote: boolean;
  vendor: string | null;
  vendorId: number;
  deviceId: number;
  driver: string | null;
  dedicatedMib: number;
  sharedMib: number;
  d3d12?: boolean | null;
  cuda?: number | null;
  vulkan?: string | null;
  opticalFlowApi?: boolean;
  featureLevel: string | null;
  decode: { profile: string; format: string; sizes: number[][] }[] | null;
};
export type Snapshot = {
  watch?: import('./Watch').WatchView;
  analysis?: import('./recommend').Analysis;
  exclusive?: boolean;
  exporting?: boolean;
  gpuPreference?: string;
  gpuRequested?: string;
  gpuMessage?: string;
  rendererIndex?: number | null;
  rendererEvidence?: string;
  enhancement?: import('./enhancements').Report;
  playback: {
    status: 'idle' | 'loading' | 'ready' | 'ended' | 'error';
    fileName: string | null;
    duration: number | null;
    position: number;
    generation: number;
    seekPending?: boolean;
    paused: boolean;
    muted: boolean;
    volume: number;
    hasVideo: boolean;
    warnings: string[];
    version: string | null;
    decoder: string | null;
    decoderKnown: boolean;
    error: string | null;
    details: {
      tracks: Track[];
      chapters: Chapter[];
      audioId: number | null;
      subtitleId: number | null;
      audioDelay: number;
      subtitleDelay: number;
      subtitlesVisible: boolean;
      speed: number;
      seeking: boolean;
      seekable: boolean;
      buffering: boolean;
      width: number | null;
      height: number | null;
      fps: number | null;
      transfer?: string | null;
      primaries?: string | null;
      depth?: number | null;
      codec: string | null;
      dropped: number | null;
      loopA: number | null;
      loopB: number | null;
    };
  };
  fullscreen: boolean;
  maximized: boolean;
  pinned: boolean;
  profile: string;
  requestedDecoder: string;
  hdrOutput: boolean | null;
  engineError: string | null;
  profileError: string | null;
  display: ScreenInfo | null;
  activeIndex: number | null;
  connectedDisplays: ScreenInfo[];
  revision: number;
  applyMs: number | null;
  scan: {
    budgets?: (number[] | null)[];
    count: number;
    initialMs: number;
    lastMs: number;
    battery: boolean | null;
    stale: boolean;
  };
  plan: {
    reason: string;
    colorReason: string;
    decodeHint: string;
    scaler: string;
    hdr: boolean;
    peak: number | null;
    highResolution: boolean;
    highRefresh: boolean;
  };
  hardware: {
    instructions?: string[];
    cpu: string;
    logicalCores: number;
    physicalCores: number | null;
    architecture: string;
    manufacturer: string | null;
    graphics: Adapter[];
  };
};
export type Tuning = { decoder: string; output: string; tone: string; peak: number };
export const aspectNames = {
  fit: 'Fit',
  fill: 'Fill / crop',
  wide: '16:9',
  classic: '4:3',
  cinema: '21:9',
  stretch: 'Stretch',
};
export const aspects = Object.keys(aspectNames) as (keyof typeof aspectNames)[];
export const speeds = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3, 3.5, 4];
export const defaults = {
  language: 'en',
  advanced: false,
  mode: 'system',
  accent: '#3390ec',
  radius: 14,
  density: 100,
  hide: 2,
  step: 5,
  fine: 1,
  large: 30,
  wheel: 'volume',
  doubleClick: 'fullscreen',
  siblings: true,
  resume: true,
  history: true,
  decoder: 'auto-safe',
  output: 'auto',
  tone: 'auto',
  peak: 0,
  overrides: {} as Record<string, Tuning>,
  aspect: 'fit' as keyof typeof aspectNames,
  deinterlace: 'auto',
  volumeCap: 100,
  audioLanguage: '',
  subtitleLanguage: '',
  fontSize: 42,
  color: '#ffffff',
  outline: 2,
  offset: 0,
  custom: '',
  bindings: {} as Record<string, string[]>,
};
export type Preferences = typeof defaults;
export type Patch = (patch: Partial<Preferences>) => void;
export const storageKey = 'openplayer.preferences.v2';
export const native = isTauri();
export function read<T>(key: string, fallback: T): T {
  try {
    return JSON.parse(localStorage.getItem(key) ?? 'null') ?? fallback;
  } catch {
    return fallback;
  }
}
export function write(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
    return true;
  } catch {
    return false;
  }
}
export function validColor(s: unknown): s is string {
  return typeof s === 'string' && /^#[\da-f]{6}$/i.test(s);
}
const limits: Record<string, number[]> = {
  radius: [0, 28],
  density: [80, 120],
  peak: [0, 10000],
  hide: [1, 10],
  step: [1, 120],
  fine: [1, 120],
  large: [1, 120],
  volumeCap: [100, 200],
  fontSize: [10, 100],
  offset: [-50, 50],
  outline: [0, 10],
};
const choices: Record<string, string[]> = {
  language: ['en', 'tr', 'fa'],
  mode: ['dark', 'light', 'system'],
  decoder: ['auto-safe', 'd3d11va', 'sw'],
  output: ['auto', 'sdr', 'hdr'],
  tone: ['auto', 'bt.2390', 'spline', 'hable', 'reinhard'],
  aspect: aspects,
  deinterlace: ['auto', 'on', 'off'],
  wheel: ['volume', 'seek', 'off'],
  doubleClick: ['fullscreen', 'pause', 'off'],
};
export function validOptions(text: string) {
  return text.split('\n').every((line) => {
    if (!line.trim()) return true;
    const m = /^(brightness|contrast|gamma|saturation|hue)\s*=\s*([+-]?\d+)$/.exec(line.trim());
    return !!m && Math.abs(Number(m[2])) <= 100;
  });
}
export function preferences(): Preferences {
  const saved = read<Record<string, unknown>>(storageKey, read('openplayer.preferences.v1', {}));
  return checkedPreferences(saved);
}
export function checkedPreferences(saved: Record<string, unknown>): Preferences {
  const result = { ...defaults };
  for (const key of Object.keys(defaults) as (keyof Preferences)[]) {
    const value = saved[key];
    if (typeof value !== typeof defaults[key]) continue;
    if (key === 'overrides') {
      if (value && typeof value === 'object') {
        const overrides: Record<string, Tuning> = {};
        for (const [id, entry] of Object.entries(value).slice(0, 128)) {
          if (
            /^[a-f0-9]{64}$/.test(id) &&
            entry &&
            choices.decoder.includes(entry.decoder) &&
            choices.output.includes(entry.output)
          )
            overrides[id] = {
              decoder: entry.decoder,
              output: entry.output,
              tone: choices.tone.includes(entry.tone) ? entry.tone : 'auto',
              peak: Number.isInteger(entry.peak) && entry.peak >= 100 && entry.peak <= 10000 ? entry.peak : 0,
            };
        }
        result.overrides = overrides;
      }
      continue;
    }
    if (
      typeof value === 'number' &&
      (!Number.isFinite(value) ||
        (key === 'peak' && value > 0 && value < 100) ||
        value < limits[key][0] ||
        value > limits[key][1] ||
        (key !== 'hide' && !Number.isInteger(value)))
    )
      continue;
    if (typeof value === 'string' && (value.length > 1024 || (choices[key] && !choices[key].includes(value))))
      continue;
    if ((key === 'color' || key === 'accent') && !validColor(value)) continue;
    if (key === 'custom' && !validOptions(String(value))) continue;
    if ((key === 'audioLanguage' || key === 'subtitleLanguage') && !/^[a-z,_-]{0,128}$/i.test(String(value)))
      continue;
    if (
      key === 'bindings' &&
      (!value ||
        Array.isArray(value) ||
        Object.keys(value).length > 128 ||
        !Object.values(value).every(
          (v) =>
            Array.isArray(v) && v.length <= 20 && v.every((k) => typeof k === 'string' && k.length <= 64),
        ))
    )
      continue;
    Object.assign(result, { [key]: value });
  }
  return result;
}
export function activeChoice(p: Preferences, s?: Snapshot) {
  const key = s?.display?.key;
  return (key && p.overrides[key]) || { decoder: p.decoder, output: p.output, tone: p.tone, peak: p.peak };
}
export function changeChoice(p: Preferences, s: Snapshot | undefined, delta: Partial<Tuning>) {
  const key = s?.display?.key;
  return key && p.overrides[key]
    ? { overrides: { ...p.overrides, [key]: { ...p.overrides[key], ...delta } } }
    : delta;
}
export function engineOptions(p: Preferences) {
  const {
    decoder,
    aspect,
    deinterlace,
    volumeCap,
    audioLanguage,
    subtitleLanguage,
    fontSize,
    color,
    outline,
    offset,
    custom,
  } = p;
  return {
    decoder,
    aspect,
    deinterlace,
    volumeCap,
    audioLanguage,
    subtitleLanguage,
    fontSize,
    color,
    outline,
    offset,
    custom,
  };
}
export function themeTokens(p: Preferences) {
  return { mode: p.mode, accent: p.accent, radius: p.radius, density: p.density };
}
export function parseTheme(json: string) {
  const tokens = JSON.parse(json);
  if (
    !tokens ||
    typeof tokens !== 'object' ||
    Object.keys(tokens).some((k) => !Object.hasOwn(themeTokens(defaults), k)) ||
    !validColor(tokens.accent) ||
    !choices.mode.includes(tokens.mode) ||
    !Number.isInteger(tokens.radius) ||
    tokens.radius < 0 ||
    tokens.radius > 28 ||
    !Number.isInteger(tokens.density) ||
    tokens.density < 80 ||
    tokens.density > 120
  )
    throw Error('Use the exported theme format with a hex color, mode, radius and density.');
  return tokens as ReturnType<typeof themeTokens>;
}
export function applyTheme(p: Preferences) {
  const root = document.documentElement;
  root.dataset.theme =
    p.mode === 'system' ? (matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark') : p.mode;
  root.style.setProperty('--op-accent', p.accent);
  root.style.setProperty('--op-radius', p.radius + 'px');
  root.style.setProperty('--op-density', String(p.density / 100));
  const [r, g, b] = [1, 3, 5]
    .map((i) => parseInt(p.accent.slice(i, i + 2), 16) / 255)
    .map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  root.style.setProperty(
    '--op-on-accent',
    r * 0.2126 + g * 0.7152 + b * 0.0722 > 0.179 ? '#000000' : '#ffffff',
  );
}
export function clock(seconds: number) {
  const t = Math.max(0, Math.floor(seconds));
  const pad = (n: number) => String(n).padStart(2, '0');
  return (t >= 3600 ? Math.floor(t / 3600) + ':' : '') + pad(Math.floor(t / 60) % 60) + ':' + pad(t % 60);
}
export function trackName(t: Track) {
  return (
    [t.language.toUpperCase(), t.title, t.codec.toUpperCase(), t.channels, ...t.flags]
      .filter(Boolean)
      .join(' · ') || 'Track ' + t.id
  );
}
export function basename(path: string) {
  if (/^https?:/i.test(path)) {
    try {
      return new URL(path).host;
    } catch {
      return 'Stream';
    }
  }
  return path.split(/[\\/]/).pop() || path;
}
export type Command = (name: string, args?: Record<string, unknown>, feedback?: string) => Promise<boolean>;
export function api<T>(name: string, args?: Record<string, unknown>) {
  if (!native) return Promise.reject(new Error('Open the Windows app to control playback.'));
  return invoke<T>(name, args);
}
