import { invoke, isTauri } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { open } from '@tauri-apps/plugin-dialog';
import {
  AlertCircle, ChevronDown, Cpu, Film, FolderOpen, Maximize, Monitor, Pause, Play,
  RotateCcw, Settings2, Square, Volume2, VolumeX, X,
} from 'lucide-react';
import { useEffect, useState, type KeyboardEvent as ReactKeyboardEvent } from 'react';
import { createRoot } from 'react-dom/client';
import './style.css';

type Playback = {
  status: 'idle' | 'loading' | 'ready' | 'ended' | 'error';
  fileName: string | null;
  position: number;
  duration: number | null;
  paused: boolean;
  volume: number;
  muted: boolean;
  hasVideo: boolean;
  decoder: string | null;
  error: string | null;
};

type Display = {
  name: string;
  width: number;
  height: number;
  refreshHz: number | null;
  connector: string | null;
  external: boolean | null;
  hdrSupported: boolean | null;
  hdrActive: boolean;
  wideGamut: boolean | null;
  peakNits: number | null;
  primaries: number[][] | null;
};

type Snapshot = {
  playback: Playback;
  hardware: {
    cpu: string;
    logicalCores: number;
    graphics: {name: string; software: boolean}[];
  };
  display: Display | null;
  connectedDisplays: Pick<Display, 'name' | 'connector' | 'external'>[];
  profile: keyof typeof profileLabels;
  automatic: boolean;
  hdrOutput: boolean;
  engineError: string | null;
  profileError: string | null;
};

const profileLabels = {
  balanced: 'Balanced',
  highResolution: 'High resolution',
  highRefresh: 'High refresh',
  compatibility: 'Compatibility',
};

const clock = (value: number) => {
  const seconds = Math.max(0, Math.floor(value));
  const minutes = Math.floor(seconds / 60);
  const hours = Math.floor(minutes / 60);
  const remainder = String(seconds % 60).padStart(2, '0');
  return hours ? `${hours}:${String(minutes % 60).padStart(2, '0')}:${remainder}` : `${minutes}:${remainder}`;
};

function displayMode(display: Display | null | undefined) {
  if (!display) return 'Display unavailable';
  const size = `${display.width} × ${display.height}`;
  return display.refreshHz === null ? size : `${size} · ${Math.round(display.refreshHz * 100) / 100} Hz`;
}

