import { useText } from './locale';
import { mediaLanguages } from './media-languages';
import { useEffect, useRef, useState, useMemo } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { Copy, Headphones, ListVideo, RefreshCw, Subtitles } from 'lucide-react';
import { api, trackName, type Snapshot } from './model';
import './media-tools.css';

type Cue = { start: number; end: number; text: string };
type Timing = { delay: number; rate: number };
type Estimate = Timing & { confidence: number; reliable: boolean };
type Meter = { integrated: number; peak: number; short_max: number };
type Mix = { profile: string; bands: number[]; normalize: boolean; target: number };
type Info = {
  fingerprint?: string;
  devices: [string, string][];
  device: string;
  layout: string;
  rate?: number;
  channels?: string;
  mix: Mix;
  look?: Look;
  secondary?: number;
  secondaryDelay: number;
  visible: boolean;
  speed: number;
  codepage: string;
  font: string;
  bold: boolean;
  primaryScale: number;
  secondaryScale: number;
  secondaryPos: number;
};
type Page = 'subtitles' | 'dialogue' | 'audio';
const identity: Mix = { profile: 'original', bands: [0, 0, 0, 0, 0], normalize: false, target: -23 };
const defaults = {
  font: 'sans-serif',
  bold: false,
  align: 'center',
  shadow: 1,
  margin: 32,
  box_alpha: 0,
  spacing: 0,
  primary_scale: 1,
  secondary_scale: 1,
  secondary_pos: 0,
  preserve: true,
};
type Look = typeof defaults;
const key = 'openplayer.studio.v1';
const stamp = (time: number) => {
  const n = Math.max(0, Math.floor(time));
  return [Math.floor(n / 3600), Math.floor(n / 60) % 60, n % 60]
    .map((v) => String(v).padStart(2, '0'))
    .join(':');
};
function load(): { mix: Mix; look: Look } | undefined {
  try {
    const raw = JSON.parse(localStorage.getItem(key) || 'null');
    return raw?.mix?.bands?.length === 5 &&
      Array.isArray(raw.mix.bands) &&
      raw.mix.bands.every(Number.isFinite) &&
      Number.isInteger(raw.mix.target) &&
      typeof raw.mix.profile === 'string' &&
      typeof raw.look?.font === 'string' &&
      Object.keys(defaults).every((k) => typeof raw.look[k] === typeof defaults[k as keyof Look])
      ? raw
      : undefined;
  } catch {
    return undefined;
  }
}
export function useStudioPreferences(snapshot?: Snapshot | null) {
  const ready = snapshot?.playback.status === 'ready',
    restored = useRef(false);
  const generation = snapshot?.playback.generation;
  useEffect(() => {
    if (restored.current || !ready) return;
    restored.current = true;
    const saved = load();
    if (!saved) return;
    // No unsolicited device switches or per-file timing changes on startup.
    for (const [type, value] of [
      ['style', saved.look],
      ['process', saved.mix],
    ]) {
      void api('studio', { generation, edit: { type, value } }).catch(() => {});
    }
  }, [ready, generation]);
}

function Offset({ ms, change, label }: { ms: number; change: (n: number) => void; label: string }) {
  const t = useText(mediaLanguages);
  const current = Math.round(ms);
  return (
    <div className="mt-offset">
      <label className="field">
        {t(label)} · {current === 0 ? t('In sync') : current < 0 ? t('Earlier') : t('Later')}
        <input
          type="number"
          key={current}
          min={-3600000}
          max={3600000}
          defaultValue={current}
          onBlur={(e) => {
            if (Number(e.target.value) === current && e.target.value) return;
            if (e.target.value && e.target.validity.valid) change(Number(e.target.value));
            else e.target.value = String(current);
          }}
          onKeyDown={(e) => {
            if (e.key === 'Enter') e.currentTarget.blur();
          }}
        />
      </label>
      <div className="mt-row">
        {[-500, -50, 0, 50, 500].map((step) => (
          <button className="small" key={step} onClick={() => change(step ? current + step : 0)}>
            {step === 0 ? t('Reset') : (step > 0 ? '+' : '') + step}
          </button>
        ))}
      </div>
    </div>
  );
}

