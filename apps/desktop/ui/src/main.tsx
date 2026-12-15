import { open } from '@tauri-apps/plugin-dialog';
import { useEffect, useRef, useState, type ReactNode, type MouseEvent } from 'react';
import { createRoot } from 'react-dom/client';
import { getVersion } from '@tauri-apps/api/app';
import {
  AudioLines,
  Camera,
  ChevronLeft,
  ChevronRight,
  Copy,
  Cpu,
  EllipsisVertical,
  FolderOpen,
  Gauge,
  Layers,
  Link,
  ListVideo,
  LockKeyhole,
  Maximize,
  Minimize,
  Minus,
  MonitorPlay,
  Music2,
  Pause,
  Pin,
  Play,
  Ratio,
  Repeat,
  RotateCcw,
  RotateCw,
  Settings as Gear,
  SkipBack,
  SkipForward,
  Square,
  Subtitles,
  Sun,
  UnlockKeyhole,
  Volume1,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import {
  api,
  applyTheme,
  aspectNames,
  aspects,
  clock,
  engineOptions,
  native,
  preferences,
  read,
  speeds,
  storageKey,
  trackName,
  write,
  type Command,
  type Patch,
  type Snapshot,
  type Track,
} from './model';
import { actions, bindings, shortcut, type Action, Shortcuts } from './shortcuts';
import { Drawer, Menu, Timeline, type Popup, type Item } from './Overlay';
import { Settings } from './Settings';
import { Queue, useQueue } from './Queue';
import './style.css';

const initial = preferences();
applyTheme(initial);
const drawers = {
  settings: 'Settings',
  playlist: 'Playlist',
  recent: 'Playlist',
  help: 'Keyboard shortcuts',
  stream: 'Open stream',
  go: 'Go to time',
};
type Panel = keyof typeof drawers;
const formatSpeed = (n: number) => (Number.isInteger(n) ? n.toFixed(1) + '×' : Number(n.toFixed(2)) + '×');
const timeDelta = (v: number) => (v > 0 ? '+' : '') + v.toFixed(1) + 's';
const nextValue = <T,>(values: T[], value: T) => values[(values.indexOf(value) + 1) % values.length];

function Button({
  label,
  click,
  children,
  className = '',
  disabled,
  pressed,
}: {
  label: string;
  click: (event: MouseEvent<HTMLButtonElement>) => void;
  children: ReactNode;
  className?: string;
  disabled?: boolean;
  pressed?: boolean;
}) {
  return (
    <button
      className={'icon ' + className}
      title={label}
      aria-label={label}
      onClick={click}
      disabled={disabled}
      aria-pressed={pressed}
    >
      {children}
    </button>
  );
}

function App() {
  const [snapshot, setSnapshot] = useState<Snapshot>();
  const [p, setPreferences] = useState(initial);
  const [version, setVersion] = useState('');
  const [toast, showToast] = useState('');
  const [logs, setLogs] = useState<string[]>([]);
  const [stats, setStats] = useState(false);
  const [drawer, setDrawer] = useState<Panel>();
  const [section, setSection] = useState(-1);
  const [popup, setPopup] = useState<Popup>();
  // Follow the last actual pointer on hybrids. A connected touchscreen alone
  // should not force touch layout for someone using a mouse.
  const [touch, setTouch] = useState(() => matchMedia('(pointer: coarse)').matches);
  const [extra, expand] = useState(false);
  const [locked, lock] = useState(false);
  const [awake, wake] = useState(true);
  const [typing, setTyping] = useState('');
  const [volumeDraft, draftVolume] = useState<number>();
  const trigger = useRef<HTMLElement | null>(null);
  const toastTimer = useRef<number>(0);
  const hideTimer = useRef<number>(0);
  const lastVolume = useRef<number | undefined>(undefined);
  const sending = useRef(false);
  const media = snapshot?.playback;
  const details = media?.details;
  const loaded = media?.status === 'ready' || media?.status === 'ended';
  const playing = loaded && !media.paused && media.status !== 'ended';
  const seekable = !!(loaded && details?.seekable);
  const volume = volumeDraft ?? media?.volume ?? 75;
  const speed = details?.speed || 1;
  const full = snapshot?.fullscreen;
  const tracks = (kind: string) => details?.tracks.filter((t) => t.kind === kind) ?? [];
  const audio = tracks('audio').find((t) => t.id === details?.audioId);
  const sub = details?.subtitlesVisible ? tracks('sub').find((t) => t.id === details?.subtitleId) : undefined;
  const canOpen = native && !!snapshot && !snapshot.engineError;
  const issues = media?.error || snapshot?.engineError || snapshot?.profileError;

  function log(text: string) {
    setLogs((list) => [new Date().toLocaleTimeString() + ' ' + text, ...list].slice(0, 80));
  }
  function notify(text: string) {
    showToast(text);
    clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => showToast(''), 1900);
  }
  function failure(e: unknown) {
    notify(String(e));
    log(String(e));
  }
  const queue = useQueue(snapshot, p, notify);
  const command: Command = async (name, args, feedback) => {
    try {
      await api(name, args);
      if (feedback) notify(feedback);
      return true;
    } catch (e) {
      failure(e);
      return false;
    }
  };
  const control = (type: string, value?: unknown, feedback?: string) =>
    command('control', { control: value === undefined ? { type } : { type, value } }, feedback);
  const windowAction = (action: string) => command('window_action', { action });
  const options = JSON.stringify(engineOptions(p));
  const patch: Patch = (delta) => {
    const updated = { ...p, ...delta };
    if (!updated.history && p.history) queue.history([]);
    if (!write(storageKey, updated)) notify('Unable to save preferences');
    setPreferences(updated);
    applyTheme(updated);
  };

  useEffect(() => {
    const query = matchMedia('(prefers-color-scheme: light)');
    const change = () => applyTheme(p);
    change();
    query.addEventListener('change', change);
    return () => query.removeEventListener('change', change);
  }, [p]);
  useEffect(() => {
    if (!native) return;
    void command('configure', { options: JSON.parse(options) });
  }, [options]);
  useEffect(() => {
    if (!native) return;
    void getVersion().then(setVersion).catch(failure);
    let closed = false;
    let timer = 0;
    async function update() {
      try {
        const state = await api<Snapshot>('snapshot');
        if (!closed) {
          setSnapshot(state);
          for (const warning of state.playback.warnings) log('mpv · ' + warning);
        }
      } catch (e) {
        if (!closed) failure(e);
      }
      if (!closed) timer = window.setTimeout(update, 200);
    }
    const saved = read<{ volume?: number; muted?: boolean }>('openplayer.sound', {});
    async function init() {
      if (Number.isFinite(saved.volume)) await command('set_volume', { volume: saved.volume });
      if (saved.muted === true) await command('toggle_mute');
      void update();
    }
    void init();
    return () => {
      closed = true;
      clearTimeout(timer);
    };
  }, []);
  useEffect(() => {
    if (media) write('openplayer.sound', { volume: media.volume, muted: media.muted });
  }, [media?.volume, media?.muted]);
  useEffect(() => {
    if (media) log([media.status, media.decoder, media.error].filter(Boolean).join(' · '));
  }, [media?.status, media?.decoder]);
  useEffect(() => {
    if (issues) log(issues);
  }, [issues]);

  const pinned = !!(
    drawer ||
    popup ||
    !playing ||
    queue.busy ||
    queue.resume ||
    issues ||
    details?.buffering
  );
  function activity(event?: Event) {
    if (event instanceof PointerEvent && event.pointerType) {
      setTouch(event.pointerType === 'touch' || event.pointerType === 'pen');
    }
    wake(true);
    clearTimeout(hideTimer.current);
    if (pinned || locked) return;
    hideTimer.current = window.setTimeout(() => {
      const hover =
        !touch && document.querySelector('.hud button:hover,.hud input:hover,.volume:hover,.rail:hover');
      if (document.hasFocus() && !hover && !document.querySelector('.hud :focus-visible,.hud :active')) {
        expand(false);
        wake(false);
      }
    }, p.hide * 1000);
  }
  useEffect(() => {
    activity();
    window.addEventListener('pointermove', activity);
    window.addEventListener('pointerdown', activity);
    window.addEventListener('pointerup', activity);
    window.addEventListener('pointercancel', activity);
    window.addEventListener('keyup', activity);
    window.addEventListener('focus', activity);
    window.addEventListener('blur', activity);
    return () => {
      clearTimeout(hideTimer.current);
      window.removeEventListener('pointermove', activity);
      window.removeEventListener('pointerdown', activity);
      window.removeEventListener('pointerup', activity);
      window.removeEventListener('pointercancel', activity);
      window.removeEventListener('keyup', activity);
      window.removeEventListener('focus', activity);
      window.removeEventListener('blur', activity);
    };
  }, [pinned, p.hide, locked, touch]);
  function dismiss() {
    setPopup(undefined);
    setDrawer(undefined);
    setTyping('');
    trigger.current?.focus({ preventScroll: true });
  }
  function panel(name: Panel, page = -1) {
    if (!drawer && !popup) trigger.current = document.activeElement as HTMLElement;
    setPopup(undefined);
    setSection(page);
    setTyping('');
    setDrawer(drawer === name && section === page ? undefined : name);
  }
  function menu(name: string, x: number, y: number) {
    if (locked) return;
    trigger.current = document.activeElement as HTMLElement;
    setDrawer(undefined);
    setPopup(popup?.name === name ? undefined : { name, x, y });
  }
  function anchor(name: string) {
    return (e: MouseEvent<HTMLButtonElement>) => {
      const rect = e.currentTarget.getBoundingClientRect();
      menu(name, rect.left > innerWidth / 2 ? rect.right - 286 : rect.left, rect.bottom + 6);
    };
  }
  function seek(position: number) {
    if (!seekable) return;
    void command('seek', { position: Math.max(0, position) });
  }
  function jump(delta: number) {
    if (seekable) {
      seek((media?.position ?? 0) + delta);
      notify((delta > 0 ? '+' : '') + delta + 's');
    }
  }
  function adjustSpeed(value: number) {
    const rate = Math.max(0.25, Math.min(4, Number(value.toFixed(2))));
    void control('speed', rate, 'Speed · ' + formatSpeed(rate));
  }
  async function adjustVolume(value: number) {
    const level = Math.min(p.volumeCap, Math.max(0, Math.round(value)));
    lastVolume.current = level;
    draftVolume(level);
    notify('Volume · ' + level + '%');
    if (sending.current) return;
    sending.current = true;
    while (lastVolume.current !== undefined) {
      const next = lastVolume.current;
      lastVolume.current = undefined;
      await command('set_volume', { volume: next });
    }
    sending.current = false;
    draftVolume(undefined);
  }
  function delay(kind: 'subtitleDelay' | 'audioDelay', value: number) {
    void control(
      kind,
      Number(value.toFixed(2)),
      (kind === 'audioDelay' ? 'Audio' : 'Subtitle') + ' delay · ' + timeDelta(value),
    );
  }
  function chooseTrack(track?: Track) {
    void control(
      track?.kind === 'audio' ? 'audio' : 'subtitle',
      track?.id ?? null,
      track ? trackName(track) : 'Subtitles · Off',
    );
  }
  function cycleTrack(kind: 'audio' | 'sub') {
    const list = tracks(kind);
    if (!list.length) {
      notify('No ' + (kind === 'sub' ? 'subtitle' : 'audio') + ' tracks');
      return;
    }
    const current = kind === 'audio' ? audio : sub;
    const next = list.findIndex((t) => t.id === current?.id) + 1;
    chooseTrack(kind === 'audio' ? list[next % list.length] : list[next]);
  }
  async function addSubtitle() {
    try {
      const file = await open({ filters: [{ name: 'Subtitles', extensions: ['srt', 'ass', 'vtt'] }] });
      if (file) await control('loadSubtitle', file, 'Subtitles loaded');
    } catch (e) {
      failure(e);
    }
  }
  function aspect(value: keyof typeof aspectNames) {
    patch({ aspect: value });
    notify('Aspect · ' + aspectNames[value]);
  }
  function chapter(delta: number) {
    const position = media?.position ?? 0;
    const markers = details?.chapters ?? [];
    const target =
      delta > 0
        ? markers.find((c) => c.time > position + 0.1)
        : markers.filter((c) => c.time < position - 1).at(-1);
    if (target) seek(target.time);
    else if (delta < 0) seek(0);
  }
  function decoder() {
    const next = (media?.hasVideo ? !media.decoder : p.decoder === 'sw') ? 'd3d11va' : 'sw';
    patch({ decoder: next });
    notify(next === 'sw' ? 'Software decoding' : 'D3D11VA requested');
  }
  function execute(key: Action) {
    const at = media?.position ?? 0;
    switch (key) {
      case 'escape':
        if (drawer || popup) dismiss();
        else if (full) void windowAction('fullscreen');
        else expand(false);
        break;
      case 'open':
        void queue.browse();
        break;
      case 'append':
        void queue.browse(false, 'append');
        break;
      case 'recent':
        panel('recent');
        break;
      case 'play':
        if (loaded) void command('toggle_pause', {}, playing ? 'Paused' : 'Playing');
        else if (canOpen) void queue.browse();
        break;
      case 'stop':
        void command('stop');
        break;
      case 'prev':
        queue.advance(-1);
        break;
      case 'next':
        queue.advance(1);
        break;
      case 'full':
        void windowAction('fullscreen');
        break;
      case 'back':
        jump(-p.step);
        break;
      case 'forward':
        jump(p.step);
        break;
      case 'fineBack':
        jump(-p.fine);
        break;
      case 'fineForward':
        jump(p.fine);
        break;
      case 'largeBack':
        jump(-p.large);
        break;
      case 'largeForward':
        jump(p.large);
        break;
      case 'rewind':
        jump(-10);
        break;
      case 'skip':
        jump(10);
        break;
      case 'go':
        panel('go');
        break;
      case 'previousChapter':
        chapter(-1);
        break;
      case 'nextChapter':
        chapter(1);
        break;
      case 'frameBack':
      case 'frameForward':
        if (loaded && media.paused) void control('frame', key === 'frameBack' ? -1 : 1);
        break;
      case 'louder':
        void adjustVolume(volume + 5);
        break;
      case 'quieter':
        void adjustVolume(volume - 5);
        break;
      case 'mute':
        void command('toggle_mute', {}, media?.muted ? 'Sound on' : 'Muted');
        break;
      case 'slower':
        adjustSpeed(speed - 0.1);
        break;
      case 'faster':
        adjustSpeed(speed + 0.1);
        break;
      case 'normal':
        adjustSpeed(1);
        break;
      case 'audio':
        cycleTrack('audio');
        break;
      case 'sub':
        cycleTrack('sub');
        break;
      case 'visibility':
        void control('toggleSubtitles', undefined, sub ? 'Subtitles · Off' : 'Subtitles · On');
        break;
      case 'loadSub':
        void addSubtitle();
        break;
      case 'earlier':
        delay('subtitleDelay', (details?.subtitleDelay ?? 0) - 0.1);
        break;
      case 'later':
        delay('subtitleDelay', (details?.subtitleDelay ?? 0) + 0.1);
        break;
      case 'resetDelay':
        delay('subtitleDelay', 0);
        break;
      case 'aspect':
        aspect(nextValue(aspects, p.aspect));
        break;
      case 'deinterlace':
        patch({ deinterlace: nextValue(['auto', 'on', 'off'], p.deinterlace) });
        break;
      case 'loopA':
        void control('loopA', at, 'Loop start · ' + clock(at));
        break;
      case 'loopB':
        if (details?.loopA == null || at <= details.loopA) notify('Choose a start before the end');
        else void control('loopB', at, 'Loop end · ' + clock(at));
        break;
      case 'clearLoop':
        void control('clearLoop', undefined, 'Loop cleared');
        break;
      case 'screenshot':
        if (media?.hasVideo)
          void api<string>('screenshot')
            .then((path) => notify('Saved · ' + path))
            .catch(failure);
        break;
      case 'playlist':
        panel('playlist');
        break;
      case 'pin':
        void windowAction('pin');
        notify(snapshot?.pinned ? 'Unpinned' : 'Always on top');
        break;
      case 'lock':
        dismiss();
        lock(!locked);
        break;
      case 'settings':
        panel('settings');
        break;
      case 'help':
        panel('help');
        break;
      case 'stats':
        setStats(!stats);
        break;
    }
  }
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      activity();
      if (e.isComposing || e.defaultPrevented) return;
      const el = e.target as HTMLElement;
      if (el.closest?.('[data-record=true]')) return;
      if (
        e.key !== 'Escape' &&
        el.closest?.('input:not([type=range]),select,textarea,[contenteditable=true]')
      )
        return;
      if (e.key === ' ' && el.matches('button:focus-visible')) return;
      if (
        el.matches('input[type=range]') &&
        ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'].includes(e.key)
      )
        return;
      const action = shortcut(p, e);
      if (!action) return;
      e.preventDefault();
      if (locked && action !== 'lock') return;
      if (
        e.repeat &&
        ![
          'louder',
          'quieter',
          'back',
          'forward',
          'fineBack',
          'fineForward',
          'largeBack',
          'largeForward',
          'rewind',
          'skip',
          'frameForward',
          'frameBack',
          'earlier',
          'later',
        ].includes(action)
      )
        return;
      execute(action);
    };
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  });

  function item(key: Action, disabled = false, label = actions[key][0]): Item {
    return { label, disabled, action: () => execute(key), shortcut: bindings(p, key)[0] };
  }
  function label(key: Action, name = actions[key][0]) {
    const chord = bindings(p, key)[0];
    return chord ? name + ' (' + chord + ')' : name;
  }
  function trackMenu(kind: 'audio' | 'sub'): Item[] {
    const isSub = kind === 'sub';
    const field = isSub ? 'subtitleDelay' : 'audioDelay';
    const amount = details?.[field] ?? 0;
    return [
      ...tracks(kind).map((t) => ({
        label: trackName(t),
        action: () => chooseTrack(t),
        selected: t === (isSub ? sub : audio),
      })),
      ...(isSub
        ? [
            { label: 'Off', action: () => chooseTrack(), selected: !sub },
            item('loadSub', !loaded),
            item('visibility', !tracks(kind).length),
          ]
        : []),
      {
        label: (isSub ? 'Subtitle' : 'Audio') + ' delay · ' + timeDelta(amount),
        disabled: !loaded,
        children: [
          { label: 'Earlier by 0.1s', action: () => delay(field, amount - 0.1) },
          { label: 'Later by 0.1s', action: () => delay(field, amount + 0.1) },
          { label: 'Reset delay', action: () => delay(field, 0) },
        ],
      },
      { label: 'Language and style', action: () => panel('settings', 3) },
    ];
  }
  const menus: Record<string, Item[]> = {
    Speed: speeds.map((rate) => ({
      label: rate === 1 ? 'Reset · 1.0×' : formatSpeed(rate),
      selected: rate === speed,
      action: () => adjustSpeed(rate),
    })),
    Audio: trackMenu('audio'),
    Subtitles: trackMenu('sub'),
    Aspect: aspects.map((value) => ({
      label: aspectNames[value],
      selected: p.aspect === value,
      action: () => aspect(value),
    })),
    Profiles: [
      { label: 'Default', selected: true },
      { label: 'Anime · Stage 4', disabled: true },
      { label: 'Live-Action · Stage 4', disabled: true },
      { label: 'Video settings', action: () => panel('settings', 2) },
    ],
    Loop: [
      item('loopA', !seekable, 'Start · ' + (details?.loopA != null ? clock(details.loopA) : 'Set A')),
      item('loopB', !seekable, 'End · ' + (details?.loopB != null ? clock(details.loopB) : 'Set B')),
      item('clearLoop', !loaded),
    ],
    Chapters: [
      item('go', !seekable),
      item('previousChapter', !details?.chapters.length),
      item('nextChapter', !details?.chapters.length),
      ...(details?.chapters.map((c) => ({
        label: clock(c.time) + ' · ' + c.title,
        action: () => seek(c.time),
      })) ?? []),
    ],
  };
  const group = (name: string, title = name) => ({ label: title, children: menus[name] });
  menus.More = [
    item('play', !canOpen, playing ? 'Pause' : 'Play'),
    item('stop', !media?.fileName),
    item('open', !canOpen),
    { label: 'Open URL / Stream', action: () => panel('stream'), disabled: !canOpen },
    { label: 'Open folder', action: () => void queue.browse(true), disabled: !canOpen },
    item('recent'),
    group('Speed', 'Playback speed'),
    group('Audio', 'Audio track'),
    group('Subtitles', 'Subtitle track'),
    group('Aspect', 'Aspect ratio & zoom'),
    {
      label:
        'Decoder · ' + (media?.hasVideo ? (media.decoder ? 'HW+' : 'SW') : p.decoder === 'sw' ? 'SW' : 'HW+'),
      action: decoder,
    },
    group('Profiles', 'Video & shader profile'),
    item('deinterlace', false, 'Deinterlace · ' + p.deinterlace),
    group('Chapters'),
    group('Loop', 'A–B loop'),
    item('screenshot', !media?.hasVideo),
    item('frameBack', !loaded || !media.paused),
    item('frameForward', !loaded || !media.paused),
    item('playlist'),
    { ...item('pin'), selected: snapshot?.pinned },
    item('stats'),
    item('help'),
    item('settings'),
    { label: 'Check for Updates', action: () => panel('settings', 5) },
  ];
  const onVideo = !!media?.hasVideo;
  const visible = awake || pinned || locked;
  function input(event: React.FormEvent) {
    event.preventDefault();
    if (drawer === 'stream') {
      try {
        const url = new URL(typing);
        if (!['http:', 'https:'].includes(url.protocol) || url.username || url.password) throw Error();
        void queue.add([url.href]);
      } catch {
        notify('Enter a direct HTTP or HTTPS address');
        return;
      }
    } else {
      if (!/^\d+(:[0-5]?\d){0,2}$/.test(typing)) {
        notify('Enter seconds or hh:mm:ss');
        return;
      }
      seek(typing.split(':').reduce((n, s) => n * 60 + Number(s), 0));
    }
    dismiss();
  }
  return (
    <main
      data-input={touch ? 'touch' : 'mouse'}
      className={
        'player' + (onVideo ? ' video' : '') + (visible ? '' : ' asleep') + (locked ? ' locked' : '')
      }
      onContextMenu={(e) => {
        if ((e.target as HTMLElement).closest('input,textarea')) return;
        e.preventDefault();
        menu('More', e.clientX, e.clientY);
      }}
      onMouseDown={(e) => {
        // Keep keyboard activation for tab users without leaving a clicked button
        // focused and intercepting the next global Space command.
        if ((e.target as HTMLElement).closest('.hud button')) e.preventDefault();
      }}
      onPointerDown={(e) => {
        if (popup && !(e.target as HTMLElement).closest('.popup')) setPopup(undefined);
      }}
    >
      <div
        className="surface"
        onClick={() => {
          if (drawer) dismiss();
        }}
        onDoubleClick={() => {
          if (!locked && p.doubleClick !== 'off') execute(p.doubleClick === 'pause' ? 'play' : 'full');
        }}
        onWheel={(e) => {
          if (locked || p.wheel === 'off') return;
          activity();
          if (p.wheel === 'volume') void adjustVolume(volume - Math.sign(e.deltaY) * 5);
          else jump(-Math.sign(e.deltaY) * p.step);
        }}
      />
      {!locked && !onVideo && (
        <div className="welcome">
          <div className="emblem">{loaded ? <Music2 /> : <Play fill="currentColor" />}</div>
          <h1>{media?.status === 'loading' ? 'Opening…' : loaded ? media.fileName : 'OpenPlayer'}</h1>
          {!loaded && (
            <>
              <p>{native ? 'Drop a video, song or folder here' : 'Open files in the Windows desktop app'}</p>
              <div className="line">
                <button className="primary" disabled={!canOpen} onClick={() => execute('open')}>
                  <FolderOpen />
                  Open file
                </button>
                <button className="small" disabled={!canOpen} onClick={() => panel('stream')}>
                  <Link />
                  Open URL
                </button>
              </div>
              {!!queue.recent.length && (
                <button className="recent" onClick={() => panel('recent')}>
                  Recent files <ChevronRight />
                </button>
              )}
            </>
          )}
        </div>
      )}
      {issues && (
        <div role="alert" className="issue">
          {issues}
        </div>
      )}
      {!locked && (
        <div className="hud" inert={!visible}>
          <div className="shade" />
          <header className="header">
            <Button label={label('playlist')} click={() => execute('playlist')}>
              <ChevronLeft />
            </Button>
            <div
              className="title"
              onMouseDown={(e) => {
                if (!full && e.button === 0) void windowAction('drag');
              }}
              title={media?.fileName ?? 'OpenPlayer'}
            >
              {media?.fileName ?? 'OpenPlayer'}
            </div>
            <Button className="pill profiles" label="Video & shader profile" click={anchor('Profiles')}>
              <Layers />
              <span>Default</span>
            </Button>
            <Button className="pill" label="Audio track" click={anchor('Audio')}>
              <AudioLines />
              <span>
                <small>Audio</small>
                {audio?.language.toUpperCase() || audio?.codec.toUpperCase() || 'Auto'}
              </span>
            </Button>
            <Button className="pill" label="Subtitle track" click={anchor('Subtitles')}>
              <Subtitles />
              <span>
                <small>Subtitles</small>
                {sub?.language.toUpperCase() || (sub ? 'On' : 'Off')}
              </span>
            </Button>
            <Button
              className="pill decoder"
              label="Toggle decoder"
              pressed={onVideo ? !!media?.decoder : p.decoder !== 'sw'}
              click={decoder}
            >
              <Cpu />
              {media?.hasVideo ? (media.decoder ? 'HW+' : 'SW') : p.decoder === 'sw' ? 'SW' : 'HW+'}
            </Button>
            <Button label={label('settings')} click={() => execute('settings')}>
              <Gear />
            </Button>
            <Button label="More" click={anchor('More')}>
              <EllipsisVertical />
            </Button>
            {!full && (
              <div className="windows">
                <Button label="Minimize" click={() => void windowAction('minimize')}>
                  <Minus />
                </Button>
                <Button
                  label={snapshot?.maximized ? 'Restore' : 'Maximize'}
                  click={() => void windowAction('maximize')}
                >
                  {snapshot?.maximized ? <Copy /> : <Square />}
                </Button>
                <Button label="Close" click={() => void windowAction('close')}>
                  <X />
                </Button>
              </div>
            )}
          </header>
          {loaded && (
            <div
              className="rail"
              role="group"
              aria-label="Quick tools"
              onPointerLeave={(e) => {
                if (e.pointerType === 'mouse' && !e.currentTarget.contains(document.activeElement))
                  expand(false);
              }}
              onBlur={(e) => {
                if (!touch && !e.currentTarget.contains(e.relatedTarget)) expand(false);
              }}
            >
              <Button label="Playback speed" click={anchor('Speed')} className="speed">
                <Gauge />
                <span>{formatSpeed(speed)}</span>
              </Button>
              <Button label={label('screenshot')} click={() => execute('screenshot')} disabled={!onVideo}>
                <Camera />
              </Button>
              <Button label={label('aspect', aspectNames[p.aspect])} click={() => execute('aspect')}>
                <Ratio />
              </Button>
              <Button label={label('lock')} click={() => execute('lock')}>
                <LockKeyhole />
              </Button>
              <Button label={label('pin')} pressed={snapshot?.pinned} click={() => execute('pin')}>
                <Pin />
              </Button>
              <Button label="Extra tools" pressed={extra} click={() => expand(!extra)}>
                {extra ? <ChevronLeft /> : <ChevronRight />}
              </Button>
              {extra && (
                <div className="extras">
                  <Button label="A–B loop" click={anchor('Loop')}>
                    <Repeat />
                  </Button>
                  <Button label="Chapters" click={anchor('Chapters')}>
                    <ListVideo />
                  </Button>
                  <Button label={label('stats')} click={() => execute('stats')}>
                    <MonitorPlay />
                  </Button>
                  <Button
                    label="Toggle theme"
                    click={() =>
                      patch({ mode: document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark' })
                    }
                  >
                    <Sun />
                  </Button>
                </div>
              )}
            </div>
          )}
          {(loaded || drawer) && (
            <footer>
              <Timeline key={media?.generation} media={media} seek={seek} active={loaded} />
              <div className="transport">
                <div className="metadata">
                  {details?.height ? details.height + 'p' : ''}
                  {details?.fps ? ' · ' + Math.round(details.fps) + ' fps' : ''}
                  {details?.codec ? ' · ' + details.codec.toUpperCase() : ''}
                </div>
                <div className="center">
                  <Button
                    label={label('prev')}
                    disabled={queue.items.length < 2 && !queue.items.some((e) => e !== queue.active)}
                    click={() => execute('prev')}
                  >
                    <SkipBack fill="currentColor" />
                  </Button>
                  <Button label={label('rewind')} disabled={!seekable} click={() => jump(-10)}>
                    <RotateCcw />
                    <small>10</small>
                  </Button>
                  <Button
                    className="play"
                    label={label('play', playing ? 'Pause' : 'Play')}
                    click={() => execute('play')}
                  >
                    {playing ? <Pause fill="currentColor" /> : <Play fill="currentColor" />}
                  </Button>
                  <Button label={label('skip')} disabled={!seekable} click={() => jump(10)}>
                    <RotateCw />
                    <small>10</small>
                  </Button>
                  <Button
                    label={label('next')}
                    disabled={queue.items.length < 2 && !queue.items.some((e) => e !== queue.active)}
                    click={() => execute('next')}
                  >
                    <SkipForward fill="currentColor" />
                  </Button>
                </div>
                <div className="right">
                  <div className="volume pill">
                    <Button label={label('mute')} click={() => execute('mute')}>
                      {media?.muted || volume === 0 ? <VolumeX /> : volume < 50 ? <Volume1 /> : <Volume2 />}
                    </Button>
                    <input
                      type="range"
                      aria-label="Volume"
                      aria-valuetext={Math.round(volume) + '%'}
                      min="0"
                      max={p.volumeCap}
                      value={volume}
                      onChange={(e) => void adjustVolume(+e.target.value)}
                    />
                    <span data-boost={volume > 100}>{Math.round(volume)}%</span>
                  </div>
                  <Button label={label('playlist')} click={() => execute('playlist')}>
                    <ListVideo />
                  </Button>
                  <Button label={label('full')} click={() => execute('full')}>
                    {full ? <Minimize /> : <Maximize />}
                  </Button>
                </div>
              </div>
            </footer>
          )}
        </div>
      )}
      {locked && (
        <Button className="unlock pill" label={label('lock', 'Unlock')} click={() => execute('lock')}>
          <UnlockKeyhole />
        </Button>
      )}
      {!locked && stats && visible && (
        <div className="stats panel">
          {media?.version ?? 'libmpv'}
          <br />
          {details?.width} × {details?.height} · {details?.codec} · {media?.decoder ?? 'SW'}
          <br />
          {details?.fps?.toFixed(2) ?? '—'} fps · {details?.dropped ?? 0} dropped
          <br />
          {snapshot?.profile} · {snapshot?.hdrOutput ? 'PQ' : 'SDR'}
        </div>
      )}
      {!locked && drawer && (
        <Drawer title={drawers[drawer]} close={dismiss} key={drawer}>
          {drawer === 'settings' && (
            <Settings
              initial={section}
              p={p}
              patch={patch}
              snapshot={snapshot}
              logs={logs}
              version={version}
              stats={stats}
              toggleStats={() => setStats(!stats)}
            />
          )}
          {drawer === 'help' && <Shortcuts p={p} patch={patch} />}
          {(drawer === 'playlist' || drawer === 'recent') && (
            <Queue queue={queue} showRecent={drawer === 'recent'} />
          )}
          {(drawer === 'stream' || drawer === 'go') && (
            <form onSubmit={input}>
              <input
                autoFocus
                aria-label={drawers[drawer]}
                placeholder={drawer === 'stream' ? 'https://…' : 'hh:mm:ss'}
                value={typing}
                onChange={(e) => setTyping(e.target.value)}
              />
              <button className="primary" type="submit">
                {drawer === 'stream' ? 'Play stream' : 'Seek'}
              </button>
            </form>
          )}
        </Drawer>
      )}
      {popup && <Menu key={popup.name} popup={popup} items={menus[popup.name]} close={dismiss} />}
      {!locked && (
        <div className="notifications" role="status">
          {toast ? <output>{toast}</output> : details?.buffering ? <output>Buffering…</output> : null}
          {queue.busy && <button onClick={queue.cancel}>Importing… Cancel</button>}
          {queue.resume !== undefined && (
            <div className="line">
              <button
                onClick={() => {
                  seek(queue.resume!);
                  queue.offer(undefined);
                }}
              >
                Resume at {clock(queue.resume)}
              </button>
              <button
                onClick={() => {
                  seek(0);
                  queue.offer(undefined);
                }}
              >
                Start over
              </button>
            </div>
          )}
        </div>
      )}
      {!locked &&
        !full &&
        !snapshot?.maximized &&
        ['n', 's', 'w', 'e', 'nw', 'ne', 'sw', 'se'].map((dir) => (
          <div
            key={dir}
            className={'edge ' + dir}
            onMouseDown={(e) => {
              if (e.button === 0) void windowAction(dir);
            }}
          />
        ))}
    </main>
  );
}

createRoot(document.getElementById('root')!).render(<App />);
