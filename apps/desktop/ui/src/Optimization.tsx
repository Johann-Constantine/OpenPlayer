import { activeChoice, changeChoice, type Preferences, type Patch, type Snapshot } from './model';
import { profileName, activeDecoder, ScannerAction } from './Diagnostics';

export function Optimization({
  s,
  p,
  patch,
  advanced,
}: {
  s?: Snapshot;
  p: Preferences;
  patch: Patch;
  advanced: boolean;
}) {
  const key = s?.display?.key;
  const scoped = !!key && !!p.overrides[key];
  const choice = activeChoice(p, s);
  const automatic =
    choice.decoder === 'auto-safe' && choice.output === 'auto' && choice.tone === 'auto' && !choice.peak;
  const display = s?.display;
  const software = s?.playback.hasVideo && s.playback.decoderKnown && !s.playback.decoder;
  function scope(enable: boolean) {
    if (!key) return;
    const overrides = { ...p.overrides };
    if (enable) overrides[key] = { decoder: p.decoder, output: p.output, tone: p.tone, peak: p.peak };
    else delete overrides[key];
    patch({ overrides });
  }
  return (
    <>
      <div className="optimization">
        <strong>
          {automatic ? 'Automatic optimization' : 'Manual preferences'} · {scoped ? 'This display' : 'Global'}
        </strong>
        <p>
          {display
            ? [
                display.name,
                display.width + ' × ' + display.height,
                display.refreshHz ? Number(display.refreshHz.toFixed(2)) + ' Hz' : '',
              ]
                .filter(Boolean)
                .join(' · ')
            : 'Waiting for display information'}
        </p>
        {s && (
          <dl>
            <div>
              <dt>Profile</dt>
              <dd>{profileName(s.profile)}</dd>
            </div>
            <div>
              <dt>Video decoding</dt>
              <dd>{s.playback.decoder ? 'Hardware accelerated' : activeDecoder(s.playback)}</dd>
            </div>
            <div>
              <dt>Desktop HDR</dt>
              <dd>
                {display?.hdrSupported === false
                  ? 'Unsupported'
                  : display?.hdrUser == null
                    ? display?.hdrActive
                      ? 'Active'
                      : 'Unknown'
                    : display.hdrUser
                      ? 'Enabled'
                      : 'Disabled'}
              </dd>
            </div>
            <div>
              <dt>Video output</dt>
              <dd>
                {s.hdrOutput == null ? 'Unknown' : s.hdrOutput ? 'HDR requested · unverified' : 'SDR target'}
              </dd>
            </div>
          </dl>
        )}
        <p>
          {s?.plan?.reason} {s?.playback.hasVideo && s.plan?.colorReason}
        </p>
        {software && choice.decoder !== 'sw' && (
          <p>Using software for this video. Your decoder preference is saved.</p>
        )}
        {s?.profileError && (
          <p role="alert">
            {advanced ? s.profileError : 'The new settings could not be applied. Try automatic settings.'}
          </p>
        )}
        {s?.profileError && <ScannerAction retry />}
      </div>
      {advanced ? (
        <>
          <label className="field">
            <span>Use separate settings for this display</span>
            <input
              type="checkbox"
              checked={scoped}
              disabled={!key || (!scoped && Object.keys(p.overrides).length >= 128)}
              onChange={(e) => scope(e.target.checked)}
            />
          </label>
          <p>
            {!key
              ? 'Global settings apply when the display cannot be uniquely identified or is mirrored.'
              : scoped
                ? 'Decoder and color choices here take priority over global settings. Turn off to forget this override.'
                : 'Decoder and color choices apply to all displays without overrides.'}
          </p>
          <label className="field">
            <span>Decoder</span>
            <select
              value={choice.decoder}
              onChange={(e) => patch(changeChoice(p, s, { decoder: e.target.value }))}
            >
              <option value="auto-safe">Automatic (auto-safe)</option>
              <option value="d3d11va">D3D11VA</option>
              <option value="sw">Software</option>
            </select>
          </label>
          <label className="field">
            <span>Color output</span>
            <select
              value={choice.output}
              onChange={(e) => patch(changeChoice(p, s, { output: e.target.value }))}
            >
              <option value="auto">Automatic</option>
              <option value="sdr">SDR only</option>
              <option value="hdr">Prefer HDR when supported</option>
            </select>
          </label>
          <label className="field">
            Tone mapping
            <select value={choice.tone} onChange={(e) => patch(changeChoice(p, s, { tone: e.target.value }))}>
              <option value="auto">Automatic</option>
              <option value="bt.2390">BT.2390</option>
              <option value="spline">Spline</option>
              <option value="hable">Hable</option>
              <option value="reinhard">Reinhard</option>
            </select>
          </label>
          <label className="field">
            HDR peak (nits)
            <input
              key={String(key) + '-' + choice.peak}
              type="number"
              min={100}
              max={10000}
              placeholder="Automatic"
              defaultValue={choice.peak || ''}
              onBlur={(e) => {
                if (e.target.validity.valid) patch(changeChoice(p, s, { peak: Number(e.target.value) }));
                else e.target.value = String(choice.peak || '');
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter') e.currentTarget.blur();
              }}
            />
          </label>
          <p>Leave peak blank for automatic detection. A manual value applies only during HDR output.</p>
          {choice.output === 'hdr' && (
            <p>
              With Windows HDR enabled, allow HDR video even if the display peak is unknown. Other content
              stays in SDR.
            </p>
          )}
        </>
      ) : (
        <label className="field">
          <span>Use hardware acceleration</span>
          <input
            type="checkbox"
            checked={choice.decoder !== 'sw'}
            onChange={(e) => patch(changeChoice(p, s, { decoder: e.target.checked ? 'auto-safe' : 'sw' }))}
          />
        </label>
      )}
      {!automatic && (
        <button
          className="small"
          onClick={() =>
            patch(changeChoice(p, s, { decoder: 'auto-safe', output: 'auto', tone: 'auto', peak: 0 }))
          }
        >
          Restore automatic settings
        </button>
      )}
      {advanced && Object.keys(p.overrides).length > 0 && (
        <button className="small" onClick={() => patch({ overrides: {} })}>
          Forget all display overrides ({Object.keys(p.overrides).length})
        </button>
      )}
    </>
  );
}