export function MediaTools({ s, initial = 'subtitles' }: { s: Snapshot; initial?: Page }) {
  return <Tools key={s.playback.generation} s={s} initial={initial} />;
}

function TimingMemory({ id, timing, restore }: { id: string; timing: Timing; restore: (t: Timing) => void }) {
  const t = useText(mediaLanguages);
  const name = key + '.timing.' + id;
  const [saved, setSaved] = useState<Timing | undefined>(() => {
    try {
      const data = JSON.parse(localStorage.getItem(name) || 'null');
      if (
        Number.isInteger(data?.delay) &&
        Math.abs(data.delay) <= 3600000 &&
        Number.isFinite(data.rate) &&
        data.rate >= 0.9 &&
        data.rate <= 1.1
      )
        return data;
    } catch {
      /* malformed preferences can be replaced */
    }
    return undefined;
  });
  const [failed, failure] = useState(false);
  function store(value?: Timing) {
    try {
      if (value) localStorage.setItem(name, JSON.stringify(value));
      else localStorage.removeItem(name);
      setSaved(value);
      failure(false);
    } catch {
      failure(true);
    }
  }
  return (
    <div className="mt-row">
      <button className="small" onClick={() => store(timing)}>
        {t('Remember for this file')}
      </button>
      {saved && (
        <>
          <button className="small" onClick={() => restore(saved)}>
            {t('Restore')} {saved.delay} ms · ×{saved.rate.toFixed(4)}
          </button>
          <button className="small" onClick={() => store()}>
            {t('Forget')}
          </button>
        </>
      )}
      {failed && <span role="alert">{t('Settings could not be saved')}</span>}
    </div>
  );
}

