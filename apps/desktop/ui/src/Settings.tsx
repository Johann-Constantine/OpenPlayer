import { useText } from './locale';
import { Transfers } from './Transfers';
import { Recommendations } from './Recommendations';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import {
  Check,
  Monitor,
  Activity,
  Cpu,
  Github,
  Keyboard,
  Palette,
  Play,
  SlidersHorizontal,
  Sparkles,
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
import { useDwell } from './useHud';
import { Diagnostics, Hardware, profileName, type Log, type Sample } from './Diagnostics';
import { Automatic, Experimental, HdrEvidence, Components } from './Automatic';
import { Optimization } from './Optimization';
import { FrameGeneration, Protection } from './Processing';
import { VideoProviders } from './Enhance';
import { SmartEnhance } from './SmartEnhance';
import type { useEnhancements } from './enhancements';
import { Shortcuts } from './shortcuts';

const distribution = import.meta.env.MODE === 'distribution';
const sections = [
  ['Appearance', Palette, 'Themes and playback controls'],
  ['Playback', Play, 'Navigation, history and mouse behavior'],
  ['Video', Monitor, 'Picture and acceleration preferences'],
  ['Audio & subtitles', Subtitles, 'Languages, volume and caption style'],
  ['Shortcuts', Keyboard, 'Search or customize player commands'],
  ['Updates & About', Info, 'Version and manual release checks'],
  ['Engine & security', SlidersHorizontal, 'Picture adjustments and permissions'],
  ['Hardware', Cpu, 'Detected devices and display capabilities'],
  ['Diagnostics', Activity, 'Current playback and local session events'],
  ['Video enhancements', Sparkles, 'Set up the one-click playback control.'],
  ['Experimental / Debugging', Activity, 'Optional external processing and compatibility'],
] as const;
const simple = [0, 1, 2, 3, 4, 5],
  detailed = [0, 1, 2, 9, 3, 7, 8, 6, 4, 5, ...(distribution ? [] : [10])];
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
  const t = useText();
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
      <label className="field">
        {t('Interface language')}
        <select value={p.language} onChange={(e) => patch({ language: e.target.value })}>
          <option value="en">English</option>
          <option value="tr">Türkçe</option>
          <option value="fa">فارسی</option>
        </select>
      </label>
      <div className="segments">
        {['dark', 'light', 'system'].map((mode) => (
          <button key={mode} aria-pressed={p.mode === mode} onClick={() => patch({ mode })}>
            {t(mode)}
          </button>
        ))}
      </div>
      <h3>{t('Accent color')}</h3>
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
        t('Hide controls after {s}s').replace('{s}', String(p.hide)),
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
        <summary>{t('Custom theme')}</summary>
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
      const installed = version.split(/[-+]/)[0].split('.').map(Number);
      const differences = match.slice(1).map((part, i) => Number(part) - installed[i]);
      status(
        (differences.find((delta) => delta !== 0) ?? (version.includes('-') ? 1 : 0)) > 0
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
      <h3>
        OpenPlayer {version.split('+')[0].replace('-beta.', ' Beta ').replace('-rc.', ' RC ')} · MIT License
      </h3>
      {distribution && <p>Private test build · Component licenses are in the application folder.</p>}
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
  audio,
  openInfo,
  onCompare,
  customize,
  enhancements,
  snapshot: s,
  p,
  patch,
  logs,
  clear,
  sample,
  delay,
  stats,
  toggleStats,
  initial,
  version,
}: {
  audio: ReactNode;
  openInfo: () => void;
  snapshot?: Snapshot;
  p: Preferences;
  patch: Patch;
  logs: Log[];
  clear: () => void;
  sample?: Sample;
  delay: (kind: 'subtitleDelay' | 'audioDelay', value: number) => void;
  stats: boolean;
  toggleStats: () => void;
  initial: number;
  version: string;
  onCompare: () => Promise<void>;
  customize: () => void;
  enhancements: ReturnType<typeof useEnhancements>;
}) {
  const t = useText();
  const [query, filter] = useState('');
  const checkNow = useRef(initial === 5);
  const advanced = p.advanced;
  const [page, select] = useState(initial < 0 ? 0 : initial);
  const dwell = useDwell();
  const body = useRef<HTMLElement>(null);
  const go = (i: number) => {
    dwell.cancel();
    select(i);
  };
  useEffect(() => {
    body.current?.scrollTo(0, 0);
  }, [page, advanced]);
  const [custom, edit] = useState(p.custom);

  function choose(key: keyof Preferences, label: string, options: string[], names: string[] = options) {
    return field(
      t(label),
      <select value={String(p[key])} onChange={(e) => patch({ [key]: e.target.value })}>
        {options.map((option, i) => (
          <option key={option} value={option}>
            {t(names[i])}
          </option>
        ))}
      </select>,
    );
  }
  function range(key: keyof Preferences, label: string, min: number, max: number, unit = '') {
    return field(
      t(label) + ' · ' + p[key] + unit,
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
      t(label),
      <input type="checkbox" checked={!!p[key]} onChange={(e) => patch({ [key]: e.target.checked })} />,
    );
  }
  useEffect(() => {
    if (page !== 5) checkNow.current = false;
  }, [page]);
  const hints = [
    'color dark light accent language theme density',
    'resume history wheel seek folder files',
    'decoder acceleration HDR tone mapping',
    'language subtitle volume delay audio',
    'bindings keyboard',
    'updates releases',
    'permissions settings custom security',
    'gpu display resolution monitor',
    'logs performance statistics',
    'enhancement shader motion components repair flow HDR',
    'debug',
  ];
  const categories = (advanced ? detailed : simple).filter((i) =>
    [
      sections[i][0],
      i === 2 && advanced ? t('Video output') : '',
      t(sections[i][0]),
      t(sections[i][2]),
      hints[i],
    ]
      .join(' ')
      .toLocaleLowerCase()
      .includes(query.trim().toLocaleLowerCase()),
  );
  const [heading, , caption] = sections[page];
  function timing(key: 'audioDelay' | 'subtitleDelay', label: string) {
    const amount = s?.playback.details[key] ?? 0;
    const disabled = !['ended', 'ready'].includes(s?.playback.status ?? '');
    return (
      <div className="field">
        <span>{label}</span>
        <div className="line">
          <button
            className="small"
            aria-label={label + ' earlier'}
            disabled={disabled}
            onClick={() => delay(key, amount - 0.1)}
          >
            −
          </button>
          <button
            className="small"
            aria-label={'Reset ' + label}
            disabled={disabled}
            onClick={() => delay(key, 0)}
          >
            {amount.toFixed(1)} s
          </button>
          <button
            className="small"
            aria-label={label + ' later'}
            disabled={disabled}
            onClick={() => delay(key, amount + 0.1)}
          >
            +
          </button>
        </div>
      </div>
    );
  }
  return (
    <>
      <div className="segments modes">
        {['Simple', 'Advanced'].map((name, i) => (
          <button
            key={name}
            aria-pressed={advanced === !!i}
            onClick={() => {
              if (advanced !== !!i) {
                patch({ advanced: !!i });
                go(i ? 7 : 0);
              }
            }}
          >
            {t(name)}
          </button>
        ))}
      </div>
      <div className="settings-layout">
        <nav aria-label="Settings categories">
          <input
            className="settings-search"
            type="search"
            aria-label={t('Search settings')}
            placeholder={t('Search settings')}
            value={query}
            onChange={(e) => filter(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && categories.length) go(categories[0]);
            }}
          />
          {!categories.length && <p>{t('No matching settings')}</p>}
          {categories.map((i) => {
            const [title, Icon] = sections[i];
            return (
              <button
                key={i}
                className="category"
                aria-current={page === i ? 'page' : undefined}
                onClick={() => go(i)}
                onPointerEnter={(e) => {
                  if (
                    e.pointerType !== 'mouse' ||
                    e.buttons ||
                    !e.isTrusted ||
                    body.current?.contains(document.activeElement)
                  )
                    return;
                  dwell.wait(() => go(i));
                }}
                onPointerLeave={dwell.cancel}
                onKeyDown={dwell.cancel}
              >
                <Icon />
                {t(i === 2 && advanced ? 'Video output' : title)}
              </button>
            );
          })}
          <button
            className="reset"
            onClick={() => {
              patch(defaults);
              edit('');
              go(0);
            }}
          >
            {t('Restore defaults')}
          </button>
        </nav>
        <section ref={body} aria-label={t(heading)} key={page}>
          <h3>{t(advanced && page === 2 ? 'Video output' : heading)}</h3>
          <p>{t(caption)}</p>
          {!distribution && advanced && page === 10 && <Experimental s={s} />}
          {advanced && page === 9 && (
            <>
              <VideoProviders state={enhancements} advanced />
              <FrameGeneration state={enhancements} />
              <Components s={s} state={enhancements} />
              <details>
                <summary>Processing pipeline</summary>
                <p>{enhancements.report?.order?.join(' → ') || 'Display default'}</p>
                <p>Use Video &amp; shader profile for restoration, color, upscaling and saved profiles.</p>
              </details>
              <SmartEnhance state={enhancements} />
            </>
          )}
          {page === 0 && <Appearance p={p} patch={patch} />}
          {page === 1 && (
            <>
              {range('step', 'Seek', 1, 60, 's')}
              {advanced && range('fine', 'Fine seek', 1, 10, 's')}
              {advanced && range('large', 'Long seek', 5, 120, 's')}
              {check('siblings', 'Auto-load next files in folder')}
              {check('history', 'Keep recent files')}
              {p.history && check('resume', 'Offer resume position')}
              {choose('wheel', 'Mouse wheel', ['volume', 'seek', 'off'])}
              {choose('doubleClick', 'Double-click', ['fullscreen', 'pause', 'off'])}
              <button className="small" onClick={() => select(4)}>
                {t('Edit shortcuts')}
              </button>
            </>
          )}
          {page === 2 && (
            <>
              <button className="small" onClick={openInfo}>
                {t('Media information')}
              </button>
              {!advanced && (
                <Recommendations
                  key={s?.playback.generation}
                  state={enhancements}
                  onCompare={onCompare}
                  customize={customize}
                />
              )}
              <Optimization s={s} p={p} patch={patch} advanced={advanced} />
              {!advanced && <Automatic s={s} state={enhancements} p={p} patch={patch} />}
              {s && <HdrEvidence s={s} sample={sample} />}
              {advanced && choose('deinterlace', 'Deinterlacing', ['auto', 'on', 'off'])}
              {choose('aspect', 'Picture size', aspects, Object.values(aspectNames))}
              <p>Fit keeps the original shape. Fill crops the edges to cover your screen.</p>
              {advanced && (
                <>
                  <h4>Rendering policy</h4>
                  <dl>
                    {[
                      ['Profile', s && profileName(s.profile)],
                      ['Renderer', sample?.renderer],
                      ['Graphics API', sample?.backend],
                      ['Requested upscaler', s?.plan?.scaler],
                      ['Configured upscaler', sample?.scaler],
                      ['Output request', s?.plan?.hdr ? 'HDR · PQ' : 'SDR · BT.709'],
                      ['Renderer transfer', sample?.voTransfer],
                      ['Tone mapping', sample?.toneMapping],
                    ].map(([key, v]) => (
                      <div key={key}>
                        <dt>{key}</dt>
                        <dd>{v ?? 'Unknown'}</dd>
                      </div>
                    ))}
                  </dl>
                  <p>
                    Output follows the Windows display mode. These values describe the requested target. The
                    swap chain is unverified.
                  </p>
                  <button className="small" onClick={() => go(8)}>
                    Playback diagnostics
                  </button>
                </>
              )}
            </>
          )}
          {page === 3 && (
            <>
              {advanced && audio}
              {range('volumeCap', 'Volume limit', 100, 200, '%')}
              {(['audioLanguage', 'subtitleLanguage'] as const).map((key) => (
                <label className="field" key={key}>
                  {t(key === 'audioLanguage' ? 'Audio languages' : 'Subtitle languages')}
                  <input
                    value={p[key]}
                    placeholder="eng,jpn"
                    maxLength={128}
                    onChange={(e) => patch({ [key]: e.target.value.replace(/[^a-z,_-]/gi, '') })}
                  />
                </label>
              ))}
              <p>{t('Language order applies when opening media.')}</p>
              {range('fontSize', 'Text size', 10, 100)}
              {field(
                t('Text color'),
                <input type="color" value={p.color} onChange={(e) => patch({ color: e.target.value })} />,
              )}
              {advanced && range('outline', 'Outline', 0, 10)}
              {advanced && range('offset', 'Vertical offset', -50, 50)}
              {advanced && (
                <>
                  <h4>Sync for this file</h4>
                  {timing('audioDelay', 'Audio delay')}
                  {timing('subtitleDelay', 'Subtitle delay')}
                  <p>Adjust in 0.1 second steps. Select the time to reset.</p>
                </>
              )}
            </>
          )}
          {page === 4 && <Shortcuts p={p} patch={patch} />}
          {page === 5 && <About version={version} checkNow={checkNow.current} />}
          {page === 7 && s && (
            <>
              <Hardware s={s} sample={sample} />
              <HdrEvidence s={s} sample={sample} />
              <Protection state={enhancements} />
            </>
          )}
          {page === 8 && s && (
            <>
              {field('Playback statistics', <input type="checkbox" checked={stats} onChange={toggleStats} />)}
              <Diagnostics s={s} sample={sample} logs={logs} clear={clear} />
            </>
          )}
          {page === 6 && (
            <>
              <h3>{s?.playback.version ?? 'libmpv unavailable'}</h3>
              <h4>Custom mpv options</h4>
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
              <h4>Permissions</h4>
              <p>
                Extensions and local MCP start disabled. Manage access in Extensions & MCP. Direct streams and
                GitHub release checks require a user action.
              </p>
            </>
          )}
          <Transfers
            page={page}
            p={p}
            patch={patch}
            apply={() => {
              edit('');
              go(0);
              filter('');
            }}
          />
        </section>
      </div>
    </>
  );
}
