import { useState, useEffect, useRef } from 'react';
import {
  ArrowUpRight,
  Camera,
  ChevronFirst,
  ChevronLast,
  Scissors,
  SkipForward,
  X,
  Undo2,
} from 'lucide-react';
import { api, clock, read, trackName, write, type Snapshot } from './model';
import { useText } from './locale';
import { captureLanguages } from './capture-languages';
import './capture.css';

type Media = Snapshot['playback'];
type Segment = { name: 'Opening' | 'Ending' | 'Recap'; start: number; end: number };
const optionsKey = 'openplayer.chapterSkip';
const segmentEvent = 'openplayer:skip';
const floor = (n: number, max: number) => Math.max(0, Math.min(max, Number(n.toFixed(3))));
const stamp = (n: number) => clock(n) + '.' + String(Math.floor(n * 1000) % 1000).padStart(3, '0');
function chapter(m?: Media): Segment | undefined {
  if (!m || !m.details.seekable || !m.duration || m.status !== 'ready') return;
  const { chapters } = m.details;
  let index = chapters.length - 1;
  while (index >= 0 && chapters[index].time > m.position) index--;
  const c = chapters[index];
  if (!c) return;
  const start = c.time,
    end = chapters[index + 1]?.time ?? m.duration;
  if (end - start < 8 || end - start > 220 || end > m.duration || m.position >= end) return;
  const title = c.title
    .trim()
    .normalize('NFKC')
    .toLowerCase()
    .replace(/[._-]+/g, ' ')
    .trim();
  if (start < Math.min(600, m.duration * 0.35)) {
    if (/^(op ?\d?|intro|opening( credits| theme)?|açılış|jenerik|تیتراژ آغازین|オープニング)$/.test(title))
      return { name: 'Opening', start, end };
    if (/^(recap|previously|previously on .+|önceki bölüm|خلاصه قسمت قبل)$/.test(title))
      return { name: 'Recap', start, end };
  }
  if (
    start >= m.duration * 0.65 &&
    /^(ed ?\d?|outro|ending( credits| theme)?|end credits|credits|kapanış|تیتراژ پایانی|エンディング)$/.test(
      title,
    )
  )
    return { name: 'Ending', start, end };
}

type Options = 'off' | 'ask' | 'auto';
type Update = { generation: number; option?: Options; segment?: Segment };
function update(detail: Update) {
  window.dispatchEvent(new CustomEvent(segmentEvent, { detail }));
}
const preference = (): Options => {
  const saved = read<unknown>(optionsKey, 'ask');
  return saved === 'off' || saved === 'auto' ? saved : 'ask';
};

