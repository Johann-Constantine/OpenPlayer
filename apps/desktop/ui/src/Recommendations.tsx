import { useState } from 'react';
import { choices, type useEnhancements } from './enhancements';
import { objectives, modes, type Goal, type Mode } from './recommend';
type Props = {
  state: ReturnType<typeof useEnhancements>;
  onCompare: () => Promise<void>;
  customize: () => void;
};

export function Recommendations({ state: s, onCompare, customize }: Props) {
  const [goal, setGoal] = useState<Goal>();
  const plan = s.suggestions,
    t = s.currentTrial;
  const snap = s.snapshot,
    p = snap?.playback,
    v = p?.details,
    a = snap?.analysis;
  const choice = plan?.candidates.find((c) => c.name === (goal ?? t?.name)) ?? plan?.candidates[0];
  const active = choice && choice.name === t?.name ? t : undefined;
  const candidate = active ?? choice,
    e = candidate?.profile.effects;
  const passes =
    e && candidate
      ? [
          e.upscale !== 'off' && choices.upscale[e.upscale],
          e.scale !== 'off' && choices.scale[e.scale],
          e.chroma !== 'off' && choices.chroma[e.chroma] + ' chroma',
          e.deband > 0 && 'Deband ' + e.deband,
          e.denoise && 'Bilateral cleanup',
          candidate.profile.smartOn && 'Smart Enhance ' + candidate.profile.smart?.intensity,
        ]
          .filter(Boolean)
          .join(' · ')
      : '';
  const blocked = s.manualMotion || s.held || s.safe || !!snap?.exclusive;
  return (
    <section className="enhance recommendation" aria-label="Recommended for this video">
      <h4>Recommended for this video</h4>
      <label className="field">
        Auto Enhance
        <select
          aria-label="Auto Enhance"
          value={s.mode}
          onChange={(ev) => s.setAnalysis(ev.target.value as Mode)}
        >
          {modes.map((x) => (
            <option key={x}>{x}</option>
          ))}
        </select>
      </label>
      {s.mode !== 'Disabled' &&
        (!plan || !candidate ? (
          <p>Open a video to see suggestions.</p>
        ) : (
          <>
            <p>
              {v?.height ? v.height + 'p' : 'Video'} · {v?.codec?.toUpperCase()} · {v?.fps?.toFixed(3) ?? '—'}{' '}
              fps · {v?.transfer || 'Unknown transfer'}
              <br />
              {a?.bitrate
                ? (a.bitrate / 1e6).toFixed(2) +
                  ' Mbps video · ' +
                  (a.reportedRate ? 'reported' : a.rateSamples ? 'sample mean' : 'rolling estimate')
                : 'Video bitrate unknown'}
              <br />
              {snap?.hardware?.graphics?.[snap.rendererIndex ?? -1]?.name ?? 'Renderer unconfirmed'} ·{' '}
              {p?.decoder || snap?.requestedDecoder}
            </p>
            <p>
              {a?.metrics && a.cuts < 2 ? 'Sampled · ' + a.samples + ' frames' : 'Preliminary · metadata'}
              <br />
              {plan.signals.join(' · ')}
            </p>
            <label className="field">
              Configuration
              <select
                aria-label="Recommended configuration"
                value={candidate.name}
                onChange={(ev) => setGoal(ev.target.value as Goal)}
              >
                {plan.candidates.map((c, i) => (
                  <option key={c.name} value={c.name}>
                    {c.name}
                    {!i ? ' · best fit' : ''}
                  </option>
                ))}
              </select>
            </label>
            <p>
              <strong>{passes || 'Original picture'}</strong> · {candidate.cost}
              <br />
              {candidate.why.join(' · ')}
            </p>
            <div className="presets">
              <button className="small" disabled={blocked} onClick={() => s.tryChoice(candidate, 'Applied')}>
                Apply
              </button>
              <button className="small" disabled={blocked} onClick={() => s.tryChoice(candidate, 'Preview')}>
                Preview
              </button>
              <button
                className="small"
                disabled={
                  !active || blocked || !p?.paused || !s.picture || !s.report || s.status === 'Loading'
                }
                onClick={onCompare}
              >
                Compare
              </button>
              <button
                className="small"
                disabled={blocked}
                onClick={() => {
                  s.tryChoice(candidate, 'Customizing');
                  customize();
                }}
              >
                Customize
              </button>
              {t && (
                <button className="small" onClick={s.revert}>
                  Restore previous configuration
                </button>
              )}
            </div>
            {t && (
              <p role="status">
                {t.kind} · {t.name} · {s.status}
              </p>
            )}
            {blocked ? (
              <p>
                {s.manualMotion
                  ? 'Turn off manual Motion first.'
                  : 'Exit bypass, recovery or exclusive mode to preview.'}
              </p>
            ) : (
              <p>
                Preview for 20 seconds or pause to compare with Original. Apply keeps this picture for the
                open video. Custom edits save to your profile.
              </p>
            )}
            {s.mode === 'Automatic' && (
              <p>
                {s.manual
                  ? 'Saved manual settings take priority.'
                  : 'Applies once after stable samples on AC power. Motion stays manual.'}
              </p>
            )}
            {s.mode === 'Automatic' &&
              s.manual &&
              !s.perFile &&
              !s.selected.enabled &&
              s.selected.preset === 'Original' && (
                <button className="small" onClick={s.allowAutomatic}>
                  Allow automatic adjustments over Original
                </button>
              )}
            <details className="generation">
              <summary>View details</summary>
              <p>
                {objectives[candidate.name]} · Keeps decoder and HDR policy. No frame generation. Captures
                cannot show scanout, display HDR or temporal processing.
              </p>
              <p>
                {a?.profile} {a?.level}{' '}
                {a?.dolbyVisionLevel != null && 'Dolby Vision level ' + a.dolbyVisionLevel} ·{' '}
                {v?.depth ?? '—'} bit · {a?.format} · {a?.matrix} · {v?.primaries} · {a?.range} ·{' '}
                {a?.interlaced == null ? 'Field order unknown' : a.interlaced ? 'Interlaced' : 'Progressive'}
                <br />
                {a?.bitrate ? (a.bitrate / 1e6).toFixed(2) + ' Mbps' : 'Bitrate unknown'} ·{' '}
                {plan.bpp?.toFixed(3) ?? '—'} bits/pixel/frame · DAR {a?.aspect?.toFixed(3) ?? '—'} · PAR{' '}
                {a?.par?.toFixed(3) ?? '—'} · {a?.rotation ?? 0}°<br />
                {a?.fit.join(' × ')} · {a?.ratios.map((n) => n.toFixed(2) + '×').join(' / ')} ·{' '}
                {a?.analysisUs ?? 0} µs sample analysis{a?.maxCll ? ' · MaxCLL ' + a.maxCll + ' nits' : ''}
                {a?.maxFall ? ' · MaxFALL ' + a.maxFall + ' nits' : ''}
              </p>
            </details>
          </>
        ))}
    </section>
  );
}
