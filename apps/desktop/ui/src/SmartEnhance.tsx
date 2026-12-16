import { RotateCcw, Sparkles } from 'lucide-react';
import { smartDefaults, type Smart, type useEnhancements } from './enhancements';

const controls: [keyof Smart, string, string][] = [
  ['intensity', 'Overall intensity', 'Blend with the original picture. Zero bypasses the entire pass.'],
  ['detail', 'Sharpening', 'Bring out fine lines without moving their edges.'],
  ['threshold', 'Detail threshold', 'Ignore small changes in brightness, including light noise.'],
  ['radius', 'Sampling radius', 'Increase for broader detail. Strong edges use a shorter distance.'],
  ['texture', 'Texture sensitivity', 'Reduce sharpening in low-variance, flat areas.'],
  ['edges', 'Edge protection', 'Reduce halos near sharp changes in brightness.'],
  ['dark', 'Dark detail', 'Give dim textures an extra sharpening boost.'],
  ['saturation', 'Adaptive saturation', 'Enrich muted colors and preserve vivid hues.'],
  ['contrast', 'Midtone contrast', 'Deepen darker midtones and lift brighter ones.'],
  ['luminance', 'Luminance', 'Shift midtone brightness while anchoring black and white.'],
  ['shadows', 'Shadow protection', 'Keep deep shadows close to the source.'],
  ['highlights', 'Highlight protection', 'Preserve detail near white.'],
];

export function SmartEnhance({ state: s }: { state: ReturnType<typeof useEnhancements> }) {
  return (
    <div className="smart-tuning">
      <div className="smart-heading">
        <Sparkles aria-hidden="true" />
        <strong>OpenPlayer Smart Enhance</strong>
        <button className="small" onClick={() => s.tuneSmart(smartDefaults)} aria-label="Reset Smart Enhance">
          <RotateCcw /> Reset
        </button>
      </div>
      <p>
        OpenPlayer’s adaptive detail and color filter for SDR. Adjustments are saved{' '}
        {s.perFile ? 'for this file' : 'globally'} even while off.
      </p>
      <label className="field">
        Enable Smart Enhance
        <input type="checkbox" checked={s.smartEnabled} onChange={s.toggleSmart} />
      </label>
      <p role="status">{s.smartDescription}</p>
      <label className="field">
        Only for this file
        <input type="checkbox" checked={s.perFile} disabled={!s.id} onChange={s.override} />
      </label>
      {controls.map(([k, name, hint]) => (
        <label key={k} className="smart-slider">
          <span>
            {name}
            <b aria-hidden="true">{s.smart[k]}</b>
          </span>
          <input
            aria-label={name}
            aria-describedby={'hint-' + k}
            type="range"
            min={k === 'luminance' ? -50 : 0}
            max={k === 'luminance' ? 50 : 100}
            value={s.smart[k]}
            onChange={(ev) => s.tuneSmart({ ...s.smart, [k]: ev.target.valueAsNumber })}
          />
          <small id={'hint-' + k}>{hint}</small>
        </label>
      ))}
      <p>Pause and open Video &amp; shader profile to compare. Saved profiles include these adjustments.</p>
    </div>
  );
}
