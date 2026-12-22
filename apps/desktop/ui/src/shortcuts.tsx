import { useState } from 'react';
import { RotateCcw, X } from 'lucide-react';
import { type Preferences, type Patch } from './model';

export const actions = {
  open: ['Open file', 'Ctrl+O'],
  append: ['Add files', 'Ctrl+Shift+O'],
  recent: ['Recent files', 'Ctrl+R'],
  play: ['Play / Pause', 'Space', 'K'],
  stop: ['Stop', 'Shift+S'],
  prev: ['Previous file', 'Alt+Left'],
  next: ['Next file', 'Alt+Right'],
  full: ['Fullscreen', 'F'],
  escape: ['Close overlay / exit fullscreen', 'Escape'],
  back: ['Seek backward', 'Left'],
  forward: ['Seek forward', 'Right'],
  fineBack: ['Fine backward', 'Shift+Left'],
  fineForward: ['Fine forward', 'Shift+Right'],
  largeBack: ['Long backward', 'Ctrl+Left'],
  largeForward: ['Long forward', 'Ctrl+Right'],
  rewind: ['Back 10 seconds', 'J'],
  skip: ['Forward 10 seconds', 'L'],
  go: ['Go to time', 'Ctrl+G'],
  previousChapter: ['Previous chapter', 'PageUp'],
  nextChapter: ['Next chapter', 'PageDown'],
  frameBack: ['Previous frame', ','],
  frameForward: ['Next frame', '.'],
  louder: ['Volume up', 'Up'],
  quieter: ['Volume down', 'Down'],
  mute: ['Mute / Unmute', 'M'],
  slower: ['Decrease speed', '['],
  faster: ['Increase speed', ']'],
  normal: ['Normal speed', 'Backspace'],
  audio: ['Cycle audio', 'A'],
  sub: ['Cycle subtitles', 'S'],
  visibility: ['Show / hide subtitles', 'V'],
  loadSub: ['Load subtitles', 'Ctrl+Shift+L'],
  replayLine: ['Replay subtitle line', 'R'],
  earlier: ['Subtitle −0.1s', 'Z'],
  later: ['Subtitle +0.1s', 'X'],
  resetDelay: ['Reset subtitle delay', 'Ctrl+0'],
  aspect: ['Cycle aspect ratio', 'C'],
  deinterlace: ['Cycle deinterlacing', 'D'],
  loopA: ['Set loop start', 'Shift+I'],
  loopB: ['Set loop end', 'O'],
  clearLoop: ['Clear loop', 'Ctrl+Backspace'],
  capture: ['Clip & capture', 'Ctrl+K'],
  gif: ['Create GIF', 'Ctrl+Shift+G'],
  screenshot: ['Save PNG', 'Ctrl+S'],
  playlist: ['Playlist', 'P'],
  pin: ['Always on top', 'T'],
  lock: ['Lock / Unlock controls', 'Ctrl+L'],
  original: ['Hold to view Original', 'B'],
  enhance: ['Video enhancements', 'E'],
  settings: ['Settings', 'Ctrl+,'],
  help: ['Keyboard shortcuts', '?', 'F1'],
  info: ['Media information', 'Ctrl+I'],
  stats: ['Playback stats', 'I'],
};
export type Action = keyof typeof actions;
const keys = Object.keys(actions) as Action[];
export function bindings(p: Preferences, key: Action) {
  return p.bindings[key] ?? actions[key].slice(1);
}
export function shortcut(p: Preferences, event: KeyboardEvent) {
  const combo = chord(event);
  return keys.find((k) => bindings(p, k).includes(combo));
}
function chord(event: KeyboardEvent) {
  let key = event.key;
  if (['Control', 'Shift', 'Alt', 'Meta', 'Dead', 'Unidentified', 'Tab'].includes(key) || event.metaKey)
    return '';
  if (key === ' ') key = 'Space';
  if (key.startsWith('Arrow')) key = key.slice(5);
  if (key.length === 1) key = key.toUpperCase();
  return [event.ctrlKey && 'Ctrl', event.altKey && 'Alt', event.shiftKey && key !== '?' && 'Shift', key]
    .filter(Boolean)
    .join('+');
}
export function Shortcuts({ p, patch }: { p: Preferences; patch: Patch }) {
  const [query, search] = useState('');
  const [editing, edit] = useState<Action | null>(null);
  const [error, warn] = useState('');
  function change(action: Action, value: string[]) {
    patch({ bindings: { ...p.bindings, [action]: value } });
    edit(null);
    warn('');
  }
  return (
    <>
      <div className="line">
        <input
          type="search"
          placeholder="Find a shortcut"
          value={query}
          onChange={(e) => search(e.target.value)}
        />
        <button
          className="small"
          onClick={() => {
            patch({ bindings: {} });
            edit(null);
            warn('');
          }}
        >
          <RotateCcw />
          Reset
        </button>
      </div>
      {error && <p role="alert">{error}</p>}
      {keys
        .filter((k) =>
          [actions[k][0], ...bindings(p, k)].join(' ').toLowerCase().includes(query.toLowerCase()),
        )
        .map((k) => (
          <div className="binding" key={k}>
            <span>{actions[k][0]}</span>
            <button
              className="small"
              disabled={k === 'escape'}
              onBlur={() => edit(null)}
              data-record={editing === k}
              onClick={() => {
                edit(k);
                warn('');
              }}
              onKeyDown={(e) => {
                if (editing !== k) return;
                e.preventDefault();
                e.stopPropagation();
                if (e.key === 'Escape') {
                  edit(null);
                  warn('');
                  return;
                }
                const combo = chord(e.nativeEvent);
                if (!combo) return;
                if (['Alt+F4', 'Alt+Tab', 'Ctrl+Alt+Delete'].includes(combo)) {
                  warn('Reserved by Windows');
                  return;
                }
                const conflict = shortcut(p, e.nativeEvent);
                if (conflict && conflict !== k) {
                  warn(combo + ' already controls ' + actions[conflict][0]);
                  return;
                }
                change(k, [combo]);
              }}
            >
              {editing === k ? 'Press keys…' : bindings(p, k).join(' / ') || 'Assign'}
            </button>
            {k !== 'escape' && (
              <button className="icon" aria-label={'Unbind ' + actions[k][0]} onClick={() => change(k, [])}>
                <X />
              </button>
            )}
          </div>
        ))}
    </>
  );
}
