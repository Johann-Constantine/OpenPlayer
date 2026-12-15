import { useEffect, useRef, useState, type ReactNode } from 'react';
import {
  Check,
  ChevronRight,
  Cpu,
  Github,
  Keyboard,
  Palette,
  Play,
  SlidersHorizontal,
  Subtitles,
  Info,
} from 'lucide-react';
import {
  api,
  aspectNames,
  aspects,
  defaults,
  validOptions,
  parseTheme,
  themeTokens,
  type Patch,
  type Preferences,
  type Snapshot,
} from './model';
import { Shortcuts } from './shortcuts';

const sections = [
  ['Appearance', Palette],
  ['Playback', Play],
  ['Video & Hardware', Cpu],
  ['Audio & Subtitles', Subtitles],
  ['Shortcuts', Keyboard],
  ['Updates & About', Info],
  ['Engine & Security', SlidersHorizontal],
] as const;
const caption = [
  'Theme, color and overlay',
  'Seeking, mouse and history',
  'Profiles, decoder and displays',
  'Language, boost and text',
  'View or change keys',
  'Release checks and license',
  'Diagnostics and permissions',
];
const colors = ['#3390ec', '#18b49c', '#9567ed', '#f87975', '#e4a11b'];
function field(label: string, child: ReactNode) {
  return (
    <label className="field">
      <span>{label}</span>
      {child}
    </label>
  );
}

function Appearance({ p, patch }: { p: Preferences; patch: Patch }) {
  const [json, setJson] = useState(() => JSON.stringify(themeTokens(p), null, 2));
  const [error, setError] = useState('');
  const [preview, setPreview] = useState<ReturnType<typeof themeTokens>>();
  useEffect(() => {
    setJson(JSON.stringify(themeTokens(p), null, 2));
    setPreview(undefined);
    setError('');
  }, [p.mode, p.radius, p.accent, p.density]);
  function inspect(text: string) {
    setJson(text);
    try {
      setPreview(parseTheme(text));
      setError('');
    } catch {
      setPreview(undefined);
      setError('Check the mode, six-digit hex accent, radius (0–28) and density (80–120).');
    }
  }
  return (
    <>
      <div className="segments">
        {['dark', 'light', 'system'].map((mode) => (
          <button key={mode} aria-pressed={p.mode === mode} onClick={() => patch({ mode })}>
            {mode}
          </button>
        ))}
      </div>
      <h3>Accent color</h3>
      <div className="line colors">
        {colors.map((accent) => (
          <button
            aria-label={accent}
            key={accent}
            style={{ backgroundColor: accent }}
            onClick={() => patch({ accent })}
          >
            {p.accent === accent && <Check />}
          </button>
        ))}
        <input
          aria-label="Custom accent"
          type="color"
          value={p.accent}
          onChange={(e) => patch({ accent: e.target.value })}
        />
      </div>
      {field(
        'Hide controls after ' + p.hide + 's',
        <input
          type="range"
          min="1"
          max="10"
          step=".5"
          value={p.hide}
          onChange={(e) => patch({ hide: +e.target.value })}
        />,
      )}
      <details>
        <summary>Custom theme</summary>
        <textarea value={json} rows={6} aria-label="Theme JSON" onChange={(e) => inspect(e.target.value)} />
        {error && <p role="alert">{error}</p>}
        {preview && (
          <div
            className="preview"
            data-theme={preview.mode === 'system' ? document.documentElement.dataset.theme : preview.mode}
            style={{
              borderRadius: preview.radius,
              padding: preview.density / 7,
              borderLeftColor: preview.accent,
            }}
          >
            OpenPlayer · {preview.mode}
          </div>
        )}
        <div className="line">
          <button className="small" disabled={!preview} onClick={() => preview && patch(preview)}>
            Apply
          </button>
          <label className="small">
            Import
            <input
              className="sr-only"
              type="file"
              accept=".json"
              onChange={async (e) => {
                const file = e.target.files?.[0];
                if (file) inspect(file.size < 8192 ? await file.text() : '');
              }}
            />
          </label>
          <a
            className="small"
            download="OpenPlayer-theme.json"
            href={
              'data:application/json;charset=utf-8,' +
              encodeURIComponent(JSON.stringify(themeTokens(p), null, 2))
            }
          >
            Export
          </a>
        </div>
      </details>
    </>
  );
}

