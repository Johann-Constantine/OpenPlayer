import { useEffect, useMemo, useRef, useState } from 'react';
import { api, native, read, write, type Snapshot } from './model';

export const presets = ['Original', 'Anime', 'Cinema', 'Low-bitrate', 'Custom'] as const;
type Preset = (typeof presets)[number];
export const choices = {
  upscale: {
    off: 'None',
    small: 'Anime4K · S',
    fastA: 'Anime4K · Fast A',
    fastB: 'Anime4K · Fast B',
    fastC: 'Anime4K · Fast C',
    fsrcnn: 'FSRCNNX · 8',
  },
  scale: {
    off: 'Display default',
    bicubic: 'Bicubic',
    spline36: 'Spline36',
    lanczos: 'EWA Lanczos',
    sharp: 'EWA LanczosSharp',
  },
  chroma: { off: 'Automatic', bicubic: 'Bicubic', spline36: 'Spline36', krig: 'KrigBilateral' },
  dither: { off: 'Automatic', ordered: 'Ordered', fruit: 'Fruit' },
};
export const limits = { deband: 96, grain: 64, antiring: 100, sharpen: 100 };
type Effects = { [K in keyof typeof choices]: keyof (typeof choices)[K] } & Record<
  keyof typeof limits,
  number
> & { restore: boolean; denoise: boolean };
const original: Effects = {
  upscale: 'off',
  scale: 'off',
  chroma: 'off',
  dither: 'off',
  restore: false,
  denoise: false,
  deband: 0,
  grain: 0,
  antiring: 0,
  sharpen: 0,
};
export const providers = {
  off: 'Off',
  standard: 'Standard D3D11',
  nvidia: 'RTX Video SR',
  intel: 'Intel VSR',
  hdr: 'RTX Video HDR',
  nvidiaHdr: 'RTX SR + HDR',
  motion: 'Frame generation',
};
export type Provider = keyof typeof providers;
export const isHdr = (value?: Provider) => value === 'hdr' || value === 'nvidiaHdr';
export const smartDefaults = {
  intensity: 78,
  detail: 38,
  threshold: 18,
  radius: 45,
  texture: 55,
  edges: 74,
  dark: 40,
  saturation: 32,
  contrast: 42,
  luminance: -4,
  shadows: 75,
  highlights: 85,
};
export type Smart = typeof smartDefaults;
export const motionDefaults = {
  engine: 'auto',
  multiple: 2,
  custom: 60000,
  maximum: 120,
  threshold: 10,
  quality: false,
};
type Motion = typeof motionDefaults;
function validMotion(v: Motion) {
  const integer = (x: number, min: number, max: number) => Number.isInteger(x) && x >= min && x <= max;
  return (
    !!v &&
    Object.keys(v).length === Object.keys(motionDefaults).length &&
    ['auto', 'ffmpeg', 'amf', 'rife'].includes(v.engine) &&
    integer(v.multiple, 0, 6) &&
    integer(v.custom, 24000, 360000) &&
    integer(v.maximum, 24, 360) &&
    integer(v.threshold, 1, 50) &&
    typeof v.quality === 'boolean'
  );
}
type Profile = {
  motion?: Motion;
  smart?: Smart;
  smartOn?: boolean;
  smartOnly?: boolean;
  provider?: Provider;
  preset: Preset;
  balanced: boolean;
  enabled: boolean;
  effects: Effects;
};
export type Report = {
  adaptiveSupported: boolean;
  shaderStatus?: string;
  shaderReason?: string;
  requested: Effects & { provider?: Provider };
  effective: (Effects & { provider?: Provider; smart?: Smart | null }) | null;
  provider?: {
    status?: string;
    reason?: string;
    surface?: string;
    depth?: number;
    targetDepth?: number;
    matrix?: string;
    range?: string;
    delayed?: number;
    renderMs?: number;
    driverAccepted?: boolean;
    hdrAck?: boolean;
    srAck?: boolean;
    capabilities: { vapoursynth?: boolean; d3d11vpp: boolean; amfFrc: boolean; minterpolate: boolean };
    vendor: number | null;
    engine: string;
    decoded: number[] | null;
    filtered: number[] | null;
    transfer: string | null;
    primaries: string | null;
    target: string | null;
    factor: number | null;
    sourceFps: number | null;
    targetFps: number | null;
    measuredFps: number | null;
    refresh: number | null;
    drops: number | null;
    avMs: number | null;
  };
  status: string;
  reason: string;
  order: string[];
  observed: string[];
  frameMs: number | null;
  estimateMib: number;
  output: number[] | null;
  memory: number[] | null;
  percentiles: number[] | null;
  samples: number;
};
type Library = {
  global: Profile;
  files: Record<string, Profile>;
  named: { name: string; profile: Profile }[];
};
export function preset(name: Preset, balanced = false): Profile {
  const effects: Effects = { ...original };
  switch (name) {
    case 'Anime':
      effects.upscale = balanced ? 'fastB' : 'small';
      effects.deband = balanced ? 32 : 20;
      break;
    case 'Cinema':
      effects.scale = balanced ? 'lanczos' : 'spline36';
      effects.chroma = balanced ? 'spline36' : 'bicubic';
      effects.antiring = balanced ? 30 : 0;
      break;
    case 'Low-bitrate':
      effects.deband = balanced ? 48 : 32;
      effects.denoise = balanced;
      effects.scale = balanced ? 'sharp' : 'off';
      break;
  }
  return { preset: name, balanced, enabled: name !== 'Original', effects };
}
const empty: Library = { global: preset('Original'), files: {}, named: [] };
const key = 'openplayer.enhancements.v1';
const marker = key + '.applying';
export function conflict(e: Effects) {
  if (e.upscale === 'fsrcnn' && e.chroma === 'krig') return 'Choose native chroma before using FSRCNNX.';
  if (e.restore && e.upscale.startsWith('fast')) return 'Fast modes already define restoration.';
  if (e.denoise && e.upscale === 'fastC') return 'Fast C already includes denoising.';
  if (!e.deband && e.grain) return 'Grain requires debanding.';
}
function valid(p: Profile) {
  const e = p?.effects;
  return (
    !!e &&
    (p.smartOn === undefined || typeof p.smartOn === 'boolean') &&
    (p.smartOnly === undefined || typeof p.smartOnly === 'boolean') &&
    (!p.smartOnly || !!p.smartOn) &&
    (p.motion === undefined || validMotion(p.motion)) &&
    (!p.smartOn || (!isHdr(p.provider) && (p.smartOnly || e.sharpen === 0))) &&
    (p.smart === undefined ||
      (!!p.smart &&
        Object.keys(p.smart).length === Object.keys(smartDefaults).length &&
        (Object.keys(smartDefaults) as (keyof Smart)[]).every((k) => {
          const n = p.smart![k];
          return Number.isInteger(n) && (k === 'luminance' ? n >= -50 && n <= 50 : n >= 0 && n <= 100);
        }))) &&
    (p.provider === undefined || (typeof p.provider === 'string' && Object.hasOwn(providers, p.provider))) &&
    presets.includes(p.preset) &&
    typeof p.enabled === 'boolean' &&
    typeof p.balanced === 'boolean' &&
    Object.keys(e).length === Object.keys(original).length &&
    (Object.keys(choices) as (keyof typeof choices)[]).every(
      (k) => typeof e[k] === 'string' && Object.hasOwn(choices[k], e[k]),
    ) &&
    (Object.keys(limits) as (keyof typeof limits)[]).every(
      (k) => Number.isInteger(e[k]) && e[k] >= 0 && e[k] <= limits[k],
    ) &&
    typeof e.restore === 'boolean' &&
    typeof e.denoise === 'boolean' &&
    !conflict(e)
  );
}
function restore(): Library {
  const value = read<Library>(key, empty);
  function clean(p: Profile): Profile {
    if (!valid(p)) return empty.global;
    return p.preset === 'Custom' ? p : { ...p, effects: preset(p.preset, p.balanced).effects };
  }
  return {
    global: clean(value.global),
    files: Object.fromEntries(
      Object.entries(value.files ?? {})
        .filter(([id, p]) => /^[a-f0-9]{64}$/.test(id) && valid(p))
        .slice(-128)
        .map(([id, p]) => [id, clean(p)]),
    ),
    named: Array.isArray(value.named)
      ? value.named
          .filter(
            (n) => typeof n?.name === 'string' && n.name.trim() && n.name.length <= 48 && valid(n.profile),
          )
          .slice(0, 50)
          .map((n) => ({ ...n, profile: clean(n.profile) }))
      : [],
  };
}
export function useEnhancements(
  snapshot: Snapshot | undefined,
  path: string | undefined,
  notify: (text: string) => void,
) {
  const [library, set] = useState(restore);
  const [safe, resume] = useState(() => read<boolean>(marker, false) === true);
  const [held, hold] = useState(false);
  const [file, identify] = useState<{ path: string; id: string }>();
  const media = snapshot?.playback;
  const generation = media?.generation;
  const local = path && !/^https?:/i.test(path) && media?.hasVideo ? path : undefined;
  useEffect(() => {
    let ignore = false;
    if (local)
      void crypto.subtle
        .digest('SHA-256', new TextEncoder().encode(local))
        .then((hash) => {
          if (!ignore)
            identify({
              path: local,
              id: Array.from(new Uint8Array(hash), (b) => b.toString(16).padStart(2, '0')).join(''),
            });
        })
        .catch(() => notify('File overrides unavailable'));
    return () => {
      ignore = true;
    };
  }, [local]);
  const id = file && file.path === local ? file.id : undefined;
  const perFile = !!(id && library.files[id]);
  const selected = perFile ? library.files[id!] : library.global;
  const enabled = !safe && selected.enabled;
  const provider = selected.provider ?? 'off';
  const motion = selected.motion ?? motionDefaults;
  const [protection, setPolicy] = useState(() => {
    const v = read<string>('openplayer.protection', 'automatic');
    return ['automatic', 'warn', 'manual'].includes(v) ? v : 'automatic';
  });
  function protect(v: string) {
    setPolicy(v);
    write('openplayer.protection', v);
  }
  const [approval, confirmLoad] = useState('');
  const signature = JSON.stringify([
    generation,
    selected,
    protection,
    snapshot?.activeIndex,
    snapshot?.revision,
  ]);
  const confirmed = approval === signature;
  const processing = useMemo(() => ({ ...motion, protection, confirmed }), [motion, protection, confirmed]);
  const smart = selected.smart ?? smartDefaults;
  const smartEnabled = enabled && !!selected.smartOn;
  const request = useMemo(() => {
    if (!enabled) return original;
    if (isHdr(provider)) return { ...original, provider };
    const shaders = selected.smartOnly ? original : selected.effects;
    const base =
      provider === 'off'
        ? shaders
        : { ...shaders, provider, upscale: provider === 'motion' ? shaders.upscale : 'off' };
    return smartEnabled && smart.intensity > 0 ? { ...base, smart } : base;
  }, [enabled, provider, selected.effects, selected.smartOnly, smartEnabled, smart]);
  const report = snapshot?.enhancement;
  const [loading, busy] = useState(false);
  const [failure, error] = useState('');
  const commands = useRef(Promise.resolve());
  const sequence = useRef(0);
  const lastSmart = useRef(false);
  function send(retry: boolean) {
    if (!native || generation === undefined || !media?.hasVideo || (local && !id)) return;
    const args = { generation, effects: request, processing, bypass: held, retry };
    const serial = ++sequence.current;
    busy(true);
    error('');
    commands.current = commands.current.then(async () => {
      if (sequence.current !== serial) return;
      write(marker, enabled && !held);
      try {
        await api('set_effects', args);
      } catch (err) {
        error(String(err));
        notify(String(err));
      } finally {
        if (serial === sequence.current) busy(false);
      }
    });
  }
  useEffect(() => {
    const immediate = lastSmart.current !== smartEnabled;
    lastSmart.current = smartEnabled;
    const timer = window.setTimeout(() => send(false), !enabled || held || immediate ? 0 : 90);
    return () => clearTimeout(timer);
  }, [generation, media?.hasVideo, local, id, request, held, enabled, smartEnabled, processing]);
  useEffect(() => {
    const clear = () => write(marker, false);
    const timer = window.setTimeout(clear, 8000);
    window.addEventListener('pagehide', clear);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('pagehide', clear);
    };
  }, [request, generation, media?.hasVideo, id, held, loading]);
  useEffect(() => {
    if (report?.reason && enabled && !held) notify(report.reason);
  }, [report?.reason]);
  function save(next: Library) {
    if (!write(key, next)) notify('Could not save enhancement preferences');
    set(next);
  }
  function choose(profile: Profile) {
    resume(false);
    if (id && perFile) save({ ...library, files: { ...library.files, [id]: profile } });
    else save({ ...library, global: profile });
  }
  function override() {
    if (!id) return;
    const files = { ...library.files };
    if (perFile) delete files[id];
    else files[id] = selected;
    save({ ...library, files: Object.fromEntries(Object.entries(files).slice(-128)) });
  }
  function edit(change: Partial<Effects>) {
    const effects = { ...selected.effects, ...change };
    if (!effects.deband) effects.grain = 0;
    const message = conflict(effects);
    if (message) return notify(message);
    if (selected.smartOn && effects.sharpen)
      return notify('Turn off Smart Enhance before using a second sharpener.');
    choose({ ...selected, smartOnly: false, preset: 'Custom', enabled: true, effects });
  }
  function tuneSmart(next: Smart) {
    const profile = { ...selected, smart: next };
    // Adjusting saved levels must never leave recovery mode or turn the pass on.
    if (perFile && id) save({ ...library, files: { ...library.files, [id]: profile } });
    else save({ ...library, global: profile });
  }
  function toggleSmart() {
    if (!smartEnabled && isHdr(provider)) return notify('RTX HDR outputs PQ. Smart Enhance needs SDR.');
    if (!smartEnabled && enabled && selected.effects.sharpen)
      return notify('Turn off Adaptive sharpen before enabling Smart Enhance.');
    const alone = selected.smartOnly || !enabled || selected.preset === 'Original';
    choose({
      ...selected,
      smartOn: !smartEnabled,
      smartOnly: !smartEnabled && alone,
      enabled: !smartEnabled || !alone || provider !== 'off',
    });
  }
  function usePreset(next: Profile) {
    choose({
      ...next,
      motion: selected.motion,
      provider: next.preset === 'Original' || isHdr(provider) ? 'off' : provider,
      smart: selected.smart,
      smartOn: next.preset !== 'Original' && smartEnabled,
      smartOnly: false,
    });
  }
  function selectProvider(value: Provider) {
    if (selected.smartOn && isHdr(value))
      return notify('Turn off Smart Enhance before requesting PQ output.');
    choose({
      ...selected,
      provider: value,
      enabled: value !== 'off' || !!selected.smartOn || selected.preset !== 'Original',
    });
  }
  function tuneMotion(change: Partial<Motion>) {
    const next = { ...motion, ...change };
    if (!validMotion(next)) return;
    const profile = { ...selected, motion: next };
    if (perFile && id) save({ ...library, files: { ...library.files, [id]: profile } });
    else save({ ...library, global: profile });
  }
  const active =
    !!report?.effective &&
    ((smartEnabled && !!report.effective.smart) ||
      (provider !== 'off'
        ? report.effective.provider === provider
        : Object.keys(original).some(
            (k) => report.effective![k as keyof Effects] !== original[k as keyof Effects],
          )));
  const status = safe
    ? 'Safe start'
    : failure
      ? 'Failed'
      : loading
        ? 'Loading'
        : held || !enabled
          ? 'Original'
          : report?.status || 'Requested';
  const smartDescription = !smartEnabled
    ? 'Off'
    : !smart.intensity
      ? 'Bypassed at zero intensity'
      : held
        ? 'Bypassed'
        : failure ||
          (loading
            ? 'Applying…'
            : report?.effective?.smart
              ? report.shaderStatus || status
              : report?.reason || 'Waiting for SDR video');
  const title =
    held || !enabled || !active
      ? 'Original'
      : status === 'Failed' || status === 'Automatically reduced'
        ? 'Adjusted'
        : provider !== 'off'
          ? report?.effective?.provider === provider
            ? providers[provider]
            : 'Adjusted'
          : selected.smartOnly
            ? 'Smart'
            : selected.preset;
  return {
    library,
    motion,
    tuneMotion,
    protection,
    protect,
    confirm: () => confirmLoad(signature),
    save,
    smart,
    smartEnabled,
    smartDescription,
    tuneSmart,
    toggleSmart,
    usePreset,
    selected,
    provider,
    selectProvider,
    enabled,
    choose,
    edit,
    override,
    perFile,
    id,
    report,
    status,
    title,
    hold,
    held,
    safe,
    active,
    failure,
    retry: () => send(true),
    reset: () => {
      resume(false);
      save(empty);
    },
  };
}
