import { useEffect, useRef, useState } from 'react';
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
type Profile = { preset: Preset; balanced: boolean; enabled: boolean; effects: Effects };
export type Report = {
  adaptiveSupported: boolean;
  requested: Effects;
  effective: Effects | null;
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
    return p.preset === 'Custom' ? p : { ...preset(p.preset, p.balanced), enabled: p.enabled };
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
  const request = enabled ? selected.effects : original;
  const report = snapshot?.enhancement;
  const [loading, busy] = useState(false);
  const [failure, error] = useState('');
  const commands = useRef(Promise.resolve());
  const sequence = useRef(0);
  function send(retry: boolean) {
    if (!native || generation === undefined || !media?.hasVideo || (local && !id)) return;
    const args = { generation, effects: request, bypass: held, retry };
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
    const timer = window.setTimeout(() => send(false), !enabled || held ? 0 : 90);
    return () => clearTimeout(timer);
  }, [generation, media?.hasVideo, local, id, request, held, enabled]);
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
    choose({ ...selected, preset: 'Custom', enabled: true, effects });
  }
  const active =
    report?.effective &&
    Object.keys(original).some((k) => report.effective![k as keyof Effects] !== original[k as keyof Effects]);
  const status = safe
    ? 'Safe start'
    : failure
      ? 'Failed'
      : loading
        ? 'Loading'
        : held || !enabled
          ? 'Original'
          : report?.status || 'Requested';
  const title =
    held || !enabled || !active
      ? 'Original'
      : status === 'Failed' || status === 'Automatically reduced'
        ? 'Adjusted'
        : selected.preset;
  return {
    library,
    save,
    selected,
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