export function SkipPrompt({
  media,
  seek,
  hidden,
}: {
  media?: Media;
  seek: (t: number) => void;
  hidden: boolean;
}) {
  const tr = useText(captureLanguages);
  const [mode, change] = useState(preference);
  const [dismissed, dismiss] = useState<number[]>([]);
  const [custom, setCustom] = useState<Segment>();
  const [undo, setUndo] = useState<number>();
  useEffect(() => {
    const handle = (e: Event) => {
      const { generation, segment, option } = (e as CustomEvent<Update>).detail;
      if (generation !== media?.generation) return;
      if (option) change(option);
      if (segment) {
        setCustom(segment);
        dismiss([]);
      }
    };
    window.addEventListener(segmentEvent, handle);
    return () => window.removeEventListener(segmentEvent, handle);
  }, [media?.generation]);
  useEffect(() => {
    if (undo === undefined) return;
    const timer = window.setTimeout(() => setUndo(undefined), 7000);
    return () => window.clearTimeout(timer);
  }, [undo]);
  const now = media?.position ?? 0;
  const corrected = custom && now >= custom.start && now < custom.end;
  const marker = corrected ? custom : chapter(media);
  const valid =
    marker &&
    !hidden &&
    mode !== 'off' &&
    !dismissed.includes(marker.start) &&
    !media?.seekPending &&
    !media?.details.seeking;
  const skip = () => {
    if (!marker) return;
    dismiss((d) => [...d, marker.start]);
    setUndo(now);
    seek(marker.end);
  };
  useEffect(() => {
    // Inferred, terminal, corrected or partial segments always require confirmation.
    if (
      valid &&
      marker &&
      !media?.paused &&
      marker.end < (media?.duration ?? 0) - 1 &&
      !corrected &&
      mode === 'auto' &&
      now - marker.start < 2
    )
      skip();
  }, [valid, marker?.start, mode, media?.paused]);
  useEffect(() => {
    if (!valid || undo !== undefined) return;
    const key = (event: KeyboardEvent) => {
      if (
        event.key !== 'Enter' ||
        !event.shiftKey ||
        event.ctrlKey ||
        event.altKey ||
        event.metaKey ||
        event.repeat ||
        event.defaultPrevented
      )
        return;
      if (
        event.target instanceof HTMLElement &&
        event.target.closest('input,textarea,select,[contenteditable=true]')
      )
        return;
      event.preventDefault();
      event.stopPropagation();
      skip();
    };
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  });
  if (hidden || mode === 'off') return null;
  if (undo !== undefined)
    return (
      <div className="skip-prompt">
        <button
          onClick={() => {
            seek(undo);
            setUndo(undefined);
          }}
        >
          <Undo2 />
          {tr('Undo skip')}
        </button>
      </div>
    );
  if (!valid || !marker) return null;
  return (
    <div className="skip-prompt">
      <button onClick={skip}>
        <SkipForward />
        {tr('Skip ' + marker.name)} · {clock(marker.end)}
      </button>
      <button aria-label={tr('Dismiss skip')} onClick={() => dismiss((d) => [...d, marker.start])}>
        <X />
      </button>
    </div>
  );
}

