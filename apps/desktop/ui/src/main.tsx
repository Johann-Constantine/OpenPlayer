import { Language, useText, textFor } from './locale';
import { Watch } from './Watch';
import { AudioInfo, MediaInfo, useAudioTrace } from './MediaInfo';
import { useTransport } from './transport';
import { useHud, useDwell } from './useHud';
import { useDiagnostics, type Log, appendLog, Stats, activeDecoder } from './Diagnostics';
import { open } from '@tauri-apps/plugin-dialog';
import { useEffect, useRef, useState, type ReactNode, type MouseEvent } from 'react';
import { createRoot } from 'react-dom/client';
import { getVersion } from '@tauri-apps/api/app';
import {
  Users,
  CircleAlert,
  AudioLines,
  Camera,
  Sparkles,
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
  activeChoice,
  changeChoice,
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
import { Capture, SkipPrompt } from './Capture';
import { useConversation } from './Conversation';
import { MediaTools, useStudioPreferences } from './MediaTools';
import { Extensions } from './Extensions';
import { useEnhancements } from './enhancements';
import { Enhance, Wipe, captureFrame, type Pair } from './Enhance';

const initial = preferences();
applyTheme(initial);
const drawers = {
  watch: 'Watch Together',
  capture: 'Clip & capture',
  studio: 'Subtitles & audio',
  extensions: 'Extensions & MCP',
  info: 'Media information',
  settings: 'Settings',
  enhance: 'Video enhancements',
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
  hover,
}: {
  label: string;
  click: (event: MouseEvent<HTMLButtonElement>) => void;
  children: ReactNode;
  className?: string;
  disabled?: boolean;
  pressed?: boolean;
  hover?: React.HTMLAttributes<HTMLButtonElement>;
}) {
  const t = useText();
  return (
    <button
      {...hover}
      className={'icon ' + className}
      title={t(label)}
      aria-label={t(label)}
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
  const t = textFor(p.language);
  useEffect(() => {
    document.documentElement.lang = p.language;
  }, [p.language]);
  const [version, setVersion] = useState('');
  const [toast, showToast] = useState('');
  const [logs, setLogs] = useState<Log[]>([]);
  const [remaining, toggleRemaining] = useState(false);
  const [stats, setStats] = useState(false);
  const [drawer, setDrawer] = useState<Panel>();
  const [section, setSection] = useState(-1);
  const [popup, setPopup] = useState<Popup>();
  const dwell = useDwell();
  const idle = useRef(false);
  const configuration = useRef(Promise.resolve(true));
  const [extra, expand] = useState(false);
  const [locked, lock] = useState(false);

  const [typing, setTyping] = useState('');

  const trigger = useRef<HTMLElement | null>(null);
  const toastTimer = useRef<number>(0);

  useStudioPreferences(snapshot);
  const conversation = useConversation(snapshot?.watch, drawer === 'watch');
  const transport = useTransport(snapshot?.playback, failure);
  const media = transport.media;
  const details = media?.details;
  const loaded = media?.status === 'ready' || media?.status === 'ended';
  const playing = loaded && !media.paused && media.status !== 'ended';
  const seekable = !!(loaded && details?.seekable);
  const volume = media?.volume ?? 75;
  const speed = details?.speed || 1;
  const full = snapshot?.fullscreen;
  const tracks = (kind: string) => details?.tracks.filter((t) => t.kind === kind) ?? [];
  const audio = tracks('audio').find((t) => t.id === details?.audioId);
  const sub = details?.subtitlesVisible ? tracks('sub').find((t) => t.id === details?.subtitleId) : undefined;
  const canOpen = native && !!snapshot && !snapshot.engineError;
  const issues = media?.error || snapshot?.engineError || snapshot?.profileError;

  function log(text: string, level: Log['level'] = 'Info') {
    setLogs((list) => appendLog(list, text, level));
  }
  function notify(text: string) {
    showToast(text);
    clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => showToast(''), 1900);
  }
  function failure(e: unknown) {
    notify(String(e));
    log(String(e), 'Error');
  }
  const queue = useQueue(snapshot, p, notify);
  const enhancements = useEnhancements(snapshot, queue.active?.path, notify);
  const comparePicture = async (reference: 'original' | 'smart' | 'standard') => {
    if (!media) return;
    try {
      const frames = await captureFrame(
        media,
        reference,
        enhancements.appliedProvider,
        enhancements.report?.ticket ?? 0,
      );
      dismiss();
      compare(frames);
    } catch (err) {
      failure(err);
    }
  };
  const analyze = useRef(true);
  analyze.current = enhancements.mode !== 'Disabled';
  const [pair, compare] = useState<Pair>();
  const heldKey = useRef('');
  useEffect(() => {
    if (
      pair &&
      (!media?.paused ||
        pair.position !== media.position ||
        pair.generation !== media.generation ||
        locked ||
        drawer ||
        popup ||
        details?.seeking ||
        enhancements.held)
    )
      compare(undefined);
  }, [pair, media, locked, drawer, popup, enhancements.held]);
  useEffect(() => {
    function release(event: KeyboardEvent | Event) {
      if (event instanceof KeyboardEvent && event.code !== heldKey.current) return;
      heldKey.current = '';
      enhancements.hold(false);
    }
    window.addEventListener('keyup', release);
    window.addEventListener('blur', release);
    return () => {
      window.removeEventListener('keyup', release);
      window.removeEventListener('blur', release);
    };
  }, []);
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
  const options = JSON.stringify({
    options: engineOptions(p),
    tuning: { output: p.output, tone: p.tone, peak: p.peak, overrides: p.overrides },
  });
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
    let stale = false;
    configuration.current = configuration.current.then(
      () => stale || command('configure', JSON.parse(options)),
    );
    return () => {
      stale = true;
    };
  }, [options]);
  useEffect(() => {
    if (!native) return;
    void getVersion().then(setVersion).catch(failure);
    let closed = false;
    let timer = 0;
    let previous: Snapshot | undefined;
    async function update() {
      try {
        const serial = transport.begin();
        const state = await api<Snapshot>('snapshot', {
          analyze: analyze.current,
          revision: previous?.revision ?? null,
        });
        if (previous) {
          state.hardware ??= previous.hardware;
          state.connectedDisplays ??= previous.connectedDisplays;
        }
        previous = state;
        if (!closed) {
          transport.accept(state.playback, serial);
          setSnapshot(state);
          for (const warning of state.playback.warnings) log(warning, 'Warning');
        }
      } catch (e) {
        if (!closed) failure(e);
      }
      if (!closed) timer = window.setTimeout(update, idle.current ? 500 : 200);
    }
    const saved = read<{ volume?: number; muted?: boolean }>('openplayer.sound', {});
    async function init() {
      await configuration.current;
      if (closed) return;
      if (Number.isFinite(saved.volume)) await command('set_volume', { volume: saved.volume, restore: true });
      if (!closed && saved.muted === true) await command('toggle_mute', { muted: true });
      void update();
    }
    void init();
    return () => {
      closed = true;
      clearTimeout(timer);
    };
  }, []);
  useEffect(() => {
    const confirmed = snapshot?.playback;
    if (confirmed) write('openplayer.sound', { volume: confirmed.volume, muted: confirmed.muted });
  }, [snapshot?.playback.volume, snapshot?.playback.muted]);
  useEffect(() => {
    if (media) log([media.status, media.hasVideo ? activeDecoder(media) : null].filter(Boolean).join(' · '));
  }, [media?.status, media?.decoder, media?.decoderKnown, media?.generation]);
  useEffect(() => {
    if (issues) log(issues, 'Error');
  }, [issues]);

  useEffect(() => {
    const room = snapshot?.watch;
    if (room?.board.notice) notify(room.board.notice);
  }, [snapshot?.watch?.board.event]);
  useEffect(() => {
    if (snapshot?.watch?.warning) notify(snapshot.watch.warning);
  }, [snapshot?.watch?.warning]);
  useEffect(() => {
    const status = snapshot?.watch?.state;
    if (
      status &&
      /^(Room closed|Access denied|Reconnecting · attempt 1 of|Connection timed out|Invitation expired)/.test(
        status,
      )
    )
      notify(status);
  }, [snapshot?.watch?.state]);
  const pinned = !!(
    drawer ||
    (popup && !popup.preview) ||
    !playing ||
    queue.busy ||
    details?.buffering ||
    locked
  );
  const { touch, visible } = useHud(pinned, p.hide, !!full, media?.generation ?? 0);
  idle.current = !visible;
  const [tracing, trace] = useState(false);
  const diagnostics = useDiagnostics(
    !!media?.version && (tracing || drawer === 'info' || stats || (drawer === 'settings' && p.advanced)),
    media?.generation,
    drawer === 'info',
  );
  const audioTrace = useAudioTrace(diagnostics, tracing, snapshot);
  const openInfo = () => panel('info');
  useEffect(() => {
    if (!visible) {
      expand(false);
      setPopup((old) => (old?.preview ? undefined : old));
    }
  }, [visible]);
  useEffect(() => {
    if (!touch) {
      expand(false);
      return;
    }
    setPopup((old) => (old?.preview ? undefined : old));
  }, [touch]);
  useEffect(() => {
    dwell.cancel();
  }, [drawer, locked, full, touch, media?.generation]);
  function dismiss() {
    dwell.cancel();
    setPopup(undefined);
    setDrawer(undefined);
    setTyping('');
    trigger.current?.focus({ preventScroll: true });
  }
  function panel(name: Panel, page = -1) {
    if (!drawer && !popup) trigger.current = document.activeElement as HTMLElement;
    dwell.cancel();
    setPopup(undefined);
    showToast('');
    setSection(page);
    setTyping('');
    setDrawer(drawer === name && section === page ? undefined : name);
  }
  function menu(name: string, x: number, y: number, above = false) {
    dwell.cancel();
    if (locked) return;
    trigger.current = document.activeElement as HTMLElement;
    setDrawer(undefined);
    setPopup(popup?.name === name && !popup.preview ? undefined : { name, x, y, above });
  }
  function preview(name: string): React.HTMLAttributes<HTMLButtonElement> {
    return {
      onPointerEnter(e) {
        if (
          e.pointerType !== 'mouse' ||
          !e.isTrusted ||
          touch ||
          drawer ||
          (popup && !popup.preview) ||
          e.buttons
        )
          return;
        const button = e.currentTarget;
        dwell.wait(() => {
          if (!button.isConnected || !button.matches(':hover') || idle.current) return;
          const r = button.getBoundingClientRect();
          trigger.current = button;
          setPopup({ name, x: r.right - 286, y: r.bottom + 5, preview: true });
        });
      },
      onPointerLeave() {
        dwell.cancel();
        if (popup?.preview) dwell.wait(() => setPopup((old) => (old?.preview ? undefined : old)), 400);
      },
    };
  }
  function anchor(name: string) {
    return (e: MouseEvent<HTMLButtonElement>) => {
      const rect = e.currentTarget.getBoundingClientRect();
      const above = name === 'Speed' && !touch;
      menu(
        name,
        rect.left > innerWidth / 2 ? rect.right - 286 : rect.left,
        above ? rect.top - 6 : rect.bottom + 6,
        above,
      );
      trigger.current = e.currentTarget;
    };
  }
  function seek(position: number) {
    if (!seekable) return;
    transport.set('position', Math.min(media?.duration || Infinity, Math.max(0, position)));
  }
  function jump(delta: number) {
    if (seekable) {
      seek(transport.value('position', media?.position ?? 0) + delta);
      notify((delta > 0 ? '+' : '') + delta + 's');
    }
  }
  function adjustSpeed(value: number) {
    const rate = Math.max(0.25, Math.min(4, Number(value.toFixed(2))));
    transport.set('speed', rate);
    notify('Speed · ' + formatSpeed(rate));
  }
  function adjustVolume(value: number) {
    const level = Math.min(p.volumeCap, Math.max(0, Math.round(value)));
    transport.set('volume', level);
    notify('Volume · ' + level + '%');
  }
  function delay(kind: 'subtitleDelay' | 'audioDelay', value: number) {
    transport.set(kind, Number(value.toFixed(2)));
    notify((kind === 'audioDelay' ? 'Audio' : 'Subtitle') + ' delay · ' + timeDelta(value));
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
      const file = await open({ filters: [{ name: 'Subtitles', extensions: ['srt', 'ass', 'ssa', 'vtt'] }] });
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
  const decoderBadge = !media?.hasVideo ? 'Idle' : media.decoder ? 'HW+' : media.decoderKnown ? 'SW' : '…';
  function execute(key: Action) {
    const at = media?.position ?? 0;
    switch (key) {
      case 'enhance':
        panel('enhance');
        break;
      case 'escape':
        if (pair) {
          compare(undefined);
          break;
        }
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
        void adjustVolume(transport.value('volume', volume) + 5);
        break;
      case 'quieter':
        void adjustVolume(transport.value('volume', volume) - 5);
        break;
      case 'mute':
        transport.set('muted', Number(!transport.value('muted', Number(media?.muted))));
        notify(media?.muted ? 'Sound on' : 'Muted');
        break;
      case 'slower':
        adjustSpeed(transport.value('speed', speed) - 0.1);
        break;
      case 'faster':
        adjustSpeed(transport.value('speed', speed) + 0.1);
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
      case 'replayLine':
        if (seekable && details?.subtitleId) void control('replayLine');
        else notify(t('Select a subtitle track on a seekable video.'));
        break;
      case 'earlier':
        delay('subtitleDelay', transport.value('subtitleDelay', details?.subtitleDelay ?? 0) - 0.1);
        break;
      case 'later':
        delay('subtitleDelay', transport.value('subtitleDelay', details?.subtitleDelay ?? 0) + 0.1);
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
      case 'capture':
      case 'gif':
        if (media?.hasVideo) panel('capture', key === 'gif' ? 1 : 0);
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
      case 'info':
        openInfo();
        break;
      case 'stats':
        setStats(!stats);
        break;
    }
  }
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      dwell.cancel();

      if (e.isComposing || e.defaultPrevented) return;
      const el = e.target as HTMLElement;
      if (el.closest?.('[data-record=true]')) return;
      const action = shortcut(p, e);
      const compare =
        action === 'original' &&
        e.key !== ' ' &&
        el.matches('.enhance input[type=checkbox], .enhance select, .smart-tuning input[type=checkbox]');
      if (
        e.key !== 'Escape' &&
        !compare &&
        el.closest?.('input:not([type=range]),select,textarea,[contenteditable=true]')
      )
        return;
      if (e.key === ' ' && el.matches('button:focus-visible')) return;
      if (
        el.matches('input[type=range]') &&
        ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'].includes(e.key)
      )
        return;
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
      if (action === 'original') {
        heldKey.current = e.code;
        enhancements.hold(true);
        return;
      }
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
    return chord ? t(name) + ' (' + chord + ')' : t(name);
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
            item('replayLine', !seekable || !details?.subtitleId || !!snapshot?.watch),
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
      {
        label: isSub ? 'Subtitle studio' : 'Audio studio',
        action: () => panel('studio', isSub ? 0 : 1),
        disabled: !loaded,
      },
      { label: 'Language and style', action: () => panel('settings', 3) },
    ];
  }
  const menus: Record<string, Item[]> = {
    Decoder: [
      ...['auto-safe', 'd3d11va', 'sw'].map((decoder, i) => ({
        label: ['Automatic', 'D3D11VA', 'Software'][i],
        selected: activeChoice(p, snapshot).decoder === decoder,
        action: () => patch(changeChoice(p, snapshot, { decoder })),
      })),
      { label: 'Video settings', action: () => panel('settings', 2) },
    ],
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
    { label: 'Watch Together', action: () => panel('watch') },
    item('play', !canOpen, playing ? 'Pause' : 'Play'),
    item('stop', !media?.fileName),
    item('open', !canOpen),
    { label: 'Open URL / Stream', action: () => panel('stream'), disabled: !canOpen },
    { label: 'Open folder', action: () => void queue.browse(true), disabled: !canOpen },
    item('recent'),
    item('capture', !media?.hasVideo),
    { label: 'Subtitles & audio', action: () => panel('studio'), disabled: !loaded },
    { label: 'Extensions & MCP', action: () => panel('extensions') },
    group('Speed', 'Playback speed'),
    group('Audio', 'Audio track'),
    group('Subtitles', 'Subtitle track'),
    group('Aspect', 'Aspect ratio & zoom'),
    group('Decoder', 'Decoder · ' + decoderBadge),
    item('lock'),
    {
      label: 'Toggle theme',
      action: () => patch({ mode: document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark' }),
    },
    item('enhance', false, 'Video & shader profile'),
    item('deinterlace', false, 'Deinterlace · ' + p.deinterlace),
    group('Chapters'),
    group('Loop', 'A–B loop'),
    item('screenshot', !media?.hasVideo),
    item('frameBack', !loaded || !media.paused),
    item('frameForward', !loaded || !media.paused),
    item('playlist'),
    { ...item('pin'), selected: snapshot?.pinned },
    item('info'),
    item('stats'),
    item('help'),
    item('settings'),
    { label: 'Check for Updates', action: () => panel('settings', 5) },
  ];
  const onVideo = !!media?.hasVideo;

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
    <Language.Provider value={p.language}>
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
          dwell.cancel();
          if (popup && !(e.target as HTMLElement).closest('.popup')) setPopup(undefined);
          else if (popup?.preview) setPopup({ ...popup, preview: false });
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
            if (locked || drawer || popup || e.ctrlKey || !e.deltaY || p.wheel === 'off') return;

            if (p.wheel === 'volume')
              void adjustVolume(transport.value('volume', volume) - Math.sign(e.deltaY) * 5);
            else jump(-Math.sign(e.deltaY) * p.step);
          }}
        />
        {pair && <Wipe pair={pair} close={() => compare(undefined)} />}
        {!locked && !onVideo && (
          <div className="welcome">
            {snapshot?.engineError ? (
              <section className="engine-recovery" role="alert">
                <CircleAlert size={34} aria-hidden />
                <h1>{t('Playback engine unavailable')}</h1>
                <p>
                  {t(
                    import.meta.env.MODE === 'distribution'
                      ? 'Close OpenPlayer and run Setup again. For the portable edition, extract the entire ZIP into a new folder.'
                      : 'For development builds, close the player and run Start-OpenPlayer.cmd from the repository to check the playback runtime.',
                  )}
                </p>
                <details>
                  <summary>{t('Technical details')}</summary>
                  <div dir="auto">{snapshot.engineError}</div>
                </details>
              </section>
            ) : (
              <>
                <div className="emblem">{loaded ? <Music2 /> : <Play fill="currentColor" />}</div>
                <h1>
                  {media?.status === 'loading' ? t('Opening…') : loaded ? media.fileName : 'OpenPlayer'}
                </h1>
                {!loaded && (
                  <>
                    <p>
                      {t(
                        native
                          ? 'Drop a video, song or folder here'
                          : 'Open files in the Windows desktop app',
                      )}
                    </p>
                    <div className="line">
                      <button className="primary" disabled={!canOpen} onClick={() => execute('open')}>
                        <FolderOpen />
                        {t('Open file')}
                      </button>
                      <button className="small" disabled={!canOpen} onClick={() => panel('stream')}>
                        <Link />
                        {t('Open URL')}
                      </button>
                    </div>
                    {!!queue.recent.length && (
                      <button className="recent" onClick={() => panel('recent')}>
                        {t('Recent files')} <ChevronRight />
                      </button>
                    )}
                  </>
                )}
              </>
            )}
          </div>
        )}
        {visible && !drawer && issues && (onVideo || !snapshot?.engineError) && (
          <div role="alert" className="issue">
            {!p.advanced && issues === snapshot?.profileError
              ? 'Could not apply the requested processing. Open Video settings to retry or change the preset.'
              : issues}
          </div>
        )}
        {!locked && visible && (
          <div className="hud">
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
              {onVideo && (
                <Button
                  className={
                    'pill smart-button' +
                    (enhancements.smartEnabled && !enhancements.report?.effective?.smart ? ' pending' : '')
                  }
                  label={'Smart Enhance · ' + enhancements.smartDescription}
                  pressed={enhancements.smartEnabled && !enhancements.held}
                  click={enhancements.toggleSmart}
                >
                  <Sparkles />
                  <span>Smart Enhance</span>
                </Button>
              )}
              <Button className="pill profiles" label="Video & shader profile" click={() => panel('enhance')}>
                <Layers />
                <span>{enhancements.title}</span>
              </Button>
              <Button className="pill" label="Audio track" hover={preview('Audio')} click={anchor('Audio')}>
                <AudioLines />
                <span>
                  <small>{t('Audio')}</small>
                  {audio?.language.toUpperCase() || audio?.codec.toUpperCase() || 'Auto'}
                </span>
              </Button>
              <Button
                className="pill"
                label="Subtitle track"
                hover={preview('Subtitles')}
                click={anchor('Subtitles')}
              >
                <Subtitles />
                <span>
                  <small>{t('Subtitles')}</small>
                  {sub?.language.toUpperCase() || (sub ? 'On' : 'Off')}
                </span>
              </Button>
              <Button
                className="pill decoder"
                label={'Decoder · ' + activeDecoder(media) + ' · Choose preference'}
                pressed={!!(onVideo && media?.decoder)}
                click={anchor('Decoder')}
              >
                <Cpu />
                {decoderBadge}
              </Button>
              <Button
                label="Watch Together"
                className="watch-trigger"
                pressed={!!snapshot?.watch}
                click={() => panel('watch')}
              >
                <Users />
                {conversation.unread > 0 && <sup>{Math.min(conversation.unread, 99)}</sup>}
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
            {loaded && touch && (
              <div className="rail" role="group" aria-label="Quick tools">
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
                <Timeline
                  animate={visible}
                  pending={transport.seeking}
                  remaining={remaining}
                  toggle={toggleRemaining}
                  key={media?.generation}
                  media={media}
                  seek={seek}
                  active={loaded}
                />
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
                    {!touch && (
                      <Button label="Playback speed" className="rate" click={anchor('Speed')}>
                        {formatSpeed(speed)}
                      </Button>
                    )}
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
        {!locked && !drawer && conversation.overlay && (
          <div className="room-preview" dir="auto">
            <bdi>{conversation.overlay.name}</bdi> · {conversation.overlay.text}
          </div>
        )}
        <SkipPrompt
          media={media}
          seek={seek}
          hidden={!!(drawer || popup || locked || snapshot?.watch)}
          key={media?.generation}
        />
        {!locked && stats && snapshot && (
          <Stats openInfo={openInfo} snapshot={snapshot} sample={diagnostics} />
        )}
        {!locked && drawer && (
          <Drawer title={drawers[drawer]} close={dismiss} key={drawer} message={toast}>
            {drawer === 'capture' && media && (
              <Capture
                initialTab={section === 1 ? 'GIF' : 'Clip'}
                media={media}
                seek={seek}
                inRoom={!!snapshot?.watch}
                key={media.generation}
              />
            )}
            {drawer === 'studio' && snapshot && (
              <MediaTools
                key={media?.generation}
                s={snapshot}
                initial={section === 1 ? 'audio' : 'subtitles'}
              />
            )}
            {drawer === 'extensions' && <Extensions />}
            {drawer === 'watch' && (
              <Watch
                view={snapshot?.watch}
                chat={conversation}
                generation={media?.generation}
                browse={() => void queue.browse()}
                loaded={!!loaded}
                close={dismiss}
              />
            )}
            {drawer === 'info' && snapshot && (
              <MediaInfo s={snapshot} key={media?.generation} sample={diagnostics} />
            )}
            {drawer === 'enhance' && (
              <Enhance
                state={enhancements}
                tune={() => {
                  patch({ advanced: true });
                  panel('settings', 9);
                }}
                snapshot={snapshot}
                binding={bindings(p, 'original')[0]}
                compare={comparePicture}
              />
            )}
            {drawer === 'settings' && (
              <Settings
                openInfo={openInfo}
                audio={
                  <AudioInfo
                    volume={volume}
                    d={diagnostics}
                    trace={audioTrace}
                    enabled={tracing}
                    toggle={() => trace(!tracing)}
                  />
                }
                enhancements={enhancements}
                onCompare={() => comparePicture('original')}
                customize={() => panel('enhance')}
                initial={section}
                p={p}
                patch={patch}
                snapshot={snapshot && media ? { ...snapshot, playback: media } : snapshot}
                logs={logs}
                clear={() => setLogs([])}
                sample={diagnostics}
                delay={delay}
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
        {popup && (
          <Menu
            key={popup.name}
            popup={popup}
            items={menus[popup.name]}
            close={dismiss}
            keep={dwell.cancel}
            leave={() => {
              if (popup.preview) dwell.wait(() => setPopup((old) => (old?.preview ? undefined : old)), 400);
            }}
          />
        )}
        {visible && !locked && !drawer && !snapshot?.engineError && (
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
          visible &&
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
    </Language.Provider>
  );
}

createRoot(document.getElementById('root')!).render(<App />);