function App() {
  const [snapshot, setSnapshot] = useState<Snapshot>();
  const [error, setError] = useState('');
  const [advanced, setAdvanced] = useState(false);
  const [dragging, setDragging] = useState(false);
  const [scrub, setScrub] = useState<number | null>(null);
  const [volumeDraft, setVolumeDraft] = useState<number | null>(null);
  const media = snapshot?.playback;
  const display = snapshot?.display;
  const compact = media?.hasVideo ?? false;
  const loaded = media?.status === 'ready' || media?.status === 'ended';
  const playing = loaded && !media.paused && media.status !== 'ended';
  const duration = media?.duration ?? 0;
  const position = Math.min(scrub ?? media?.position ?? 0, duration || Number.MAX_VALUE);
  const volume = volumeDraft ?? media?.volume ?? 75;

  async function command(action: string, args?: Record<string, unknown>) {
    try {
      await invoke(action, args);
      setError('');
    } catch (failure) {
      setError(String(failure));
    }
  }

  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    let timer: ReturnType<typeof setTimeout>;
    let removeDrop: (() => void) | undefined;
    async function refresh() {
      try {
        const data = await invoke<Snapshot>('snapshot');
        if (!disposed) setSnapshot(data);
      } catch (failure) {
        if (!disposed) setError(String(failure));
      }
      if (!disposed) timer = setTimeout(refresh, 200);
    }
    void refresh();
    void getCurrentWebview().onDragDropEvent(({ payload }) => {
      setDragging(payload.type === 'enter' || payload.type === 'over');
      if (payload.type === 'drop' && payload.paths[0]) {
        void command('open_media', { path: payload.paths[0] });
      }
    }).then((unlisten) => {
      if (disposed) unlisten();
      else removeDrop = unlisten;
    }).catch((failure) => {
      if (!disposed) setError(String(failure));
    });
    return () => {
      disposed = true;
      clearTimeout(timer);
      removeDrop?.();
    };
  }, []);

  async function openFile() {
    try {
      const path = await open({ multiple: false, directory: false, title: 'Open a media file' });
      if (typeof path === 'string') await command('open_media', { path });
    } catch (failure) {
      setError(String(failure));
    }
  }

  function setDetails(open: boolean) {
    setAdvanced(open);
    void command('set_advanced', { open });
  }

  useEffect(() => {
    function handleKey(event: KeyboardEvent) {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'o') {
        event.preventDefault();
        void openFile();
        return;
      }
      if (event.target instanceof HTMLElement && event.target.matches('input, button, select')) return;
      if (!loaded || event.altKey || event.ctrlKey || event.metaKey) return;
      if (event.code === 'Space') {
        event.preventDefault();
        void command('toggle_pause');
      } else if ((event.key === 'ArrowLeft' || event.key === 'ArrowRight') && duration > 0) {
        event.preventDefault();
        void command('seek', { position: position + (event.key === 'ArrowRight' ? 5 : -5) });
      } else if (event.key.toLowerCase() === 'f') {
        void command('toggle_fullscreen');
      } else if (event.key.toLowerCase() === 'm') {
        void command('toggle_mute');
      }
    }
    window.addEventListener('keydown', handleKey);
    return () => window.removeEventListener('keydown', handleKey);
  }, [loaded, duration, position]);

  function commitSeek(value: string) {
    if (scrub === null) return;
    void command('seek', { position: Number(value) }).finally(() => setScrub(null));
  }

  function commitVolume(value: string) {
    if (volumeDraft === null) return;
    void command('set_volume', { volume: Number(value) }).finally(() => setVolumeDraft(null));
  }

  function rangeKey(event: ReactKeyboardEvent<HTMLInputElement>, commit: (value: string) => void) {
    if (['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End', 'PageUp', 'PageDown'].includes(event.key)) {
      commit(event.currentTarget.value);
    }
  }

  const issue = error || media?.error || snapshot?.engineError || snapshot?.profileError;
  const mediaName = media?.fileName ?? 'No media loaded';
  const desktop = isTauri();
  const canOpen = desktop && !snapshot?.engineError;

  return (
    <main className={compact ? 'player compact' : 'player'}>
      {!compact && (
        <header className="topbar">
          <div className="brand"><span className="brand-icon"><Play size={18} fill="currentColor" /></span>OpenPlayer</div>
          <div className="header-actions">
            <button className="secondary" onClick={() => void openFile()} disabled={!canOpen}>
              <FolderOpen size={17} /> Open file <kbd>Ctrl O</kbd>
            </button>
            <button className="icon-button" title="Advanced settings" aria-label="Advanced settings"
              aria-expanded={advanced} onClick={() => setDetails(!advanced)}>
              <Settings2 size={19} />
            </button>
          </div>
        </header>
      )}

      {!compact && (
        <section className={`stage ${dragging ? 'is-dragging' : ''}`} aria-label="Media area">
          <div className="stage-content">
            <div className="stage-symbol">
              {loaded ? <Film size={32} strokeWidth={1.35} /> : <Play size={32} strokeWidth={1.5} />}
            </div>
            <h1>{media?.status === 'loading' ? 'Opening media…' : loaded ? mediaName : 'Open a media file'}</h1>
            {!loaded && (
              <>
                <p>{desktop ? 'Drop a video or audio file here, or browse your device.' : 'Launch the Windows desktop app to play a file.'}</p>
                <button className="primary" onClick={() => void openFile()} disabled={!canOpen}>
                  <FolderOpen size={18} /> Browse files
                </button>
              </>
            )}
          </div>
        </section>
      )}

      <section className="transport" aria-label="Playback controls">
        <div className="timeline">
          <input type="range" aria-label="Seek" aria-valuetext={clock(position)} min={0} max={duration || 1} step="0.1"
            value={duration ? position : 0} disabled={!loaded || duration <= 0}
            onChange={(event) => setScrub(Number(event.currentTarget.value))}
            onPointerUp={(event) => commitSeek(event.currentTarget.value)}
            onKeyUp={(event) => rangeKey(event, commitSeek)}
            onBlur={(event) => commitSeek(event.currentTarget.value)}
            style={{ '--fill': `${duration ? 100 * position / duration : 0}%` } as React.CSSProperties} />
          <span className="time">{clock(position)} <span>/</span> {duration ? clock(duration) : '–:––'}</span>
        </div>
        <div className="transport-row">
          <div className="media-label" title={mediaName}><Film size={16} /><span>{mediaName}</span></div>
          <div className="player-buttons">
            <button className="play-button" title={playing ? 'Pause (Space)' : 'Play (Space)'}
              aria-label={playing ? 'Pause' : media?.status === 'ended' ? 'Replay' : 'Play'} disabled={!loaded}
              onClick={() => void command('toggle_pause')}>
              {playing ? <Pause size={19} fill="currentColor" /> : media?.status === 'ended' ? <RotateCcw size={19} /> : <Play size={19} fill="currentColor" />}
            </button>
            <button className="icon-button" aria-label="Stop" title="Stop" disabled={!media || media.status === 'idle'}
              onClick={() => void command('stop')}><Square size={16} /></button>
          </div>
          <div className="audio-buttons">
            {compact && <button className="icon-button" aria-label="Open file" title="Open file (Ctrl+O)"
              disabled={!canOpen} onClick={() => void openFile()}><FolderOpen size={18} /></button>}
            <button className="icon-button" aria-label={media?.muted ? 'Unmute' : 'Mute'}
              title={media?.muted ? 'Unmute (M)' : 'Mute (M)'} disabled={!snapshot || !!snapshot.engineError}
              onClick={() => void command('toggle_mute')}>{media?.muted ? <VolumeX size={19} /> : <Volume2 size={19} />}</button>
            <input type="range" className="volume" aria-label="Volume" min={0} max={100} value={volume}
              disabled={!snapshot || !!snapshot.engineError}
              onChange={(event) => setVolumeDraft(Number(event.currentTarget.value))}
              onPointerUp={(event) => commitVolume(event.currentTarget.value)}
              onKeyUp={(event) => rangeKey(event, commitVolume)}
              onBlur={(event) => commitVolume(event.currentTarget.value)}
              style={{ '--fill': `${volume}%` } as React.CSSProperties} />
            <button className="icon-button" title="Toggle fullscreen (F)" aria-label="Toggle fullscreen" disabled={!loaded}
              onClick={() => void command('toggle_fullscreen')}><Maximize size={18} /></button>
            {compact && <button className="icon-button" aria-label="Advanced settings" aria-expanded={advanced}
              onClick={() => setDetails(!advanced)}><Settings2 size={18} /></button>}
          </div>
        </div>
      </section>

      {issue && <p className="issue" role="status"><AlertCircle size={16} />{issue}</p>}

      {advanced && (
        <section className="advanced" aria-label="Advanced settings">
          <div className="advanced-heading">
            <h2>Advanced settings</h2>
            <button className="icon-button" aria-label="Close advanced settings" onClick={() => setDetails(false)}><X size={18} /></button>
          </div>
          <label className="profile-select">
            Playback profile
            <span><select value={snapshot?.automatic ? 'automatic' : 'compatibility'} disabled={!snapshot}
              onChange={(event) => void command('set_automatic', { automatic: event.currentTarget.value === 'automatic' })}>
              <option value="automatic">Automatic</option>
              <option value="compatibility">Compatibility</option>
            </select><ChevronDown size={14} /></span>
          </label>
          <dl className="reading-grid">
            <div><dt>Active display</dt><dd>{display?.name ?? 'Unavailable'}</dd></div>
            <div><dt>Resolution and refresh</dt><dd>{displayMode(display)}</dd></div>
            <div><dt>Connection</dt><dd>{display?.connector ?? 'Unknown'}{display?.external ? ' · External' : ''}</dd></div>
            {!!snapshot?.connectedDisplays.length && (
              <div><dt>Desktop displays</dt><dd>{snapshot.connectedDisplays.map((screen) =>
                screen.connector ? `${screen.name} (${screen.connector})` : screen.name
              ).join(', ')}</dd></div>
            )}
            <div><dt>Display HDR</dt><dd>{display?.hdrActive ? 'Active' : display?.hdrSupported === true ? 'Supported, inactive' : display?.hdrSupported === false ? 'SDR' : 'Unknown'}</dd></div>
            <div><dt>Peak luminance</dt><dd>{display?.peakNits ? `${display.peakNits} nits` : 'Unknown'}</dd></div>
            <div><dt>Wide color gamut</dt><dd>{display?.wideGamut === true ? 'Supported' : display?.wideGamut === false ? 'Wide-color mode unavailable' : 'Unknown'}</dd></div>
            {display?.primaries && <div><dt>Display primaries (CIE xy)</dt><dd>{display.primaries.map(([x, y]) => `${x.toFixed(3)}, ${y.toFixed(3)}`).join(' · ')}</dd></div>}
            <div><dt>Output profile</dt><dd>{snapshot?.engineError || !snapshot ? 'Unavailable' : snapshot.hdrOutput ? 'HDR (PQ) requested' : 'SDR (BT.709)'}</dd></div>
            <div><dt>Decoder in use</dt><dd>{!loaded ? 'Idle' : media?.decoder ?? 'Software or audio only'}</dd></div>
            <div><dt>CPU</dt><dd>{snapshot?.hardware.cpu ?? 'Unknown'}{snapshot ? ` · ${snapshot.hardware.logicalCores} logical cores` : ''}</dd></div>
            <div><dt>Graphics</dt><dd>{snapshot?.hardware.graphics.map((gpu) => gpu.software ? `${gpu.name} (software)` : gpu.name).join(', ') || 'Unknown'}</dd></div>
          </dl>
        </section>
      )}

      {!compact && (
        <footer className="statusbar">
          <span><Monitor size={15} />{displayMode(display)}</span>
          <span><Cpu size={15} />{snapshot ? profileLabels[snapshot.profile] : 'Playback profile unavailable'}</span>
        </footer>
      )}
    </main>
  );
}

createRoot(document.getElementById('root')!).render(<App />);