type Job = { active: boolean; phase: string; progress: number | null; result: string };
const choices = {
  accurate: 'Accurate',
  copy: 'Fast copy',
  quality: 'High quality',
  small: 'Compressed',
  custom: 'Custom',
};
type Props = { media: Media; seek: (t: number) => void; inRoom: boolean; initialTab?: string };
export function Capture({ media: m, seek, inRoom, initialTab = 'Clip' }: Props) {
  const tr = useText(captureLanguages);
  const duration = m.duration ?? 0;
  const { details: d, generation } = m;
  const [tab, choose] = useState(initialTab);
  useEffect(() => choose(initialTab), [initialTab]);
  const [start, markIn] = useState(() => floor(m.position, duration));
  const [end, markOut] = useState(() => floor(m.position + 10, duration));
  const [mode, setMode] = useState('accurate');
  const [container, setContainer] = useState('mp4');
  const [frame, setFrame] = useState('subtitles');
  const [image, setImage] = useState('png');
  const [audio, setAudio] = useState(String(d.audioId ?? ''));
  const [text, setText] = useState(false);
  const [size, resize] = useState(0);
  const [rate, setRate] = useState(0);
  const [gifSize, gifResize] = useState(480);
  const [gifRate, setGifRate] = useState(12);
  const [encoder, setEncoder] = useState('libx264');
  const [kbps, setBitrate] = useState(3000);
  const [repeat, setRepeat] = useState(true);
  const [dither, setDither] = useState(true);
  const [crop, setCrop] = useState(0);
  const [copy, setCopy] = useState(false);
  const [loop, setLoop] = useState(false);
  const [job, setJob] = useState<Job>();
  const [note, feedback] = useState('');
  const [option, setOption] = useState(preference);
  const [segment, select] = useState<Segment['name']>('Opening');
  const [analyzing, scan] = useState(false);
  const tabFrame = tab === 'Frame',
    gif = tab === 'GIF',
    fast = tab === 'Clip' && mode === 'copy';
  const sdr = frame === 'sdr';
  const hdr = d.seekable && d.primaries === 'bt.2020' && (d.transfer === 'pq' || d.transfer === 'hlg');
  const format = gif ? 'gif' : tabFrame ? (sdr ? 'png' : image) : container;
  const frameLength = d.fps ? 1 / d.fps : 0.04;
  const length = end - start;
  const valid = d.seekable && length >= 0.04 && end <= duration && start >= 0 && (!gif || length <= 30);
  const allowSub =
    !!d.subtitleId &&
    (!fast ||
      (container === 'mkv' && !d.tracks.find((t) => t.kind === 'sub' && t.id === d.subtitleId)?.external));
  const tracks = d.tracks.filter((t) => t.kind === 'audio' && !t.external);
  const frameStep = (value: number) =>
    api('control', { generation, control: { type: 'frame', value } }).catch((e) => feedback(String(e)));
  const polling = useRef(0);
  function poll() {
    const seq = ++polling.current;
    const refresh = async () => {
      try {
        const next = await api<Job>('export_status');
        if (polling.current !== seq || !next) return;
        setJob(next);
        if (next.active)
          window.setTimeout(() => {
            if (polling.current === seq) void refresh();
          }, 375);
      } catch (e) {
        if (polling.current === seq) feedback(String(e));
      }
    };
    void refresh();
  }
  useEffect(() => {
    poll();
    return () => {
      polling.current++;
    };
  }, []);
  useEffect(() => {
    if (inRoom || !valid || tabFrame) setLoop(false);
    else if (
      loop &&
      !m.paused &&
      !m.seekPending &&
      !d.seeking &&
      (m.position >= end || m.position < start - 0.3)
    )
      seek(start);
  }, [loop, m.position, m.paused, inRoom, valid, tabFrame, start, end]);
  function preview() {
    if (loop) {
      setLoop(false);
      return;
    }
    seek(start);
    if (m.paused)
      void api('toggle_pause').catch((e) => {
        feedback(String(e));
        setLoop(false);
      });
    setLoop(true);
  }
  async function submit() {
    feedback('');
    setJob({ active: true, result: '', progress: null, phase: 'Preparing' });
    const task = api<string>('export_media', {
      recipe: {
        generation,
        mode: tabFrame ? 'frame' : gif ? 'gif' : mode,
        format,
        frame,
        start,
        end,
        audio: tracks.some((t) => String(t.id) === audio) ? Number(audio) : null,
        subtitles: text && allowSub ? (fast ? 'keep' : 'burn') : 'none',
        encoder,
        width: gif ? gifSize : size,
        fps: gif ? gifRate : rate,
        kbps,
        repeat,
        dither,
        crop,
        clipboard: copy,
      },
    });
    const timer = window.setTimeout(poll, 180);
    try {
      feedback(await task);
    } catch (e) {
      feedback(String(e));
    } finally {
      window.clearTimeout(timer);
      polling.current++;
      setJob(undefined);
    }
  }
  async function detect() {
    scan(true);
    feedback('');
    try {
      const match = await api<{ start: number; end: number }>('find_opening', { generation });
      if (match) {
        markIn(match.start);
        markOut(match.end);
        select('Opening');
        feedback('Similar audio found. Preview the selection and confirm before using it.');
      }
    } catch (e) {
      feedback(String(e));
    } finally {
      scan(false);
    }
  }
  function marks(label: string, t: number, change: (v: number) => void) {
    return (
      <section className="mark">
        <button onClick={() => change(floor(m.position, duration))} title={'Use current time for ' + label}>
          {label === 'In' ? <ChevronFirst /> : <ChevronLast />}
          {tr('Set ' + label.toLowerCase())}
        </button>
        <div>
          <button
            disabled={!t}
            aria-label={tr(label + ' minus one frame')}
            onClick={() => change(floor(t - frameLength, duration))}
          >
            −
          </button>
          <input
            type="number"
            min="0"
            max={duration}
            step=".001"
            aria-label={tr(label + ' seconds')}
            value={t}
            onChange={(e) => change(floor(Number(e.target.value), duration))}
          />
          <button
            disabled={t >= duration}
            aria-label={tr(label + ' plus one frame')}
            onClick={() => change(floor(t + frameLength, duration))}
          >
            +
          </button>
        </div>
        <button onClick={() => seek(t)} title={'Go to ' + label}>
          <ArrowUpRight size={12} aria-hidden /> {stamp(t)}
        </button>
      </section>
    );
  }
  // Rough bits per pixel per frame for the CRF modes. Actual complexity varies.
  const ratio = !fast && size && d.width ? Math.min(1, size / d.width) : 1;
  const bpp = mode === 'quality' ? 0.24 : mode === 'small' ? 0.045 : 0.1;
  const rough =
    (ratio * ratio * (d.width || 1280) * (d.height || 720) * ((!fast && rate) || d.fps || 24) * bpp) / 1000;
  const approximate = gif
    ? length * gifSize * gifSize * gifRate * 0.45
    : length * 125 * ((mode === 'custom' ? kbps : rough) + (audio ? 192 : 0));
  const field = (label: string, control: React.ReactNode) => (
    <label className="field">
      {tr(label)}
      {control}
    </label>
  );
  return (
    <div className="capture">
      <div className="segments">
        {['Clip', 'GIF', 'Frame'].map((t) => (
          <button key={t} aria-pressed={tab === t} onClick={() => choose(t)}>
            {tr(t)}
          </button>
        ))}
      </div>
      {tabFrame ? (
        <>
          <div className="c-time">
            <button className="small" onClick={() => void frameStep(-1)} disabled={!m.paused || inRoom}>
              {tr('Previous frame')}
            </button>
            <span>{stamp(m.position)}</span>
            <button className="small" onClick={() => void frameStep(1)} disabled={!m.paused || inRoom}>
              {tr('Next frame')}
            </button>
          </div>
          {field(
            'Capture',
            <select value={frame} onChange={(e) => setFrame(e.target.value)}>
              {hdr && <option value="sdr">HDR → SDR · PNG</option>}
              <option value="video">{tr('Video only')}</option>
              <option value="subtitles">{tr('With subtitles')}</option>
              <option value="window">{tr('As displayed')}</option>
            </select>,
          )}
          {field(
            'Image format',
            <select disabled={sdr} value={sdr ? 'png' : image} onChange={(e) => setImage(e.target.value)}>
              {['png', 'jpg', 'webp'].map((f) => (
                <option key={f} value={f}>
                  {f.toUpperCase()}
                </option>
              ))}
            </select>,
          )}
          <p>
            {sdr
              ? tr('Source frame at current time. Local HDR video only, without subtitles or effects.')
              : frame === 'window'
                ? tr(
                    'Renderer output at window size, without player controls. Display-only HDR and driver effects may differ.',
                  )
                : tr('Source resolution with the selected mpv capture mode. Pause for frame stepping.')}
          </p>
        </>
      ) : (
        <>
          <div className="cut-markers">
            {marks('In', start, markIn)}
            {marks('Out', end, markOut)}
          </div>
          <div className="cut-track" dir="ltr">
            <div
              style={{
                left: (start / (duration || 1)) * 100 + '%',
                width: (Math.max(0, length) / (duration || 1)) * 100 + '%',
              }}
            />
            <input
              type="range"
              min="0"
              max={duration}
              step=".001"
              aria-label={tr('In point')}
              value={start}
              onChange={(e) => markIn(Number(e.target.value))}
            />
            <input
              type="range"
              min="0"
              max={duration}
              step=".001"
              aria-label={tr('Out point')}
              value={end}
              onChange={(e) => markOut(Number(e.target.value))}
            />
          </div>
          <div className="c-time">
            <span>
              {valid
                ? length.toFixed(3) + ' s'
                : !d.seekable
                  ? tr('Not seekable')
                  : gif && length > 30
                    ? tr('30 s maximum')
                    : tr('Check selection')}
            </span>
            <button className="small" disabled={!valid || inRoom} aria-pressed={loop} onClick={preview}>
              {tr(loop ? 'Stop preview' : 'Loop preview')}
            </button>
          </div>
          {gif ? (
            <>
              {field(
                'Repeat',
                <input type="checkbox" checked={repeat} onChange={(e) => setRepeat(e.target.checked)} />,
              )}
              {field(
                'Dither',
                <input type="checkbox" checked={dither} onChange={(e) => setDither(e.target.checked)} />,
              )}
              {field(
                tr('Crop each edge') + ' · ' + crop + '%',
                <input
                  type="range"
                  min={0}
                  max={40}
                  value={crop}
                  onChange={(e) => setCrop(+e.target.value)}
                />,
              )}
            </>
          ) : (
            <>
              {field(
                'Export mode',
                <select
                  value={mode}
                  onChange={(e) => {
                    setMode(e.target.value);
                    setText(false);
                  }}
                >
                  {Object.entries(choices).map(([id, name]) => (
                    <option key={id} value={id}>
                      {tr(name)}
                    </option>
                  ))}
                </select>,
              )}
              {field(
                'Container',
                <select
                  value={container}
                  onChange={(e) => {
                    setContainer(e.target.value);
                    setText(false);
                  }}
                >
                  {['mp4', 'mkv', 'webm'].map((f) => (
                    <option key={f} value={f}>
                      {f.toUpperCase()}
                    </option>
                  ))}
                </select>,
              )}
              <p>
                {fast
                  ? tr('Original codecs. Starts at a nearby keyframe. May include earlier footage.')
                  : format === 'webm'
                    ? 'VP9 video · Opus audio'
                    : mode === 'custom'
                      ? 'AAC audio. GPU encoding requires a compatible driver.'
                      : 'H.264 video · AAC audio'}
              </p>
              {mode === 'custom' && (
                <>
                  {format !== 'webm' &&
                    field(
                      'Encoder',
                      <select value={encoder} onChange={(e) => setEncoder(e.target.value)}>
                        <option value="libx264">H.264 · CPU</option>
                        <option value="libx265">HEVC · CPU</option>
                        <option value="libsvtav1">AV1 · CPU</option>
                        <option value="h264_nvenc">H.264 · NVIDIA</option>
                        <option value="h264_qsv">H.264 · Intel</option>
                        <option value="h264_amf">H.264 · AMD</option>
                      </select>,
                    )}
                  {field(
                    'Video kbps',
                    <input
                      type="number"
                      value={kbps}
                      min={128}
                      max={100000}
                      onChange={(e) => setBitrate(Number(e.target.value))}
                    />,
                  )}
                </>
              )}
              {field(
                'Audio track',
                <select
                  value={tracks.some((t) => String(t.id) === audio) ? audio : ''}
                  onChange={(e) => setAudio(e.target.value)}
                >
                  <option value="">{tr('No audio')}</option>
                  {tracks.map((t) => (
                    <option key={t.id} value={t.id}>
                      {trackName(t)}
                    </option>
                  ))}
                </select>,
              )}
            </>
          )}
          {!fast && (
            <>
              {field(
                'Maximum width',
                <select
                  value={gif ? gifSize : size}
                  onChange={(e) => (gif ? gifResize : resize)(+e.target.value)}
                >
                  {(gif ? [320, 480, 640, 960] : [0, 640, 854, 1280, 1920, 2560, 3840]).map((n) => (
                    <option key={n} value={n}>
                      {n ? n + ' px' : tr('Original')}
                    </option>
                  ))}
                </select>,
              )}
              {field(
                'Frame rate',
                <select
                  value={gif ? gifRate : rate}
                  onChange={(e) => (gif ? setGifRate : setRate)(+e.target.value)}
                >
                  {(gif ? [8, 12, 15, 20, 24] : [0, 24, 25, 30, 50, 60]).map((n) => (
                    <option key={n} value={n}>
                      {n ? n + ' fps' : tr('Original')}
                    </option>
                  ))}
                </select>,
              )}
            </>
          )}
          {field(
            fast ? 'Keep subtitle track' : 'Burn current subtitles',
            <input
              type="checkbox"
              checked={text && allowSub}
              disabled={!allowSub}
              onChange={(e) => setText(e.target.checked)}
            />,
          )}
          {!allowSub && (
            <p>
              {fast
                ? tr('Select MKV and an embedded track to keep subtitles.')
                : tr('Select a text subtitle to burn it into the video.')}
            </p>
          )}
          {valid && approximate > 0 && (
            <p>
              {tr('Estimate')} · {(approximate / 1e6).toFixed(1)} MB · {tr('actual size varies')}
            </p>
          )}
        </>
      )}
      {field(
        'Copy saved file to clipboard',
        <input type="checkbox" checked={copy} onChange={(e) => setCopy(e.target.checked)} />,
      )}
      {job?.active ? (
        <div className="encoding">
          <span role="status">{tr(job.phase)}</span>
          <button
            className="small"
            onClick={() => void api('cancel_export').catch((e) => feedback(String(e)))}
          >
            {tr('Cancel export')}
          </button>
          <progress aria-label={tr(job.phase)} value={job.progress ?? undefined} max="1" />
        </div>
      ) : (
        <button
          className="primary save"
          disabled={(!tabFrame && !valid) || analyzing}
          onClick={() => void submit()}
        >
          {tabFrame ? <Camera /> : <Scissors />}
          {tr(tabFrame ? 'Save frame…' : gif ? 'Save GIF…' : 'Save clip…')}
        </button>
      )}
      {(note || job?.result) && (
        <p role="status" className="outcome">
          {tr(note || job?.result || '')}
        </p>
      )}
      {!tabFrame && (
        <details>
          <summary>{tr('Skip suggestions')}</summary>
          {field(
            'Named chapters',
            <select
              value={option}
              onChange={(e) => {
                const option = e.target.value as Options;
                setOption(option);
                write(optionsKey, option);
                update({ generation, option });
              }}
            >
              <option value="off">{tr('Off')}</option>
              <option value="ask">{tr('Ask first')}</option>
              <option value="auto">{tr('Auto · at start')}</option>
            </select>,
          )}
          <p>
            {tr(
              'Uses explicit chapter labels. Skips are unavailable in rooms. You can adjust a range above and use it for this video only.',
            )}
          </p>
          <button
            className="small"
            disabled={analyzing || job?.active || !d.seekable}
            onClick={() => void detect()}
          >
            {tr(analyzing ? 'Comparing audio…' : 'Compare with another episode…')}
          </button>
          {analyzing && (
            <button
              className="small"
              onClick={() => void api('cancel_export').catch((e) => feedback(String(e)))}
            >
              {tr('Cancel comparison')}
            </button>
          )}
          <p>{tr('Compares opening audio locally. Check the match before adding it.')}</p>
          {field(
            'Selection label',
            <select value={segment} onChange={(e) => select(e.target.value as Segment['name'])}>
              <option value="Opening">{tr('Opening')}</option>
              <option value="Ending">{tr('Ending')}</option>
              <option value="Recap">{tr('Recap')}</option>
            </select>,
          )}
          <button
            className="small"
            disabled={!valid || inRoom || option === 'off'}
            onClick={() => {
              update({ generation, segment: { name: segment, start, end } });
              feedback('Close this panel to use your skip suggestion.');
            }}
          >
            {tr('Use this selection')}
          </button>
        </details>
      )}
    </div>
  );
}