function Tools({ s, initial }: { s: Snapshot; initial: Page }) {
  const { generation, position, details: d, paused, seekPending } = s.playback;
  const t = useText(mediaLanguages);
  const [page, setPage] = useState<Page>(initial);
  const [report, set] = useState<Info>();
  const [msg, message] = useState('');
  const [mix, setMix] = useState(identity);
  const [look, setLook] = useState(defaults);
  const [pending, busy] = useState('');
  const [estimate, setEstimate] = useState<Estimate>();
  const [undo, remember] = useState<Timing>();
  const [meter, setMeter] = useState<Meter>();
  const [lines, setLines] = useState<Cue[]>([]);
  const [query, filter] = useState('');
  const [lead, inset] = useState(350);
  const [practice, mode] = useState('off');
  const [pageLimit, more] = useState(60);
  const revision = useRef(0),
    reading = useRef(0),
    job = useRef(false),
    endAt = useRef<Cue | undefined>(undefined);
  const failure = (e: unknown) => message(String(e));
  const ctrl = (type: string, value: unknown) =>
    api('control', { generation, control: { type, value } }).catch(failure);
  const seek = (time: number) => api('seek', { generation, position: Math.max(0, time) }).catch(failure);
  const subtitleTracks = d.tracks.filter((t) => t.kind === 'sub');
  const audioTracks = d.tracks.filter((t) => t.kind === 'audio');
  const speed = report?.speed ?? 1;
  const time = (seconds: number) => seconds * speed + d.subtitleDelay;
  const timing = { delay: Math.round(d.subtitleDelay * 1000), rate: speed };

  async function edit(type = 'read', value?: unknown) {
    const token = ++reading.current;
    try {
      const state = await api<Info>('studio', { generation, edit: { type, value } });
      if (token !== reading.current || !state?.mix) return;
      set(state);
      if (type === 'read' || type === 'process') setMix(state.mix);
      if (type === 'read') {
        setLook({
          ...defaults,
          ...state.look,
          font: state.font,
          bold: state.bold,
          primary_scale: state.primaryScale,
          secondary_scale: state.secondaryScale,
          secondary_pos: state.secondaryPos,
        });
      }
      message(type === 'read' ? '' : 'Applied');
      return state;
    } catch (e) {
      failure(e);
    }
  }
  useEffect(() => {
    void edit();
    return () => {
      reading.current++;
    };
  }, [d.subtitleId]);
  useEffect(() => {
    setEstimate(undefined);
    setLines([]);
    setMeter(undefined);
    remember(undefined);
    mode('off');
    return () => {
      revision.current++;
      if (job.current) void api('cancel_analysis').catch(() => {});
      job.current = false;
      busy('');
    };
  }, [d.audioId, d.subtitleId]);
  async function run(kind: 'transcript' | 'alignment' | 'loudness' | 'ass' | 'srt') {
    if (job.current) return;
    const token = ++revision.current;
    job.current = true;
    busy(kind);
    message('');
    try {
      if (kind === 'ass' || kind === 'srt') {
        const ok = await api<boolean>('save_captions', { generation, ...timing, styled: kind === 'ass' });
        if (ok && token === revision.current) message('Saved a new copy');
      } else {
        const data = await api<Cue[] | Estimate | Meter>('analyze_media', { generation, kind });
        if (token !== revision.current || !data) return;
        if (Array.isArray(data)) {
          setLines(data);
          filter('');
          more(60);
        } else if ('confidence' in data) setEstimate(data);
        else setMeter(data);
      }
    } catch (e) {
      if (token === revision.current) failure(e);
    } finally {
      if (token === revision.current) {
        job.current = false;
        busy('');
      }
    }
  }
  function apply(t: Timing) {
    remember(timing);
    void edit('timing', { delay: t.delay, rate: t.rate });
  }
  let low = 0,
    high = lines.length;
  while (low < high) {
    const mid = (low + high) >>> 1;
    if (time(lines[mid].start) <= position + 0.03) low = mid + 1;
    else high = mid;
  }
  const point = low - 1;
  const line = lines[point];
  const replay = (cue: Cue | undefined) => {
    if (cue) void seek(time(cue.start) - lead / 1000);
  };
  useEffect(() => {
    if (page !== 'dialogue' || s.watch || !line || practice === 'off' || paused || seekPending || d.seeking) {
      endAt.current = undefined;
      return;
    }
    const previous = endAt.current;
    if (previous && position >= time(previous.end) && position - time(previous.end) < 0.6) {
      endAt.current = undefined;
      if (practice === 'pause') void api('toggle_pause').catch(failure);
      else replay(previous);
    } else {
      endAt.current = position < time(line.end) ? line : undefined;
    }
  }, [position, line, page, practice, paused, seekPending, d.seeking, !!s.watch]);
  function range(
    label: string,
    value: number,
    min: number,
    max: number,
    step: number,
    change: (v: number) => void,
  ) {
    return (
      <label className="field">
        {t(label)} · {value}
        <input
          type="range"
          min={min}
          max={max}
          step={step}
          value={value}
          onChange={(e) => change(Number(e.target.value))}
        />
      </label>
    );
  }
  const update = (patch: Partial<Look>) => setLook({ ...look, ...patch });
  const visible = useMemo(() => {
    const q = query.toLocaleLowerCase();
    return q ? lines.filter((c) => c.text.toLocaleLowerCase().includes(q)) : lines;
  }, [query, lines]);
  return (
    <section className="mt-panel">
      <div className="mt-tabs">
        {(
          [
            ['subtitles', 'Captions', Subtitles],
            ['dialogue', 'Dialogue', ListVideo],
            ['audio', 'Audio', Headphones],
          ] as const
        ).map(([id, label, Icon]) => (
          <button key={id} aria-pressed={id === page} onClick={() => setPage(id)}>
            <Icon size={17} />
            {t(label)}
          </button>
        ))}
      </div>
      {pending && (
        <div className="mt-row" role="status">
          {t('Working locally…')}{' '}
          <button className="small" onClick={() => void api('cancel_analysis').catch(failure)}>
            {t('Cancel')}{' '}
          </button>
        </div>
      )}
      {msg && <p role="status">{t(msg)}</p>}
      {!report && (
        <button className="small" onClick={() => void edit()}>
          <RefreshCw />
          {t('Reload controls')}{' '}
        </button>
      )}
      {report && page === 'subtitles' && (
        <>
          <label className="field">
            {t('Primary')}{' '}
            <select
              value={d.subtitleId ?? ''}
              onChange={(e) => ctrl('subtitle', Number(e.target.value) || null)}
            >
              <option value="">{t('Off')}</option>
              {subtitleTracks.map((t) => (
                <option key={t.id} value={t.id} disabled={report.secondary === t.id}>
                  {trackName(t)}
                </option>
              ))}
            </select>
          </label>
          <Offset label="Primary ms" ms={timing.delay} change={(v) => ctrl('subtitleDelay', v / 1000)} />
          <label className="field">
            {t('Second track')}{' '}
            <select
              value={report.secondary ?? ''}
              onChange={(e) => edit('secondary', Number(e.target.value) || null)}
            >
              <option value="">{t('Off')}</option>
              {subtitleTracks.map((t) => (
                <option key={t.id} value={t.id} disabled={d.subtitleId === t.id}>
                  {trackName(t)}
                </option>
              ))}
            </select>
          </label>
          {report.secondary != null && (
            <>
              <label className="field">
                {t('Show second track')}{' '}
                <input
                  type="checkbox"
                  checked={report.visible}
                  onChange={(e) => void edit('secondaryVisible', e.target.checked)}
                />
              </label>
              <Offset
                label="Second ms"
                ms={report.secondaryDelay * 1000}
                change={(v) => edit('secondaryDelay', v)}
              />
            </>
          )}
          <details>
            <summary>{t('Load a subtitle file')}</summary>
            <label className="field">
              {t('Encoding')}{' '}
              <select value={report.codepage} onChange={(e) => void edit('codepage', e.target.value)}>
                <option value="auto">{t('Automatic')}</option>
                <option value="utf-8">UTF-8</option>
                <option value="utf-16">UTF-16</option>
                <option value="cp1256">{t('Persian / Arabic · 1256')}</option>
                <option value="cp1254">{t('Turkish · 1254')}</option>
              </select>
            </label>
            <button
              className="small"
              onClick={async () => {
                try {
                  const file = await open({
                    filters: [{ name: 'Subtitles', extensions: ['srt', 'ass', 'ssa', 'vtt'] }],
                  });
                  if (file) await ctrl('loadSubtitle', file);
                } catch (e) {
                  failure(e);
                }
              }}
            >
              {t('Choose local file')}{' '}
            </button>
            <p>
              {t('Encoding applies when you open a file. Choose a second track after loading both files.')}
            </p>
          </details>
          <details>
            <summary>{t('Typography & placement')}</summary>
            <p>
              {t(
                'Plain text shares a font and color. Use Settings for color, outline and primary position. Styled tracks can overlap.',
              )}{' '}
            </p>
            <label className="field">
              {t('Keep original ASS styles')}{' '}
              <input
                type="checkbox"
                checked={look.preserve}
                onChange={(e) => update({ preserve: e.target.checked })}
              />
            </label>
            <label className="field">
              {t('Font')}{' '}
              <input maxLength={48} value={look.font} onChange={(e) => update({ font: e.target.value })} />
            </label>
            <label className="field">
              {t('Bold')}{' '}
              <input
                type="checkbox"
                checked={look.bold}
                onChange={(e) => update({ bold: e.target.checked })}
              />
            </label>
            <label className="field">
              {t('Alignment')}{' '}
              <select value={look.align} onChange={(e) => update({ align: e.target.value })}>
                {['left', 'center', 'right'].map((v) => (
                  <option key={v} value={v}>
                    {t(v)}
                  </option>
                ))}
              </select>
            </label>
            {range('Shadow', look.shadow, 0, 10, 1, (shadow) => update({ shadow }))}
            {range('Backdrop', look.box_alpha, 0, 255, 1, (box_alpha) => update({ box_alpha }))}
            {range('Margin', look.margin, 0, 120, 1, (margin) => update({ margin }))}
            {range('Line spacing', look.spacing, -20, 20, 1, (spacing) => update({ spacing }))}
            {range('Primary scale', look.primary_scale, 0.5, 2, 0.05, (primary_scale) =>
              update({ primary_scale }),
            )}
            {range('Second scale', look.secondary_scale, 0.5, 2, 0.05, (secondary_scale) =>
              update({ secondary_scale }),
            )}
            {range('Second position', look.secondary_pos, 0, 45, 1, (secondary_pos) =>
              update({ secondary_pos }),
            )}
            <div className="mt-row">
              <button className="small primary" onClick={() => void edit('style', look)}>
                {t('Apply style')}{' '}
              </button>
              <button
                className="small"
                onClick={() => {
                  setLook(defaults);
                  void edit('style', defaults);
                }}
              >
                {t('Reset style')}{' '}
              </button>
            </div>
          </details>
          <h3>{t('Synchronize')}</h3>
          <label className="field">
            {t('Time scale (both tracks)')}{' '}
            <input
              type="number"
              min={0.9}
              max={1.1}
              step={0.000001}
              key={speed}
              defaultValue={speed}
              onBlur={(e) => {
                const n = e.target.valueAsNumber;
                if (Number.isFinite(n) && n !== speed) apply({ ...timing, rate: n });
              }}
            />
          </label>
          <p>
            {t(
              'Compare speech activity with the primary track. Local files only, up to four hours. No changes until you apply.',
            )}{' '}
          </p>
          <div className="mt-row">
            <button
              className="small primary"
              disabled={!d.subtitleId || !d.audioId || !!pending}
              onClick={() => void run('alignment')}
            >
              {t('Find alignment')}{' '}
            </button>
            <button className="small" onClick={() => apply({ delay: 0, rate: 1 })}>
              {t('Reset timing')}{' '}
            </button>
            {undo && (
              <button className="small" onClick={() => apply(undo)}>
                {t('Undo timing')}{' '}
              </button>
            )}
          </div>
          {report.fingerprint && d.subtitleId != null && (
            <TimingMemory
              key={report.fingerprint + d.subtitleId}
              id={report.fingerprint + '.' + d.subtitleId}
              timing={timing}
              restore={apply}
            />
          )}
          {estimate && (
            <section className="mt-estimate">
              <strong>
                {estimate.delay} ms · ×{estimate.rate.toFixed(5)}
              </strong>
              <p>
                {Math.round(100 * estimate.confidence)}
                {t('% activity match ·')}{' '}
                {estimate.reliable
                  ? t('Check before applying')
                  : t('Uncertain timing. Check the audio or try another release.')}
              </p>
              {estimate.reliable && (
                <button className="small" onClick={() => apply(estimate)}>
                  {t('Apply timing')}{' '}
                </button>
              )}
            </section>
          )}
          <details>
            <summary>{t('Save corrected copy')}</summary>
            <p>{t('Choose ASS to retain existing ASS styles, SRT for text. Original files are kept.')}</p>
            <div className="mt-row">
              {(['srt', 'ass'] as const).map((type) => (
                <button
                  key={type}
                  className="small"
                  disabled={!d.subtitleId || !!pending}
                  onClick={() => void run(type)}
                >
                  {t('Save')} {type.toUpperCase()}
                </button>
              ))}
            </div>
          </details>
        </>
      )}
      {report && page === 'dialogue' && (
        <>
          <p>
            {t(
              'Read the selected primary text track locally. Bitmap subtitles require OCR and cannot be searched.',
            )}{' '}
          </p>
          <button
            className="small primary"
            disabled={!!pending || !d.subtitleId}
            onClick={() => void run('transcript')}
          >
            {t('Read transcript')}{' '}
          </button>
          {lines.length > 0 && (
            <>
              {range('Lead-in ms', lead, 0, 3000, 50, inset)}
              <div className="mt-row">
                <button className="small" disabled={point < 1} onClick={() => replay(lines[point - 1])}>
                  {t('Previous')}{' '}
                </button>
                <button className="small" disabled={!line} onClick={() => replay(line)}>
                  {t('Replay line')}{' '}
                </button>
                <button
                  className="small"
                  disabled={point + 1 >= lines.length}
                  onClick={() => replay(lines[point + 1])}
                >
                  {t('Next')}{' '}
                </button>
              </div>
              {!s.watch && (
                <label className="field">
                  {t('While panel is open')}{' '}
                  <select value={practice} onChange={(e) => mode(e.target.value)}>
                    <option value="off">{t('Continue')}</option>
                    <option value="pause">{t('Pause after line')}</option>
                    <option value="repeat">{t('Repeat line')}</option>
                  </select>
                </label>
              )}
              <input
                type="search"
                dir="auto"
                aria-label={t('Search dialogue')}
                placeholder={t('Search dialogue')}
                value={query}
                onChange={(e) => {
                  filter(e.target.value);
                  more(60);
                }}
              />
              <p>
                {visible.length} {t('lines · select a timestamp to jump')}
              </p>
              {visible.slice(0, pageLimit).map((cue, i) => (
                <div className="mt-cue" key={i}>
                  <button aria-current={cue === line} onClick={() => replay(cue)}>
                    <time>{stamp(time(cue.start))}</time>
                    <span dir="auto">{cue.text}</span>
                  </button>
                  <button
                    aria-label={t('Copy line')}
                    onClick={() =>
                      void navigator.clipboard
                        .writeText(cue.text)
                        .then(() => message('Copied'))
                        .catch(failure)
                    }
                  >
                    <Copy size={16} />
                  </button>
                  <button
                    title={t('Show this line at the current playback time')}
                    onClick={() =>
                      apply({ rate: speed, delay: Math.round((position - cue.start * speed) * 1000) })
                    }
                  >
                    {t('Align here')}{' '}
                  </button>
                </div>
              ))}
              {visible.length > pageLimit && (
                <button className="small" onClick={() => more(pageLimit + 60)}>
                  {t('More lines')}{' '}
                </button>
              )}
              {undo && (
                <button className="small" onClick={() => apply(undo)}>
                  {t('Undo timing')}{' '}
                </button>
              )}
            </>
          )}
        </>
      )}
      {report && page === 'audio' && (
        <>
          <label className="field">
            {t('Track')}{' '}
            <select value={d.audioId ?? ''} onChange={(e) => ctrl('audio', Number(e.target.value))}>
              {audioTracks.map((t) => (
                <option key={t.id} value={t.id}>
                  {trackName(t)}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            {t('Output')}{' '}
            <select value={report.device} onChange={(e) => void edit('output', e.target.value)}>
              <option value="auto">{t('System default')}</option>
              {report.devices.map(([name, description]) => (
                <option key={name} value={name}>
                  {description || name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            {t('Channels')}{' '}
            <select value={report.layout} onChange={(e) => void edit('layout', e.target.value)}>
              <option value="auto-safe">{t('Automatic')}</option>
              <option value="stereo">{t('Stereo')}</option>
              <option>5.1</option>
              <option>7.1</option>
            </select>
          </label>
          <p>
            {report.channels || t('No output')} {report.rate && ' · ' + report.rate + ' Hz'}
          </p>
          <button className="small" onClick={() => void edit()}>
            <RefreshCw />
            {t('Refresh devices')}{' '}
          </button>
          <Offset label="Audio ms" ms={d.audioDelay * 1000} change={(v) => ctrl('audioDelay', v / 1000)} />
          <h3>{t('Sound')}</h3>
          <label className="field">
            {t('Preset')}{' '}
            <select value={mix.profile} onChange={(e) => setMix({ ...mix, profile: e.target.value })}>
              {Object.entries({
                original: 'Original',
                dialogue: 'Dialogue clarity',
                voice: 'Voice boost',
                night: 'Night',
                cinema: 'Cinema',
                music: 'Music',
                bass: 'Bass',
                headphones: 'Headphones',
                custom: 'Custom EQ',
              }).map(([k, v]) => (
                <option key={k} value={k}>
                  {t(v)}
                </option>
              ))}
            </select>
          </label>
          {mix.profile === 'custom' &&
            [80, 250, 1000, 3000, 8000].map((hz, i) => (
              <div key={hz}>
                {range(hz + ' Hz', mix.bands[i], -9, 9, 1, (db) =>
                  setMix({ ...mix, bands: mix.bands.map((v, j) => (j === i ? db : v)) }),
                )}
              </div>
            ))}
          <label className="field">
            {t('Normalize · EBU R128')}{' '}
            <input
              type="checkbox"
              checked={mix.normalize}
              onChange={(e) => setMix({ ...mix, normalize: e.target.checked })}
            />
          </label>
          {mix.normalize && (
            <>
              {range('Target LUFS', mix.target, -30, -14, 1, (target) => setMix({ ...mix, target }))}
              <p>
                {t(
                  'Live normalization adds lookahead latency. True peak target −1.5 dBTP before player gain. Keep volume at or below 100%.',
                )}{' '}
              </p>
            </>
          )}
          <div className="mt-row">
            <button className="small primary" onClick={() => void edit('process', mix)}>
              {t('Apply sound')}{' '}
            </button>
            <button className="small" onClick={() => void edit('process', identity)}>
              {t('Bypass all')}{' '}
            </button>
          </div>
          <details>
            <summary>{t('Loudness report')}</summary>
            <p>
              {t('Measure the selected original audio locally, up to four hours. May take several minutes.')}
            </p>
            <button className="small" disabled={!!pending || !d.audioId} onClick={() => void run('loudness')}>
              {t('Measure audio')}{' '}
            </button>
            {meter && (
              <p>
                {t('Integrated')} {meter.integrated} LUFS · {t('Short-term max')} {meter.short_max} LUFS ·{' '}
                {t('True peak')} {meter.peak} dBTP
              </p>
            )}
          </details>
        </>
      )}
      {report && page !== 'dialogue' && (
        <details>
          <summary>{t('Startup preferences')}</summary>
          <p>
            {t(
              'Save the current sound and subtitle styles for future sessions. Output device, track and timing choices are excluded.',
            )}{' '}
          </p>
          <div className="mt-row">
            <button
              className="small"
              onClick={async () => {
                try {
                  if (!(await edit('style', look)) || !(await edit('process', mix))) return;
                  localStorage.setItem(key, JSON.stringify({ mix, look }));
                  message('Saved for startup');
                } catch {
                  message('Settings could not be saved');
                }
              }}
            >
              {t('Apply & save')}{' '}
            </button>
            <button
              className="small"
              onClick={() => {
                try {
                  localStorage.removeItem(key);
                  message('Startup preferences cleared');
                } catch {
                  message('Cannot clear preferences');
                }
              }}
            >
              {t('Forget')}{' '}
            </button>
          </div>
        </details>
      )}
    </section>
  );
}