function About({ version, checkNow }: { version: string; checkNow: boolean }) {
  const [result, status] = useState('');
  const [working, busy] = useState(false);
  useEffect(() => {
    if (checkNow && version) void check();
  }, [checkNow, version]);
  async function check() {
    busy(true);
    try {
      const response = await fetch(
        'https://api.github.com/repos/Johann-Constantine/OpenPlayer/releases/latest',
        {
          credentials: 'omit',
          referrerPolicy: 'no-referrer',
          cache: 'no-store',
          signal: AbortSignal.timeout(10000),
        },
      );
      if (response.status === 404) {
        status('No public release found.');
        return;
      }
      if (!response.ok) throw Error();
      const tag = (await response.json()).tag_name;
      const match = /^v?(\d+)\.(\d+)\.(\d+)$/.exec(tag);
      if (!match) throw Error();
      const installed = version.split('.').map(Number);
      const differences = match.slice(1).map((part, i) => Number(part) - installed[i]);
      status(
        (differences.find((delta) => delta !== 0) ?? 0) > 0
          ? 'New release available · ' + tag
          : 'You’re up to date.',
      );
    } catch {
      status('Could not check GitHub Releases. Try again later.');
    } finally {
      busy(false);
    }
  }
  return (
    <>
      <h3>OpenPlayer {version} · MIT License</h3>
      <button className="small" onClick={() => void api('repository', { releases: false })}>
        <Github />
        Johann-Constantine/OpenPlayer
      </button>
      <p>Release checks contact GitHub only when you ask. No usage data is collected.</p>
      <button className="primary" disabled={working || !version} onClick={() => void check()}>
        {working ? 'Checking…' : 'Check for Updates'}
      </button>
      <p role="status">{result}</p>
      {result.startsWith('New release') && (
        <button className="small" onClick={() => void api('repository', { releases: true })}>
          View releases
        </button>
      )}
    </>
  );
}

