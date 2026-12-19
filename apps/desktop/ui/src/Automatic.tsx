import { useState, useRef } from 'react';
import {
  read,
  write,
  api,
  activeChoice,
  changeChoice,
  type Preferences,
  type Patch,
  type Snapshot,
} from './model';
import { preset, simpleOptions, type useEnhancements } from './enhancements';
import { LoadWarning, Spatial, MotionRoute } from './Processing';
import { ScannerAction, type Sample } from './Diagnostics';

type State = ReturnType<typeof useEnhancements>;
type Props = { s?: Snapshot; state: State };
type Package = { id: string; url: string; size: number; status: string };
const yes = (value?: boolean | null) => (value == null ? 'Unknown' : value ? 'Yes' : 'No');

export function Components({ s, state }: Props) {
  const container = useRef<HTMLDetailsElement>(null);
  const [failed, setFailed] = useState('');
  const [copyStatus, setCopyStatus] = useState('');
  const [items, update] = useState<Package[]>([]);
  const [busy, work] = useState('');
  const [message, say] = useState('');
  const provider = s?.enhancement?.provider;
  const caps = provider?.capabilities;
  function dependency(index: number, engine: string) {
    const gpu = s?.hardware?.graphics;
    if (caps?.vapoursynth === false) return 'Missing dependency · install playback update';
    if (index === 0 && gpu?.length && !gpu.some((g) => g.vendorId === 0x10de && !g.software && !g.remote))
      return 'Hardware unsupported · NVIDIA required';
    if (provider?.engine?.includes(engine)) {
      if (provider.status === 'Active' && provider.measuredFps)
        return 'Ready · measured ' + provider.measuredFps.toFixed(2) + ' fps';
      if (provider.status === 'Failed' || provider.status === 'Automatically disabled')
        return 'Initialization failed · ' + provider.reason;
    }
    if (!provider?.externalOptIn?.[index])
      return index === 2
        ? 'External installation · verify model rights'
        : 'Missing dependency or restart required';
    if (index === 0 && !gpu?.some((g) => g.opticalFlowApi))
      return 'Verification pending · check NVIDIA optical flow driver';
    if (index === 2 && !gpu?.some((g) => g.vulkan)) return 'Verification pending · check Vulkan driver';
    return 'Verification pending · select engine for a live test';
  }
  async function run(action: string, component = '') {
    if (action === 'cancel') {
      await api('components', { action, component }).catch(() => say('Could not cancel.'));
      return;
    }
    setFailed('');
    setCopyStatus('');
    work(action);
    say('');
    try {
      const result = await api<Package[]>('components', { action, component });
      update(Array.isArray(result) ? result : []);
      if (action !== 'list')
        say(
          component.startsWith('mpv')
            ? 'Restart OpenPlayer to apply the runtime selection. Your previous installation is retained.'
            : 'Restart OpenPlayer to apply host and plugin changes. Verify the engine with a short SDR clip.',
        );
    } catch (e) {
      if (container.current) container.current.open = true;
      setFailed(component || action);
      say(String(e));
    } finally {
      work('');
    }
  }
  return (
    <details
      ref={container}
      className="generation"
      onToggle={(e) => {
        if (e.currentTarget.open && !items.length && !busy && !failed) void run('list');
      }}
    >
      <summary>Manage optional components</summary>
      <p>
        Install for this account only. The playback update adds GPU Motion controls. Hardware support is
        checked separately.
      </p>
      {items.map((p) => (
        <div key={p.id} className="component-item">
          <strong>
            {p.id.startsWith('mpv')
              ? 'Playback engine · GPU Motion'
              : p.id.startsWith('vs')
                ? 'VapourSynth + MVTools'
                : 'NVIDIA Optical Flow plugin'}{' '}
            · {p.status}
          </strong>
          <p>
            {(p.size / 1048576).toFixed(1)} MiB ·{' '}
            {p.id.startsWith('vs')
              ? 'Python 3.12 · VS4 R82 · MVTools 29 from NuGet, GitHub and PyPI'
              : p.url.split('/').slice(3, 5).join('/') + ' on GitHub'}{' '}
            · SHA-256 checked
          </p>
          {p.id.startsWith('flow') && (
            <p>
              Includes the portable VapourSynth + MVTools host above (up to 46.8 MiB extra). Requires NVIDIA
              optical flow. Optical flow driver detected ·{' '}
              {s?.hardware?.graphics?.some((g) => g.opticalFlowApi) ? 'Yes' : 'Unconfirmed'}
            </p>
          )}
          <div className="presets">
            <button className="small" disabled={!!busy} onClick={() => run('install', p.id)}>
              {p.status === 'Disabled'
                ? 'Enable'
                : ['Available', 'Missing'].includes(p.status)
                  ? 'Install'
                  : 'Verify & repair'}
            </button>
            {['Installed', 'Verified'].includes(p.status) && (
              <button className="small" disabled={!!busy} onClick={() => run('disable', p.id)}>
                {p.id.startsWith('mpv') ? 'Roll back' : 'Disable'}
              </button>
            )}
            {p.status !== 'Available' && (
              <button className="small" disabled={!!busy} onClick={() => run('remove', p.id)}>
                Remove
              </button>
            )}
          </div>
        </div>
      ))}
      {busy === 'install' && (
        <button className="small" onClick={() => run('cancel')}>
          Cancel installation
        </button>
      )}
      <p role="status">{busy ? 'Checking components…' : message.split('\n')[0]}</p>
      {!busy && failed && (
        <details open>
          <summary>Technical information</summary>
          <p style={{ whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' }}>{message}</p>
          <button
            className="small"
            onClick={async () => {
              const report = [
                'OpenPlayer component verification',
                failed,
                s?.playback.version || 'Unknown player',
                'VapourSynth bridge ' + yes(caps?.vapoursynth),
                'GPU Motion controls ' + yes(provider?.gpuMotion),
                ...message.split('\n'),
              ]
                .filter(
                  (line) =>
                    line.length <= 260 &&
                    !/[\\/@?=%\u0000-\u001f]/.test(line) &&
                    !/(?:password|secret|token|bearer|OP1\.)/i.test(line),
                )
                .slice(0, 14)
                .join('\n');
              try {
                await navigator.clipboard.writeText(report);
                setCopyStatus('Installation report copied');
              } catch {
                setCopyStatus('Clipboard unavailable');
              }
            }}
          >
            Copy installation report
          </button>
          <span role="status">{copyStatus}</span>
          <p>
            For a missing Microsoft runtime, use the signed x64 redistributable and retry Verify &amp; repair.
          </p>
          <button
            className="small"
            onClick={() =>
              void navigator.clipboard.writeText('https://aka.ms/vs/17/release/vc_redist.x64.exe')
            }
          >
            Copy Microsoft installer link
          </button>
        </details>
      )}
      <p>Loaded player · {s?.playback.version || 'Unavailable'}</p>
      <dl>
        {[
          ['FFmpeg Motion', yes(caps?.minterpolate)],
          ['GPU Motion controls', yes(provider?.gpuMotion)],
          ['VapourSynth bridge', yes(caps?.vapoursynth)],
          ['Built-in shaders', 'Included'],
          ['AMF filter', yes(caps?.amfFrc)],
          ['NVIDIA Optical Flow · CUDA + VS4', dependency(0, 'NVIDIA Optical Flow')],
          ['MVTools · VS4', dependency(1, 'MVTools')],
          ['RIFE · Vulkan + SCDetect + model 23', dependency(2, 'RIFE')],
          ['TensorRT / NvOFFRUC', 'No integrated provider'],
        ].map(([name, value]) => (
          <div key={name}>
            <dt>{name}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      <p>
        External plugins execute code in the player. Use trusted installations only. See
        docs/frame-generation.md for requirements.
      </p>
      {state.provider === 'motion' && (
        <button className="small" onClick={() => state.simple({ smooth: 'Smooth' })}>
          Use automatic Motion
        </button>
      )}
    </details>
  );
}

export function Automatic({ s, state, p, patch }: Props & { p: Preferences; patch: Patch }) {
  const [busy, work] = useState(false);
  const [message, say] = useState('');
  const i = state.intent;
  const choice = activeChoice(p, s);
  const m = state.measurement;
  const r = state.report;
  const names = {
    quality: 'Quality preset',
    content: 'Content profile',
    video: 'Video enhancement',
    upscale: 'Upscaling',
    smooth: 'Motion',
  };
  const failed =
    !!s?.profileError ||
    [
      'Failed',
      'Unsupported',
      'Unsupported input',
      'Unavailable',
      'Automatically disabled',
      'Memory protection',
    ].includes(r?.provider?.status || '') ||
    ['Failed', 'Unsupported', 'Memory protection'].includes(state.status);
  const needs =
    r?.status === 'Confirmation required' ||
    r?.provider?.status === 'Confirmation required' ||
    r?.displayMotion?.status === 'Confirmation required';
  const reason = r?.provider?.reason || r?.reason || r?.displayMotion?.reason;
  const missing = /requires trusted|lacks|installation|VapourSynth|requires a trusted|OPENPLAYER_ENABLE/.test(
    reason ?? '',
  );
  const hdr = !!s?.display?.hdrActive;
  const disabled = !!s?.exclusive;
  return (
    <div className="enhance">
      <h4>Optimize for my PC</h4>
      <p>
        Automatic protection · A short, local motion test uses generated 720p video. Pause playback first.
      </p>
      <div className="presets">
        <button
          className="small"
          disabled={busy || !state.ready || disabled}
          onClick={async () => {
            work(true);
            say('');
            try {
              await state.calibrate();
            } catch (e) {
              say(String(e));
            } finally {
              work(false);
            }
          }}
        >
          {busy ? 'Measuring…' : m ? 'Recalibrate' : 'Optimize for my PC'}
        </button>
        <ScannerAction />
      </div>
      {message && <p role="status">{message}</p>}
      {m && (
        <p>
          CPU test · {m.filterFps.toFixed(1)} fps filter timing · {Math.round(m.elapsedMs)} ms for 2 seconds ·{' '}
          {m.drops ?? 'Unknown'} drops. CPU {m.cpuPercent?.toFixed(1) ?? '—'}% · {m.workingMib ?? '—'} MiB
          process memory. Legacy CPU speed estimate at {m.recommendedHeight}p.
        </p>
      )}
      <h4>Picture and motion</h4>
      {!state.selected.intent && state.enabled && (
        <p>Manual profile in use. Changing an option here switches this profile to automatic processing.</p>
      )}
      {disabled && <p>Optional processing is suspended in exclusive mode.</p>}
      {(Object.keys(names) as (keyof typeof names)[]).map((k) => (
        <label className="field" key={k}>
          {names[k]}
          <select
            disabled={disabled}
            aria-label={names[k]}
            value={i[k]}
            onChange={(e) => state.simple({ [k]: e.target.value })}
          >
            {simpleOptions[k].map((x) => (
              <option key={x}>{x}</option>
            ))}
          </select>
        </label>
      ))}
      {i.smooth !== 'Off' && <MotionRoute state={state} />}
      {i.smooth !== 'Off' && <Spatial value={i.spatial} change={(spatial) => state.simple({ spatial })} />}
      {i.smooth === 'Custom FPS' && (
        <label className="field">
          Target FPS
          <input
            key={i.fps}
            type="number"
            min={24}
            max={360}
            step={0.001}
            defaultValue={i.fps}
            onBlur={(e) => {
              if (e.target.validity.valid && e.target.value) state.simple({ fps: e.target.valueAsNumber });
              else e.target.value = String(i.fps);
            }}
            onKeyDown={(e) => {
              if (e.key === 'Enter') e.currentTarget.blur();
            }}
          />
        </label>
      )}
      <label className="field">
        HDR
        <select
          aria-label="HDR"
          disabled={disabled}
          value={i.convert ? 'enhance' : choice.output === 'sdr' ? 'sdr' : 'auto'}
          onChange={(e) => {
            patch(changeChoice(p, s, { output: e.target.value === 'sdr' ? 'sdr' : 'auto' }));
            state.simple({ convert: e.target.value === 'enhance' });
          }}
        >
          <option value="auto">Automatic</option>
          <option value="sdr">Disabled</option>
          <option value="enhance" disabled={s?.display?.hdrSupported === false}>
            Enhance SDR
          </option>
        </select>
      </label>
      {i.convert && (
        <p>
          {s?.display?.hdrSupported === false
            ? 'RTX HDR requires full application HDR on this display.'
            : !hdr
              ? 'Enable Windows HDR on this display first.'
              : i.smooth !== 'Off'
                ? 'Motion has priority. Turn Motion off to request RTX HDR.'
                : 'Requests RTX Video HDR on compatible NVIDIA systems. SDR filters pause during conversion.'}
        </p>
      )}
      {i.smooth !== 'Off' && (
        <p>
          {i.smooth === 'Custom FPS'
            ? 'Uses your target when the display can show it.'
            : 'Checks compatible GPU timing near ' +
              (i.smooth === 'Smooth' ? '2×' : '3×') +
              ' the source rate.'}{' '}
          CPU interpolation requires manual selection.
        </p>
      )}
      <div className="path-status">
        <strong>
          {!s?.playback.hasVideo
            ? 'Ready for your next video'
            : needs
              ? 'Confirm higher processing load'
              : failed
                ? 'Some processing is paused'
                : state.status}
        </strong>
        {failed ? (
          <>
            <p>
              {missing
                ? 'This option needs another component.'
                : state.provider === 'motion'
                  ? 'Motion could not start with this video or display. Try a lower rate or the playback update below.'
                  : 'The selected effect needs a different signal or more processing capacity.'}
            </p>
            <div className="presets">
              <button
                className="small"
                onClick={() =>
                  state.simple({
                    smooth: state.provider === 'motion' ? 'Smooth' : 'Off',
                    convert: false,
                    quality: 'Performance',
                  })
                }
              >
                Use alternative
              </button>
              <button className="small" onClick={state.retry}>
                Retry
              </button>
              <button className="small" onClick={() => state.usePreset(preset('Original'))}>
                Cancel
              </button>
            </div>
          </>
        ) : (
          <p>{r?.route || 'Your preferences are saved locally.'}</p>
        )}
        {needs && <LoadWarning state={state} />}
        {(reason || r?.route || s?.profileError) && (
          <details>
            <summary>Processing details</summary>
            <p>
              {r?.route} {reason} {r?.interaction}
            </p>
            <p>
              {r?.provider?.engine} · {r?.provider?.inputFormat || 'Unknown input'} →{' '}
              {r?.provider?.working?.join(' × ') || 'Source size'} · {r?.compatibility}
            </p>
            <p>{r?.order?.join(' → ')}</p>
            {s?.profileError && <p>{s.profileError}</p>}
          </details>
        )}
      </div>
      <Components state={state} s={s} />
    </div>
  );
}

export function HdrEvidence({ s, sample }: { s: Snapshot; sample?: Sample }) {
  const d = s.display;
  const key = d?.key ? 'openplayer.streaming.' + d.key : undefined;
  const options = ['Unknown', 'Supported and enabled', 'Supported and disabled', 'Unsupported'];
  const [values, update] = useState<Record<string, string>>({});
  const selection = key ? (values[key] ?? read<string>(key, 'Unknown')) : 'Unknown';
  const streaming = options.includes(selection) ? selection : 'Unknown';
  const limited = d?.hdrSupported === false && streaming.startsWith('Supported');
  const v = s.playback.details;
  const info = s.enhancement?.provider;
  const gpu = s.hardware?.graphics?.[s.rendererIndex ?? -1];
  const signal = info?.target || sample?.voTransfer;
  const source = v.transfer || sample?.sourceTransfer;
  const vendor = !!info?.capabilities?.d3d11vpp && gpu?.vendorId === 0x10de;
  const rows = [
    ['Display owner', d?.adapter],
    ['Renderer', gpu?.name],
    ['Windows HDR streaming', streaming + (streaming === 'Unknown' ? '' : ' · user confirmed')],
    ['Full desktop HDR', d?.hdrSupported === false ? 'Unsupported' : yes(d?.hdrSupported)],
    [
      'Native application HDR',
      d?.hdrSupported === false
        ? 'Unsupported'
        : d?.hdrActive
          ? 'Desktop active · verify output'
          : 'Unconfirmed',
    ],
    [
      'Native PQ output',
      d?.hdrSupported === false || d?.hdrActive === false
        ? 'Unavailable'
        : s.hdrOutput
          ? 'Requested · verify signal'
          : 'Inactive',
    ],
    ['HDR movies', s.hdrOutput ? 'HDR output requested' : 'HDR-to-SDR mapping available'],
    ['Windows HDR preference', yes(d?.hdrUser)],
    ['Active Windows HDR', yes(d?.hdrActive)],
    ['Advanced Color', yes(d?.advancedColor)],
    ['Mode', d?.colorMode],
    ['Evidence', d?.colorQuery],
    ['DXGI signal', d?.colorSpace],
    ['Output precision', d?.bits && d.bits + ' bit'],
    ['Source HDR', source ? yes(['pq', 'hlg'].includes(source)) + ' · ' + source : 'Unknown'],
    [
      'Renderer HDR path',
      sample?.renderer === 'gpu-next' || sample?.renderer === 'gpu'
        ? 'Color mapping available'
        : 'Unconfirmed',
    ],
    ['Renderer output', signal ? signal + ' · scanout unverified' : 'Unknown'],
    [
      'RTX HDR path',
      d?.hdrSupported === false || d?.hdrActive === false
        ? 'Unavailable on current output'
        : vendor
          ? 'Driver check required'
          : gpu
            ? 'Requirements unmet'
            : 'Renderer unknown',
    ],
    [
      'RTX HDR activity',
      info?.hdrAck && signal === 'pq'
        ? 'Acknowledged · visual result unverified'
        : info?.hdrAck
          ? 'Driver accepted · output pending'
          : 'Unconfirmed',
    ],
  ];
  return (
    <details className="generation">
      <summary>
        HDR evidence · {d?.hdrActive == null ? 'Unknown' : d.hdrActive ? 'Active' : 'Inactive'}
      </summary>
      <dl>
        {rows.map(([k, v]) => (
          <div key={k}>
            <dt>{k}</dt>
            <dd>{v ?? 'Unknown'}</dd>
          </div>
        ))}
      </dl>
      <label className="field">
        Confirm Windows HDR streaming
        <select
          aria-label="Confirm Windows HDR streaming"
          disabled={!key}
          value={streaming}
          onChange={(e) => {
            if (key) {
              write(key, e.target.value);
              update({ ...values, [key]: e.target.value });
            }
          }}
        >
          {options.map((v) => (
            <option key={v}>{v}</option>
          ))}
        </select>
      </label>
      <p>
        Check System → Display → HDR for this screen. Streaming is a separate Windows video setting.
        {!key ? ' No stable display ID available.' : ''}
      </p>
      <p>
        {limited
          ? 'Windows supports HDR video streaming here but not full HDR applications. OpenPlayer maps HDR movies to SDR.'
          : d?.colorLimited
            ? 'Windows policy is limiting Advanced Color. Check power and HDR settings.'
            : d?.hdrUser && !d.hdrActive
              ? 'Windows HDR is enabled but inactive. Check battery restrictions, mirroring and display mode.'
              : d?.dxgiPq != null && d?.hdrActive != null && d.dxgiPq !== d.hdrActive
                ? 'Windows and DXGI disagree. Rescan after the display switch.'
                : d?.hdrActive
                  ? 'Windows HDR is active. Ordinary SDR stays SDR unless conversion is selected.'
                  : 'Check Settings → System → Display → HDR for this screen. Wide color alone does not establish HDR.'}
      </p>
      {s.hardware?.graphics?.map((g, index) => (
        <p key={index}>
          {g.name} · D3D12 {yes(g.d3d12)} · Vulkan {g.vulkan ?? 'unknown'} · CUDA {g.cuda ?? 'unknown'} ·
          Optical flow API {g.opticalFlowApi ? 'present' : 'unconfirmed'}
        </p>
      ))}
      <p>{s.hardware?.instructions?.join(' · ')}</p>
    </details>
  );
}

export function Experimental({ s }: { s?: Snapshot }) {
  const [agree, consent] = useState(false);
  const [scale, resize] = useState(100);
  const [message, say] = useState('');
  const [busy, work] = useState(false);
  async function act(command: string, args: Record<string, unknown>) {
    work(true);
    say('');
    try {
      say((await api<string>(command, args)) || '');
    } catch (e) {
      say(String(e));
    } finally {
      work(false);
    }
  }
  return (
    <>
      <h4>Full neural processing · external</h4>
      <p>
        For authorized installations of the 2600th converter only. This experimental offline render can change
        faces, texture and geometry and consume substantial GPU memory. Avoid on the RTX 3060 laptop. No
        third-party runtime is downloaded.
      </p>
      <p>
        Lighting-only processing is unavailable. No separate lighting or color output has been verified. Full
        processing depends on an external worker. The model identity and results cannot be independently
        certified here.
      </p>
      <details>
        <summary>Compatibility report</summary>
        <p>
          Requires a licensed converter, its neural worker and compatible local drivers. File layout is
          checked when you select the executable. Driver and model support remain unverified.
        </p>
        <p>
          Renderer · {s?.hardware?.graphics?.[s?.rendererIndex ?? -1]?.name ?? 'Unconfirmed'} ·{' '}
          {s?.exclusive ? 'Optional effects suspended' : 'Normal playback'}
        </p>
      </details>
      <label className="field">
        Enable experimental processing
        <input
          type="checkbox"
          checked={agree || !!s?.exclusive}
          disabled={busy || s?.exclusive}
          onChange={(e) => consent(e.target.checked)}
        />
      </label>
      <label className="field">
        DLSS 5 full processing · exclusive
        <input
          type="checkbox"
          disabled={busy || s?.exporting || (!agree && !s?.exclusive)}
          checked={!!s?.exclusive}
          onChange={(e) => act('exclusive', { enabled: e.target.checked })}
        />
      </label>
      <p>
        Turning on exclusive mode bypasses optional effects. Turn it off to restore your saved profile. The
        converter runs separately and writes a new MKV.
      </p>
      {s?.exclusive && (
        <>
          <label className="field">
            Processing resolution
            <select value={scale} onChange={(e) => resize(Number(e.target.value))}>
              <option value={100}>Source size</option>
              <option value={75}>75%</option>
              <option value={50}>50%</option>
            </select>
          </label>
          <p>
            GPU budget · {s.scan?.budgets?.[s.rendererIndex ?? -1]?.join(' / ') ?? 'Unknown'} MiB limit /
            player use. The external process has separate allocations.
          </p>
          <button
            className="small"
            disabled={busy || s.exporting}
            onClick={() => act('render_external', { scale })}
          >
            {busy || s.exporting ? 'Waiting for converter…' : 'Choose converter and render…'}
          </button>
        </>
      )}
      <p role="status">{message}</p>
    </>
  );
}
