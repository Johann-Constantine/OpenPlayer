import type { Snapshot } from './model';
import type { Profile, Smart, Calibration } from './enhancements';

export type Analysis = {
  profile?: string;
  level?: string;
  dolbyVisionLevel?: number;
  maxFall?: number;
  stable?: boolean;
  bitrate?: number;
  reportedRate?: number;
  rollingRate?: number;
  rateSamples?: number;
  format?: string;
  aspect?: number;
  par?: number;
  matrix?: string;
  range?: string;
  interlaced?: boolean;
  rotation: number;
  maxCll?: number;
  peak?: number;
  estimatedFps?: number;
  source?: number[];
  crop: number[];
  fit: number[];
  ratios: number[];
  samples: number;
  cuts: number;
  analysisUs: number;
  attempts: number;
  metrics?: Record<
    | 'flat'
    | 'edges'
    | 'texture'
    | 'sharp'
    | 'block'
    | 'steps'
    | 'halos'
    | 'dark'
    | 'black'
    | 'white'
    | 'variation',
    number
  >;
};
export const modes = ['Disabled', 'Recommend', 'Automatic'] as const;
export type Mode = (typeof modes)[number];
export const objectives = {
  Recommended: 'Balance detail and cost',
  Natural: 'Keep texture and grain',
  'Maximum Detail': 'Reconstruct fine detail',
  Performance: 'Limit GPU work',
  Original: 'Keep the source and display mapping',
};
export type Goal = keyof typeof objectives;
export type PickVideo = { name: Goal; profile: Profile; cost: string; why: string[] };
export const failed = (s?: string) =>
  !!s &&
  /failed|unsupported|reduced|protection|confirmation required|overload|automatically disabled/i.test(s);