export function Settings({
  snapshot: s,
  p,
  patch,
  logs,
  stats,
  toggleStats,
  initial,
  version,
}: {
  snapshot?: Snapshot;
  p: Preferences;
  patch: Patch;
  logs: string[];
  stats: boolean;
  toggleStats: () => void;
  initial: number;
  version: string;
}) {
  const checkNow = useRef(initial === 5);
  const [advanced, toggle] = useState(initial === 6);
  const [page, select] = useState(initial);
  const [custom, edit] = useState(p.custom);
  const display = s?.display;
  function choose(key: keyof Preferences, label: string, options: string[], names: string[] = options) {
    return field(
      label,
      <select value={String(p[key])} onChange={(e) => patch({ [key]: e.target.value })}>
        {options.map((option, i) => (
          <option key={option} value={option}>
            {names[i]}
          </option>
        ))}
      </select>,
    );
  }
  function range(key: keyof Preferences, label: string, min: number, max: number, unit = '') {
    return field(
      label + ' · ' + p[key] + unit,
      <input
        type="range"
        min={min}
        max={max}
        value={Number(p[key])}
        onChange={(e) => patch({ [key]: +e.target.value })}
      />,
    );
  }
  function check(key: keyof Preferences, label: string) {
    return field(
      label,
      <input type="checkbox" checked={!!p[key]} onChange={(e) => patch({ [key]: e.target.checked })} />,
    );
  }
  useEffect(() => {
    if (page !== 5) checkNow.current = false;
  }, [page]);
  const [heading] = sections[page] ?? [];
  return (
    <>
      <div className="segments">
        {['Simple', 'Advanced'].map((name, i) => (
          <button
            key={name}
            aria-pressed={advanced === !!i}
            onClick={() => {
              toggle(!!i);
              if (!i && page === 6) select(-1);
            }}
          >
            {name}
          </button>
        ))}
      </div>
      {page < 0 ? (
        <>
          {sections.map(
            ([name, Icon], i) =>
              (advanced || i !== 6) && (
                <button key={name} className="category" onClick={() => select(i)}>
                  <Icon />
                  <span>
                    {name}
                    <small>{caption[i]}</small>
                  </span>
                  <ChevronRight />
                </button>
              ),
          )}
          <button
            className="small"
            onClick={() => {
              patch(defaults);
              edit('');
            }}
          >
            Restore default settings
          </button>
        </>
      ) : (
        <>
          <button className="crumb" onClick={() => select(-1)}>
            Settings <ChevronRight />
            {heading}
          </button>
          {page === 0 && <Appearance p={p} patch={patch} />}
          {page === 1 && (
            <>
              {range('step', 'Seek', 1, 60, 's')}
              {range('fine', 'Fine seek', 1, 10, 's')}
              {range('large', 'Long seek', 5, 120, 's')}
              {check('siblings', 'Auto-load next files in folder')}
              {check('history', 'Keep recent files')}
              {p.history && check('resume', 'Offer resume position')}
              {choose('wheel', 'Mouse wheel', ['volume', 'seek', 'off'])}
              {choose('doubleClick', 'Double-click', ['fullscreen', 'pause', 'off'])}
              <button className="small" onClick={() => select(4)}>
                Edit shortcuts
              </button>
            </>
          )}
          {page === 2 && (
            <>
              {choose(
                'decoder',
                'Default decoder',
                ['auto-safe', 'd3d11va', 'sw'],
                ['Auto-safe', 'D3D11VA', 'Software'],
              )}
              {choose('aspect', 'Default aspect', aspects, Object.values(aspectNames))}
              {choose('deinterlace', 'Deinterlace', ['auto', 'on', 'off'])}
              <h3>Video profiles</h3>
              <p>Default · Anime and Live-Action shaders are planned for Stage 4.</p>
              <h3>Live hardware</h3>
              <dl>
                {[
                  ['Decoder', s?.playback.decoder ?? (s?.playback.hasVideo ? 'Software' : 'Idle')],
                  ['Profile', s?.profile],
                  ['GPU', s?.hardware.graphics.map((g) => g.name).join(', ')],
                  ['CPU', s?.hardware.cpu],
                  ['Display', display?.name],
                  ['Resolution', display && display.width + ' × ' + display.height],
                  ['Refresh', display?.refreshHz && display.refreshHz.toFixed(2) + ' Hz'],
                  ['Display mode', display && (display.hdrActive ? 'HDR' : 'SDR')],
                  ['Peak', display?.peakNits && display.peakNits + ' nits'],
                  ...(advanced
                    ? [
                        [
                          'HDR capability',
                          display?.hdrSupported == null
                            ? 'Unknown'
                            : display.hdrSupported
                              ? 'Supported'
                              : 'SDR',
                        ],
                        ['Tone mapping', s?.hdrOutput ? 'PQ requested' : 'SDR · BT.709'],
                        ['Connection', display?.connector],
                        [
                          'Color primaries',
                          display?.primaries
                            ?.map((pair) => pair.map((c) => c.toFixed(3)).join(', '))
                            .join(' · '),
                        ],
                        [
                          'Desktop displays',
                          s?.connectedDisplays
                            .map((d) => [d.name, d.connector].filter(Boolean).join(' · '))
                            .join(', '),
                        ],
                      ]
                    : []),
                ].map(([key, value]) => (
                  <div key={key}>
                    <dt>{key}</dt>
                    <dd>{value || 'Unknown'}</dd>
                  </div>
                ))}
              </dl>
              {s?.profileError && <p role="alert">{s.profileError}</p>}
            </>
          )}
          {page === 3 && (
            <>
              {range('volumeCap', 'Volume limit', 100, 200, '%')}
              {(['audioLanguage', 'subtitleLanguage'] as const).map((key) => (
                <label className="field" key={key}>
                  {key === 'audioLanguage' ? 'Audio languages' : 'Subtitle languages'}
                  <input
                    value={p[key]}
                    placeholder="eng,jpn"
                    maxLength={128}
                    onChange={(e) => patch({ [key]: e.target.value.replace(/[^a-z,_-]/gi, '') })}
                  />
                </label>
              ))}
              <p>Language order applies when opening media.</p>
              {range('fontSize', 'Text size', 10, 100)}
              {field(
                'Text color',
                <input type="color" value={p.color} onChange={(e) => patch({ color: e.target.value })} />,
              )}
              {range('outline', 'Outline', 0, 10)}
              {range('offset', 'Vertical offset', -50, 50)}
            </>
          )}
          {page === 4 && <Shortcuts p={p} patch={patch} />}
          {page === 5 && <About version={version} checkNow={checkNow.current} />}
          {page === 6 && (
            <>
              <h3>{s?.playback.version ?? 'libmpv unavailable'}</h3>
              {field('Playback statistics', <input type="checkbox" checked={stats} onChange={toggleStats} />)}
              <h3>Custom mpv options</h3>
              <p>
                One value per line from −100 to 100. Supported names are brightness, contrast, gamma,
                saturation and hue.
              </p>
              <textarea
                placeholder="contrast=5"
                rows={4}
                value={custom}
                onChange={(e) => edit(e.target.value)}
                maxLength={1024}
              />
              {!validOptions(custom) && (
                <p role="alert">
                  Use a supported name and an integer from −100 to 100, for example contrast=5.
                </p>
              )}
              <button className="small" disabled={!validOptions(custom)} onClick={() => patch({ custom })}>
                Apply options
              </button>
              <h3>Session debug log</h3>
              <pre>{logs.join('\n') || 'No events yet'}</pre>
              <h3>Permissions</h3>
              <p>
                Plugins · Disabled
                <br />
                Local MCP · Disabled
                <br />
                These features are planned for Stage 8.
              </p>
            </>
          )}
        </>
      )}
    </>
  );
}
