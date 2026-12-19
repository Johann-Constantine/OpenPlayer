import { recommend, modes, failed, type Mode, type PickVideo } from './recommend';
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
  spatial: 'preserve',
  height: 0,
  autoRate: false,
  device: 0,
  cudaDevice: 0,
  displayMotion: false,
  motionScale: 50,
  steps: 3,
  trust: 0,
};
type Motion = typeof motionDefaults;
function validMotion(saved: Motion) {
  if (!saved || typeof saved !== 'object') return false;
  const v = { ...motionDefaults, ...saved };
  const integer = (x: number, min: number, max: number) => Number.isInteger(x) && x >= min && x <= max;
  return (
    !!v &&
    Object.keys(v).length === Object.keys(motionDefaults).length &&
    ['auto', 'ffmpeg', 'amf', 'rife', 'mvtools', 'nvof'].includes(v.engine) &&
    ['preserve', 'balanced', 'smooth'].includes(v.spatial) &&
    [0, 180, 270, 360, 540, 720, 1080].includes(v.height) &&
    integer(v.device, 0, 16) &&
    integer(v.cudaDevice, 0, 15) &&
    integer(v.motionScale, 50, 100) &&
    integer(v.steps, 0, 16) &&
    integer(v.trust, -95, 100) &&
    typeof v.autoRate === 'boolean' &&
    typeof v.displayMotion === 'boolean' &&
    integer(v.multiple, 0, 6) &&
    integer(v.custom, 24000, 360000) &&
    integer(v.maximum, 24, 360) &&
    integer(v.threshold, 1, 50) &&
    typeof v.quality === 'boolean'
  );
}
export type Profile = {
  intent?: Intent;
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
  route?: string;
  ticket?: number;
  compatibility?: string;
  displayMotion?: {
    status: string;
    reason: string;
    motionMs: number | null;
    scale: number | null;
    synced: boolean;
  };
  shaderState?: string;
  processorState?: string;
  interaction?: string;
  adaptiveSupported: boolean;
  shaderStatus?: string;
  shaderReason?: string;
  requested: Effects & { provider?: Provider };
  effective: (Effects & { provider?: Provider; smart?: Smart | null }) | null;
  provider?: {
    status?: string;
    reason?: string;
    gpuMotion?: boolean;
    externalOptIn?: boolean[];
    inputFormat?: string;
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
    wallEstimate?: number | null;
    working?: number[] | null;
    compute?: string;
    deadlineMisses?: number;
    wallFps?: number;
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
export const simpleOptions = {
  quality: ['Performance', 'Balanced', 'Quality', 'Maximum'],
  video: ['Off', 'Auto', 'Smart Enhance'],
  upscale: ['Off', 'Auto', 'High Quality'],
  smooth: ['Off', 'Smooth', 'Very Smooth', 'Custom FPS'],
  content: ['Auto', 'Original', 'Anime', 'Cinema', 'Low-bitrate'],
} as const;
type Intent = { [K in keyof typeof simpleOptions]: (typeof simpleOptions)[K][number] } & {
  fps: number;
  spatial?: string;
  convert: boolean;
};
const basic: Intent = {
  quality: 'Balanced',
  video: 'Off',
  upscale: 'Off',
  smooth: 'Off',
  content: 'Auto',
  fps: 60,
  convert: false,
};
function validIntent(v: Intent) {
  return (
    !!v &&
    (!v.spatial || ['preserve', 'balanced', 'smooth'].includes(v.spatial)) &&
    typeof v.convert === 'boolean' &&
    Number.isFinite(v.fps) &&
    v.fps >= 24 &&
    v.fps <= 360 &&
    (Object.keys(simpleOptions) as (keyof typeof simpleOptions)[]).every((k) =>
      (simpleOptions[k] as readonly string[]).includes(v[k]),
    )
  );
}
export type Calibration = {
  cpuPercent?: number;
  workingMib?: number;
  elapsedMs: number;
  firstMs: number | null;
  deliveredSeconds: number;
  filterFps: number;
  drops: number | null;
  working: number[];
  recommendedHeight: number;
};
type RecordLocal = {
  signature: string;
  measurement?: Calibration;
  verified?: string;
  limitations?: string[];
};
const hwKey = 'openplayer.machine.v44';

function simpleProfile(
  i: Intent,
  level: Smart,
  height: number | undefined,
  low: boolean,
  battery: boolean,
  hdr: boolean,
): Profile {
  const performance = i.quality === 'Performance' || battery;
  const high = !performance && ['Quality', 'Maximum'].includes(i.quality);
  const base = preset(i.content === 'Auto' ? (low ? 'Low-bitrate' : 'Original') : i.content, high);
  const effects = { ...base.effects };
  if (i.upscale === 'Off') {
    effects.upscale = 'off';
    effects.scale = 'off';
    effects.antiring = 0;
  } else if (i.upscale === 'High Quality') {
    effects.scale = 'lanczos';
    effects.antiring = 30;
  } else if (effects.scale === 'off') effects.scale = performance ? 'bicubic' : 'spline36';
  const smooth = i.smooth !== 'Off';
  const smart = i.video === 'Smart Enhance' || (i.video === 'Auto' && !performance && !hdr);
  const motion = {
    ...motionDefaults,
    multiple: i.smooth === 'Custom FPS' ? 1 : i.smooth === 'Very Smooth' ? 3 : 2,
    custom: Math.round(i.fps * 1000),
    autoRate: i.smooth !== 'Custom FPS',
    maximum: i.quality === 'Maximum' ? 240 : performance ? 120 : 180,
    height: 0,
    spatial: i.spatial ?? 'preserve',
    quality: i.quality === 'Maximum' && i.spatial !== 'balanced',
    motionScale: high && i.spatial !== 'balanced' ? 75 : 50,
    steps: performance || height === 180 || i.spatial === 'balanced' ? 1 : high ? 5 : 3,
  };
  const provider: Provider = smooth ? 'motion' : i.convert && !hdr ? 'hdr' : 'off';
  return {
    intent: i,
    enabled: smart || provider !== 'off' || JSON.stringify(effects) !== JSON.stringify(original),
    preset: 'Custom',
    balanced: high,
    effects,
    provider,
    smart: level,
    smartOn: smart && !isHdr(provider),
    motion,
  };
}

const empty: Library = { global: preset('Original'), files: {}, named: [] };
const key = 'openplayer.enhancements.v1';
const marker = key + '.applying';
export function conflict(e: Effects) {
  if (e.restore && e.upscale.startsWith('fast')) return 'Fast modes already define restoration.';
  if (e.denoise && e.upscale === 'fastC') return 'Fast C already includes denoising.';
  if (!e.deband && e.grain) return 'Grain requires debanding.';
}
function valid(p: Profile) {
  const e = p?.effects;
  return (
    !!e &&
    (p.intent === undefined || validIntent(p.intent)) &&
    (p.smartOn === undefined || typeof p.smartOn === 'boolean') &&
    (p.smartOnly === undefined || typeof p.smartOnly === 'boolean') &&
    (!p.smartOnly || !!p.smartOn) &&
    (p.motion === undefined || validMotion(p.motion)) &&
    (!p.smartOn || !isHdr(p.provider)) &&
    !(p.motion?.displayMotion && p.provider === 'motion') &&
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
  const stored = perFile ? library.files[id!] : library.global;
  const [cache, remember] = useState(() => read<RecordLocal>(hwKey, { signature: '' }));
  const evidence = snapshot?.enhancement?.provider;
  const engines = JSON.stringify([evidence?.capabilities, evidence?.gpuMotion, evidence?.externalOptIn]);
  const signatureHw = useMemo(
    () =>
      JSON.stringify([
        44,
        snapshot?.hardware,
        snapshot?.display,
        snapshot?.playback.version,
        snapshot?.gpuPreference,
        engines,
        snapshot?.scan?.battery,
      ]),
    [
      snapshot?.revision,
      snapshot?.activeIndex,
      media?.version,
      snapshot?.gpuPreference,
      engines,
      snapshot?.scan?.battery,
    ],
  );
  const ready = !!snapshot?.hardware?.graphics?.length && !!snapshot.display && !snapshot.scan?.stale;
  const current = ready && cache?.signature === signatureHw;
  const measurement =
    current &&
    Number.isFinite(cache.measurement?.filterFps) &&
    [180, 270, 360].includes(cache.measurement?.recommendedHeight ?? 0)
      ? cache.measurement
      : undefined;
  function rememberHardware(next: RecordLocal) {
    remember(next);
    write(hwKey, next);
  }
  useEffect(() => {
    if (ready && !current)
      rememberHardware({
        signature: signatureHw,
        limitations: [
          ...(!evidence?.gpuMotion ? ['No GPU Motion controls detected'] : []),
          ...(!evidence?.capabilities?.vapoursynth ? ['No VapourSynth bridge detected'] : []),
          ...(!snapshot?.display?.hdrActive ? ['Active HDR unconfirmed'] : []),
        ],
      });
  }, [signatureHw, ready, current]);
  const height = measurement?.recommendedHeight;
  const low = (media?.details.height ?? 1080) <= 576;
  const battery = !!snapshot?.scan?.battery;
  const hdr = ['pq', 'hlg'].includes(media?.details.transfer ?? '');
  const savedProfile = useMemo(
    () =>
      stored.intent
        ? simpleProfile(stored.intent, stored.smart ?? smartDefaults, height, low, battery, hdr)
        : stored,
    [stored, height, low, battery, hdr],
  );
  const modeKey = 'openplayer.analysis.v45';
  const [mode, setMode] = useState<Mode>(() => {
    const value = read<Mode>(modeKey, 'Recommend');
    return modes.includes(value) ? value : 'Recommend';
  });
  type Trial = PickVideo & { generation: number; kind: 'Preview' | 'Applied' | 'Automatic' | 'Customizing' };
  const [trial, setTrial] = useState<Trial>();
  const [previousIssue, markIssue] = useState<number>();
  const decided = useRef<number | undefined>(undefined);
  const [manual, setManual] = useState(() =>
    read<boolean>(key + '.manual', !!read<Library | null>(key, null)),
  );
  const suggestions = useMemo(
    () =>
      snapshot && media?.hasVideo && mode !== 'Disabled'
        ? recommend(snapshot, preset('Original'), smartDefaults, measurement, previousIssue === generation)
        : undefined,
    [snapshot, mode, measurement, previousIssue],
  );
  const currentTrial = trial && trial.generation === generation ? trial : undefined;
  const selected = currentTrial?.profile ?? savedProfile;
  useEffect(() => {
    if (currentTrial?.kind !== 'Preview' || media?.paused || held) return;
    const timer = window.setTimeout(revert, 20000);
    return () => window.clearTimeout(timer);
  }, [currentTrial, media?.paused, held]);
  const manualMotion =
    savedProfile.enabled && (savedProfile.provider === 'motion' || !!savedProfile.motion?.displayMotion);
  function revert() {
    decided.current = generation;
    setTrial(undefined);
  }
  function setAnalysis(next: Mode) {
    if (currentTrial?.kind === 'Automatic' || next === 'Disabled') revert();
    if (next === 'Automatic' && mode !== next && !currentTrial) decided.current = undefined;
    setMode(next);
    write(modeKey, next);
  }
  function tryChoice(choice: PickVideo, kind: Trial['kind']) {
    if (generation === undefined || snapshot?.exclusive || manualMotion || safe || held || !media?.hasVideo)
      return;
    decided.current = generation;
    setTrial({ ...choice, generation, kind });
  }
  const intent: Intent = selected.intent ?? {
    ...basic,
    spatial: selected.motion?.spatial,
    video: selected.smartOn ? 'Smart Enhance' : 'Off',
    smooth:
      selected.provider === 'motion' ? (selected.motion?.multiple === 1 ? 'Custom FPS' : 'Smooth') : 'Off',
    upscale: selected.effects.upscale !== 'off' || selected.effects.scale !== 'off' ? 'Auto' : 'Off',
    fps: (selected.motion?.custom ?? 60000) / 1000,
    convert: isHdr(selected.provider),
    content: selected.preset === 'Custom' ? 'Auto' : selected.preset,
  };
  function simple(change: Partial<Intent>) {
    const next = { ...intent, ...change };
    if (validIntent(next))
      choose(simpleProfile(next, stored.smart ?? smartDefaults, height, low, battery, hdr));
  }
  async function calibrate() {
    const record = await api<Calibration>('calibrate');
    rememberHardware({
      signature: signatureHw,
      limitations: cache.limitations,
      measurement: record,
      verified: 'FFmpeg MCI 720p → 480×270 at 48 fps',
    });
  }
  const enabled = !safe && !snapshot?.exclusive && selected.enabled;
  const provider = selected.provider ?? 'off';
  const motion = useMemo(() => ({ ...motionDefaults, ...selected.motion }), [selected.motion]);
  const [protection, setPolicy] = useState(() => {
    const v = read<string>('openplayer.protection', 'automatic');
    return ['automatic', 'warn', 'manual'].includes(v) ? v : 'automatic';
  });
  function protect(v: string) {
    if (snapshot?.exclusive) return notify('Exit exclusive mode to edit playback protection.');
    if (selected.intent) choose({ ...selected, intent: undefined });
    setPolicy(v);
    write('openplayer.protection', v);
  }
  const [approval, confirmLoad] = useState('');
  const signature = JSON.stringify([
    generation,
    provider,
    motion,
    selected.smartOn,
    selected.smartOnly,
    selected.effects.upscale,
    selected.effects.restore,
    selected.effects.denoise,
    selected.effects.chroma,
    !!selected.effects.sharpen,
    !!selected.effects.deband,
    protection,
    snapshot?.activeIndex,
    snapshot?.revision,
  ]);
  const confirmed = approval === signature;
  const processing = useMemo(
    () => ({
      ...motion,
      managed: !!selected.intent,
      multiple: motion.engine === 'amf' ? 2 : motion.multiple,
      autoRate: motion.engine !== 'amf' && motion.autoRate,
      displayMotion: enabled && motion.displayMotion,
      protection: selected.intent ? 'automatic' : protection,
      confirmed,
    }),
    [enabled, motion, protection, confirmed, selected.intent],
  );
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
  const command = useMemo(
    () => ({ generation, effects: request, processing, bypass: held }),
    [generation, request, processing, held],
  );
  const [sent, ack] = useState<{ command: typeof command; ticket: number }>();
  const raw = snapshot?.enhancement;
  const report =
    raw?.ticket === undefined || (sent?.command === command && raw.ticket === sent.ticket) ? raw : undefined;
  const [loading, busy] = useState(false);
  const [failure, error] = useState('');
  const commands = useRef(Promise.resolve());
  const sequence = useRef(0);
  const lastSmart = useRef(false);
  function send(retry: boolean) {
    if (!native || generation === undefined || !media?.hasVideo || (local && !id)) return;
    const serial = ++sequence.current;
    const args = { ...command, retry, ticket: serial };
    ack({ command, ticket: serial });
    busy(true);
    error('');
    commands.current = commands.current.then(async () => {
      if (sequence.current !== serial) return;
      write(marker, enabled && !held);
      try {
        await api('set_effects', args);
      } catch (err) {
        if (serial !== sequence.current) return;
        error(String(err));
        notify(selected.intent ? 'Could not apply this preset. Check Video settings.' : String(err));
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
    if (report?.reason && enabled && !held && !selected.intent) notify(report.reason);
  }, [report?.reason]);
  useEffect(() => {
    if (!currentTrial || held || loading || generation === undefined) return;
    if (
      (failure && sent?.command === command) ||
      failed(report?.status) ||
      (currentTrial.kind === 'Automatic' &&
        (suggestions?.pressure || suggestions?.stop || snapshot?.scan?.battery || perFile))
    ) {
      markIssue(generation);
      revert();
      notify('Restored previous picture settings after a processing or display change.');
    }
  }, [currentTrial, held, loading, failure, report, suggestions, perFile]);
  useEffect(() => {
    if (
      mode !== 'Automatic' ||
      !suggestions?.stable ||
      !media ||
      media.paused ||
      media.details.seeking ||
      media.details.buffering ||
      !ready ||
      snapshot?.scan?.battery !== false ||
      snapshot?.exporting ||
      held ||
      safe ||
      loading ||
      currentTrial ||
      manual ||
      perFile ||
      savedProfile.enabled ||
      savedProfile.preset !== 'Original' ||
      (local && !id) ||
      decided.current === generation
    )
      return;
    const best = suggestions.candidates[0];
    decided.current = generation;
    if (best.profile.enabled) tryChoice(best, 'Automatic');
  }, [mode, suggestions, loading, held, currentTrial, ready, id, savedProfile]);
  function save(next: Library) {
    if (snapshot?.exclusive) return notify('Exit exclusive mode to edit enhancement profiles.');
    const manualNext = next !== empty && (manual || next.global !== library.global);
    setManual(manualNext);
    write(key + '.manual', manualNext);
    revert();
    if (!write(key, next)) notify('Could not save enhancement preferences');
    set(next);
  }
  function choose(profile: Profile) {
    if (profile.intent && profile.intent === selected.intent) profile = { ...profile, intent: undefined };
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
    choose({ ...selected, smartOnly: false, preset: 'Custom', enabled: true, effects });
  }
  function tuneSmart(next: Smart) {
    const profile = { ...selected, smart: next };
    // Adjusting saved levels must never leave recovery mode or turn the pass on.
    if (perFile && id) save({ ...library, files: { ...library.files, [id]: profile } });
    else save({ ...library, global: profile });
  }
  function toggleSmart() {
    if (selected.intent && !isHdr(provider)) return simple({ video: smartEnabled ? 'Off' : 'Smart Enhance' });
    if (!smartEnabled && isHdr(provider)) return notify('RTX HDR outputs PQ. Smart Enhance needs SDR.');
    const alone = selected.smartOnly || !enabled || selected.preset === 'Original';
    choose({
      ...selected,
      smartOn: !smartEnabled,
      smartOnly: !smartEnabled && alone,
      enabled: !smartEnabled || !alone || provider !== 'off' || motion.displayMotion,
    });
  }
  function usePreset(next: Profile) {
    choose({
      ...next,
      motion: next.preset === 'Original' ? { ...motion, displayMotion: false } : selected.motion,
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
      motion: value === 'motion' ? { ...motion, displayMotion: false } : selected.motion,
      enabled:
        motion.displayMotion || value !== 'off' || !!selected.smartOn || selected.preset !== 'Original',
    });
  }
  function tuneMotion(change: Partial<Motion>) {
    const next = { ...motion, ...change };
    if (!validMotion(next)) return;
    if (change.displayMotion !== undefined) {
      choose({
        ...selected,
        motion: next,
        provider: next.displayMotion && provider === 'motion' ? 'off' : provider,
        enabled:
          next.displayMotion || !!selected.smartOn || selected.preset !== 'Original' || provider !== 'off',
      });
      return;
    }
    const profile = { ...selected, intent: undefined, motion: next };
    if (perFile && id) save({ ...library, files: { ...library.files, [id]: profile } });
    else save({ ...library, global: profile });
  }
  const applied = report?.effective;
  const appliedProvider = applied?.provider ?? 'off';
  const picture =
    !!applied &&
    (!!applied.smart ||
      Object.keys(original).some((k) => applied[k as keyof Effects] !== original[k as keyof Effects]));
  const active = !!applied && (picture || appliedProvider !== 'off');
  const gpuRunning =
    report?.displayMotion?.status === 'Active' || report?.displayMotion?.status === 'Automatically reduced';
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
    enabled && !held && gpuRunning && !active
      ? 'GPU Motion'
      : held || !enabled || !active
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
    mode,
    setAnalysis,
    currentTrial,
    tryChoice,
    revert,
    suggestions,
    manualMotion,
    manual: manual || perFile,
    allowAutomatic: () => {
      setManual(false);
      write(key + '.manual', false);
      decided.current = undefined;
    },
    snapshot,
    library,
    intent,
    simple,
    calibrate,
    measurement,
    ready,
    appliedProvider,
    picture,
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
      confirm('');
      resume(false);
      save(empty);
    },
  };
}