// Bits per pixel per source frame are only a pressure signal. Require
// repeat measurements or a stream declaration before adjusting thresholds.
export function compression(s: Snapshot) {
  const v = s.playback.details,
    a = s.analysis,
    fps = v.fps || 0;
  const pixels = (v.width || 0) * (v.height || 0);
  const bpp = a?.bitrate && fps && pixels ? a.bitrate / (pixels * fps) : undefined;
  const precise = (v.depth ?? 0) >= 10 || /main.?10|high.?10/i.test(a?.profile || '');
  const rich = /444|422|rgb/i.test(a?.format || '');
  const boundary =
    (/hevc|h265|av1|vp9/i.test(v.codec ?? '') ? 0.035 : 0.06) * (rich ? 1.3 : 1) * (precise ? 1.1 : 1);
  const trusted = !!a?.reportedRate || (a?.rateSamples ?? 0) >= 2;
  const lean = trusted && !!bpp && bpp < boundary;
  const m = a && a.samples >= 3 && a.cuts < 2 ? a.metrics : undefined;
  const artifacts = m && (m.block > 0.18 || (m.steps > 0.006 && m.flat > 0.4));
  const assessment =
    !trusted || !bpp
      ? 'Uncertain'
      : lean && artifacts
        ? 'Tight budget with visible patterns'
        : lean
          ? 'Low bit budget · quality uncertain'
          : artifacts
            ? 'Possible artifacts'
            : 'No strong rate pressure';
  const reason = bpp
    ? [bpp.toFixed(4) + ' bits/pixel/frame', v.codec, a?.profile, a?.format, assessment]
        .filter(Boolean)
        .join(' · ')
    : 'Video rate or source cadence unavailable';
  return { bpp, lean, assessment, reason, precise };
}
// Ordinal preferences, never quality percentages. All routes here are spatial only.
// Decoder and color policy remain under the display planner's control.
export function recommend(s: Snapshot, base: Profile, smart: Smart, cal?: Calibration, priorFailure = false) {
  const p = s.playback,
    v = p.details,
    a = s.analysis,
    r = s.enhancement;
  const index = s.rendererIndex ?? -1,
    g = s.hardware?.graphics?.[index],
    b = s.scan?.budgets?.[index] ?? r?.memory;
  const free = b ? Math.max(0, b[0] - b[1]) / 2 : undefined;
  const fps = v.fps || a?.estimatedFps || 0;
  const interval = 1000 / Math.max(1, fps * v.speed);
  const pressure = !!r?.percentiles && r.samples >= 8 && r.percentiles[1] > interval * 0.72;
  const hdr = ['pq', 'hlg'].includes(v.transfer ?? '') || v.primaries === 'bt.2020' || s.hdrOutput;
  const sdr = ['bt.1886', 'srgb', 'gamma2.2', 'gamma2.4', 'bt.709', 'bt.601', 'gamma2.8'].includes(
    v.transfer ?? '',
  );
  const pixels = (v.width ?? 0) * (v.height ?? 0);
  const area = Math.max(pixels, (a?.fit[0] || 0) * (a?.fit[1] || 0));
  const reserve = Math.max(96, (area * 48) / 1048576);
  const stop = hdr
    ? 'Preserve HDR or wide-gamut display mapping.'
    : !sdr
      ? 'Unknown transfer. Keep the display profile.'
      : !pixels || !a || !a.fit.every((n) => n > 0)
        ? 'Waiting for presentation geometry.'
        : !g || g.remote || g.software || s.scan?.stale || !s.display
          ? 'Waiting for a verified local renderer and display.'
          : s.exclusive
            ? 'Exclusive playback.'
            : a.interlaced
              ? 'Keep deinterlacing and field order intact.'
              : priorFailure || failed(r?.status) || s.profileError
                ? 'Processing issue detected. Keep Original for this file.'
                : pressure
                  ? 'GPU frame times are close to the playback deadline.'
                  : free != null && free < reserve
                    ? 'Low GPU memory headroom.'
                    : '';
  const heavyDecode =
    !p.decoder &&
    (!p.decoderKnown ||
      !s.hardware?.physicalCores ||
      s.hardware.physicalCores < 6 ||
      pixels * fps > 60e6 ||
      (cal?.filterFps ?? 48) < 48);
  const hybrid = s.display?.adapterIndex != null && index !== s.display.adapterIndex;
  const fast = fps * v.speed >= 49 || fps * v.speed > (s.display?.refreshHz || 60) + 1;
  const tight =
    s.scan?.battery !== false || free == null || free < 2 * reserve || heavyDecode || fast || !fps;
  const strong =
    !tight &&
    !g?.integrated &&
    g?.featureLevel !== null &&
    g?.dedicatedMib >= 2048 &&
    free != null &&
    free > reserve * (hybrid ? 6 : 4) &&
    !pressure;
  const ratio = Math.min(...(a?.ratios ?? [1, 1]));
  const enlarge = ratio > 1.01,
    down = ratio < 0.99;
  const { bpp, lean, precise, reason } = compression(s);
  const m = a && a.samples >= 3 && a.cuts < 2 ? a.metrics : undefined;
  const line = !!m && m.flat > 0.64 && m.edges > 0.012 && m.texture < 0.085;
  const grain = !!m && m.texture > 0.17;
  const sharp = !!m && (m.sharp > 13 || m.halos > 0.002 || m.edges > 0.115);
  const clipped = !!m && (m.black > 0.25 || m.white > 0.09);
  const dark = !!m && m.dark > 0.58;
  const blocks = !!m && m.block > (lean ? 0.18 : 0.32);
  const band = !!m && m.steps > 0.006 && m.flat > 0.4;
  const soft = !!m && m.sharp < 5 && m.edges < 0.035 && m.flat < 0.86;
  const protect = sharp || grain || fast || clipped || (!!m && m.variation > 32);
  const sub = /420|422|nv12|p010|p016/i.test(a?.format ?? '');
  const signals = [
    stop,
    bpp && reason,
    precise && 'Preserve fine gradient precision',
    !m
      ? 'Content uncertain'
      : line
        ? 'Possible animation or graphics'
        : m.flat < 0.42
          ? 'Possible live action'
          : 'Mixed texture · style uncertain',
    sharp && 'Already sharp or strong edge halos',
    grain && 'Texture, noise or film grain',
    blocks && 'Periodic block edges',
    band && 'Possible banding',
    dark && 'Dark scene',
    clipped && 'Large black or white areas',
    soft && 'Soft edges',
    m && m.variation > 32 && 'Large scene variation',
    a && a.cuts > 0 && 'Possible cuts',
    fast && 'High frame rate',
    g?.vendorId === 0x10de &&
      r?.provider?.capabilities?.d3d11vpp &&
      p.decoder === 'd3d11va' &&
      enlarge &&
      'NVIDIA renderer · check RTX eligibility manually',
    s.scan?.battery == null && 'Power source unknown',
    a?.estimatedFps &&
      v.fps &&
      Math.abs(a.estimatedFps - v.fps) > 1 &&
      'Cadence differs from nominal · VFR possible',
    s.scan?.battery && 'Battery power',
    heavyDecode && 'Limited or unknown decode headroom',
    hybrid && 'Display and renderer differ',
    free == null ? 'GPU budget unknown' : Math.floor(free) + ' MiB processing allowance',
  ].filter(Boolean) as string[];
  const candidates = (Object.keys(objectives) as Goal[])
    .map((name) => {
      const original = name === 'Original',
        max = name === 'Maximum Detail',
        natural = name === 'Natural',
        perf = name === 'Performance';
      const effects = { ...base.effects },
        profile: Profile = { ...base, effects };
      const why: string[] = [];
      if (sharp) why.push('Strong edges raise the risk of sharpening halos');
      if (grain) why.push('Preserve texture and possible grain');
      if (tight && (enlarge || down)) why.push('Limited processing headroom');
      if (precise && band) why.push('Use a lighter pass on high precision gradients');
      let load = 0;
      if (!original && !stop) {
        if (down || enlarge) {
          effects.scale =
            perf || (tight && enlarge) ? 'bicubic' : max && enlarge && !protect ? 'lanczos' : 'spline36';
          why.push(down ? 'Filter fine detail when shrinking' : 'Scale to the fitted video area');
          load++;
        }
        if (!tight && !perf && m) {
          if ((band || blocks) && !grain) {
            effects.deband = natural || dark || sharp || precise ? 12 : band ? 24 : 16;
            why.push(
              band
                ? 'Light debanding for visible steps'
                : lean
                  ? 'Low video bit budget and periodic block edges'
                  : 'Periodic block edges in sampled frames',
            );
            load++;
          }
          if (!natural && !protect && !dark) {
            if (line && strong && ratio > 1.2 && !blocks) {
              effects.upscale = 'small';
              why.push('Anime4K S for enlarged contours');
              load += 3;
            } else if (max && strong && soft && sub && ratio > 1.3 && !blocks) {
              effects.upscale = 'fsrcnn';
              why.push('FSRCNNX for enlarged luma detail');
              load += 4;
            } else if (line && sub && !blocks) {
              effects.chroma = strong ? 'krig' : 'spline36';
              why.push('Reconstruct subsampled color edges');
              load += strong ? 2 : 1;
            } else if (soft && !blocks && !band && !down) {
              profile.smartOn = true;
              profile.smart = { ...smart, intensity: max ? 36 : 22, detail: 26, saturation: 12 };
              why.push('Subtle Smart Enhance for soft detail');
              load += 2;
            } else if (blocks && lean && strong && !band && m.texture < 0.07) {
              effects.denoise = true;
              why.push('Bilateral cleanup for block patterns with little texture');
              load += 2;
            }
          }
        }
      }
      if (load) {
        profile.enabled = true;
        profile.preset = 'Custom';
      }
      if (!load) why.push(stop || 'No clear benefit from extra processing.');
      // Prefer the least intrusive useful chain. Do not reward redundant or empty passes.
      const priority = original
        ? stop || (!enlarge && !down && ((protect && !band) || tight || !m))
          ? 0
          : 5
        : !load
          ? 10
          : tight
            ? perf
              ? 1
              : 4
            : protect || down
              ? natural
                ? 1
                : 3
              : name === 'Recommended'
                ? 1
                : natural
                  ? 3
                  : max
                    ? 2
                    : 4;
      return {
        priority,
        choice: {
          name,
          profile,
          cost: load >= 4 ? 'High' : load >= 2 ? 'Moderate' : load ? 'Light' : 'No extra passes',
          why,
        },
      };
    })
    .sort((a, b) => a.priority - b.priority)
    .map((x) => x.choice);
  return { candidates, signals, stable: !!m && a?.stable !== false && !stop, stop, bpp, pressure };
}
