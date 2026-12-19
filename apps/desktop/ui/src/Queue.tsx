import { useEffect, useRef, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import {
  ArrowDown,
  ArrowUp,
  FilePlus,
  FolderOpen,
  GripVertical,
  ListPlus,
  Repeat,
  Repeat1,
  Save,
  Shuffle,
  Trash2,
  X,
} from 'lucide-react';
import { api, basename, clock, native, read, write, type Preferences, type Snapshot } from './model';

type Entry = { path: string; id: number };
type Recent = { path: string; position: number };
type Mode = 'play' | 'next' | 'append';
type Import = { files: string[]; skipped: number; truncated: boolean };
const historyKey = 'openplayer.history';
const stream = (path: string) => /^https?:\/\//i.test(path);
let sequence = 0;
export function useQueue(snapshot: Snapshot | undefined, p: Preferences, notify: (text: string) => void) {
  const [items, setItems] = useState<Entry[]>([]);
  const [active, setActive] = useState<Entry>();
  const [repeat, loop] = useState<'off' | 'all' | 'one'>('off');
  const [shuffle, mix] = useState(false);
  const [busy, setBusy] = useState(false);
  const [recent, updateHistory] = useState<Recent[]>(() =>
    read<Recent[]>(historyKey, []) instanceof Array
      ? read<Recent[]>(historyKey, [])
          .filter((v) => typeof v?.path === 'string' && Number.isFinite(v.position))
          .slice(0, 30)
      : [],
  );
  const [resume, offer] = useState<number>();
  const id = useRef(Date.now());
  const current = useRef<Entry | undefined>(undefined);
  const generation = useRef(0);
  const lastFile = useRef(0);
  const ended = useRef(-1);
  const pending = useRef(false);
  const previous = useRef<number[]>([]);
  const media = snapshot?.playback;
  const index = items.findIndex((item) => item.id === active?.id);
  const nextAfterRemoval = useRef(0);

  function history(entries: Recent[]) {
    updateHistory(entries);
    if (!write(historyKey, entries)) notify('Cannot save recent files');
  }
  function remember(file: Entry, position: number) {
    if (!p.history || stream(file.path)) return;
    const entry = { path: file.path, position: p.resume ? position : 0 };
    history([entry, ...recent.filter((r) => r.path !== file.path)].slice(0, 30));
  }
  async function play(entry: Entry) {
    if (pending.current) return;
    pending.current = true;
    if (active && resume === undefined && media?.status === 'ready' && media.position > 1)
      remember(active, media.position);
    try {
      generation.current = stream(entry.path)
        ? await api<number>('open_stream', { url: entry.path })
        : await api<number>('open_media', { path: entry.path });
      current.current = entry;
      setActive(entry);
      offer(undefined);
    } catch (e) {
      notify(String(e));
    } finally {
      pending.current = false;
    }
  }
  async function add(paths: string[], mode: Mode = 'play') {
    if (!paths.length) return;
    const request = ++id.current;
    setBusy(true);
    try {
      const siblings = mode === 'play' && paths.length === 1 && p.siblings;
      const data =
        paths.length === 1 && stream(paths[0])
          ? { files: paths, skipped: 0, truncated: false }
          : await api<Import>('import_files', { paths, siblings, id: request });
      if (id.current !== request) return;
      if (!data.files.length) {
        notify('No readable media found');
        return;
      }
      if (data.skipped || data.truncated)
        notify((data.truncated ? 'First 10,000 items. ' : '') + data.skipped + ' entries skipped');
      const entries = data.files.map((path) => ({ id: ++sequence, path }));
      if (mode === 'play') {
        previous.current = [];
        setItems(entries);
        await play(entries.find((e) => e.path === paths[0]) ?? entries[0]);
      } else {
        setItems((list) => {
          const at = mode === 'next' ? list.findIndex((e) => e.id === current.current?.id) + 1 : list.length;
          return [...list.slice(0, at), ...entries, ...list.slice(at)];
        });
        if (!active) await play(entries[0]);
      }
    } catch (e) {
      if (id.current === request) notify(String(e));
    } finally {
      if (id.current === request) setBusy(false);
    }
  }
  async function browse(folder = false, mode: Mode = 'play') {
    try {
      const result = await open({ multiple: !folder, directory: folder });
      if (result) await add(Array.isArray(result) ? result : [result], mode);
    } catch (e) {
      notify(String(e));
    }
  }
  function advance(delta: number, automatic = false) {
    if (!items.length) return;
    if (automatic && repeat === 'one' && index >= 0) {
      void play(items[index]);
      return;
    }
    let target = index < 0 ? nextAfterRemoval.current + (delta < 0 ? -1 : 0) : index + delta;
    if (shuffle && items.length > 1) {
      if (delta < 0 && previous.current.length) {
        const last = previous.current.pop();
        target = items.findIndex((e) => e.id === last);
      } else {
        const choices = items.filter((e) => e.id !== active?.id && !previous.current.includes(e.id));
        if (!choices.length && automatic && repeat === 'off') return;
        if (!choices.length) previous.current = [];
        const pool = choices.length ? choices : items.filter((e) => e.id !== active?.id);
        if (active) previous.current.push(active.id);
        void play(pool[Math.floor(Math.random() * pool.length)]);
        return;
      }
    }
    if (target < 0 || target >= items.length) {
      if (automatic && repeat !== 'all') return;
      target = delta < 0 ? items.length - 1 : 0;
    }
    void play(items[target]);
  }

  const addRef = useRef(add);
  addRef.current = add;
  useEffect(() => {
    if (!native || !snapshot) return;
    const drop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === 'drop') void addRef.current(payload.paths, current.current ? 'append' : 'play');
    });
    void drop.catch((e) => notify(String(e)));
    void api<string[]>('startup_files')
      .then((paths) => addRef.current(paths))
      .catch((e) => notify(String(e)));
    return () => {
      void drop.then(
        (remove) => remove(),
        () => {},
      );
    };
  }, [!!snapshot]);
  useEffect(() => {
    if (
      !media ||
      !active ||
      generation.current !== media.generation ||
      pending.current ||
      active.id !== current.current?.id
    )
      return;
    if (media.status === 'ready') {
      ended.current = -1;
      if (lastFile.current !== media.generation) {
        lastFile.current = media.generation;
        const saved = recent.find((e) => e.path === active.path)?.position ?? 0;
        if (!snapshot?.watch && p.resume && p.history && saved > 3 && saved < (media.duration ?? 0) - 3)
          offer(saved);
        remember(active, saved);
      } else if (
        p.resume &&
        recent.some((item) => item.path === active.path) &&
        !resume &&
        Math.floor(media.position) % 5 === 0 &&
        Math.abs((recent[0]?.position ?? 0) - media.position) > 2
      ) {
        remember(active, media.position);
      }
    }
    if (media.status === 'ended' && ended.current !== media.generation) {
      ended.current = media.generation;
      remember(active, 0);
      if (!snapshot?.watch) advance(1, true);
    }
    if (media.status === 'idle') {
      current.current = undefined;
      setActive(undefined);
      offer(undefined);
    }
  }, [active, media?.generation, media?.status, Math.floor(media?.position ?? 0)]);
  function move(from: number, to: number) {
    if (from < 0 || to < 0 || to >= items.length) return;
    const next = [...items];
    next.splice(to, 0, ...next.splice(from, 1));
    setItems(next);
  }
  function remove(entry: Entry) {
    if (active?.id === entry.id) nextAfterRemoval.current = index;
    previous.current = previous.current.filter((id) => id !== entry.id);
    setItems(items.filter((e) => e.id !== entry.id));
  }
  function cancel() {
    setBusy(false);
    void api('cancel_import', { id: ++id.current }).catch((e) => notify(String(e)));
  }
  async function save() {
    try {
      if (await api('save_playlist', { paths: items.map((item) => item.path) })) notify('Playlist saved');
    } catch (e) {
      notify(String(e));
    }
  }
  return {
    items,
    active,
    busy,
    cancel,
    play,
    advance,
    add,
    browse,
    move,
    remove,
    save,
    repeat,
    shuffle,
    recent,
    history,
    resume,
    offer,
    clear: () => {
      setItems([]);
      nextAfterRemoval.current = 0;
      previous.current = [];
    },
    toggleShuffle: () => {
      mix(!shuffle);
      previous.current = [];
    },
    toggleRepeat: () => loop(repeat === 'off' ? 'all' : repeat === 'all' ? 'one' : 'off'),
  };
}

export function Queue({ queue: q, showRecent }: { queue: ReturnType<typeof useQueue>; showRecent: boolean }) {
  const [query, search] = useState('');
  const [history, setHistory] = useState(showRecent);
  const [drag, setDrag] = useState<number | null>(null);
  useEffect(() => {
    function release() {
      setDrag(null);
    }
    window.addEventListener('pointerup', release);
    window.addEventListener('pointercancel', release);
    window.addEventListener('blur', release);
    return () => {
      window.removeEventListener('pointerup', release);
      window.removeEventListener('pointercancel', release);
      window.removeEventListener('blur', release);
    };
  }, []);
  const matches = (path: string) => basename(path).toLowerCase().includes(query.toLowerCase());
  return (
    <>
      <div className="segments">
        <button aria-pressed={!history} onClick={() => setHistory(false)}>
          Queue · {q.items.length}
        </button>
        <button aria-pressed={history} onClick={() => setHistory(true)}>
          Recent
        </button>
      </div>
      <input
        type="search"
        placeholder="Search files"
        aria-label="Search files"
        value={query}
        onChange={(e) => search(e.target.value)}
      />
      {history ? (
        <>
          {!q.recent.length && <p>No recent files</p>}
          {q.recent
            .filter((e) => matches(e.path))
            .map((entry) => (
              <div className="entry" key={entry.path}>
                <button className="filename" title={entry.path} onClick={() => void q.add([entry.path])}>
                  {basename(entry.path)}
                </button>
                <time>{clock(entry.position)}</time>
                <button
                  className="icon"
                  aria-label="Remove recent file"
                  onClick={() => q.history(q.recent.filter((e) => e !== entry))}
                >
                  <X />
                </button>
              </div>
            ))}
          <button className="small" onClick={() => q.history([])}>
            Clear history
          </button>
        </>
      ) : (
        <>
          <div className="line">
            <button className="small" title="Append files" onClick={() => void q.browse(false, 'append')}>
              <FilePlus />
              Add
            </button>
            <button
              className="small"
              title="Insert after current"
              onClick={() => void q.browse(false, 'next')}
            >
              <ListPlus />
              Next
            </button>
            <button className="icon" title="Append folder" onClick={() => void q.browse(true, 'append')}>
              <FolderOpen />
            </button>
            <button className="icon" aria-pressed={q.shuffle} title="Shuffle" onClick={q.toggleShuffle}>
              <Shuffle />
            </button>
            <button
              className="icon"
              aria-pressed={q.repeat !== 'off'}
              title={'Repeat · ' + q.repeat}
              onClick={q.toggleRepeat}
            >
              {q.repeat === 'one' ? <Repeat1 /> : <Repeat />}
            </button>
          </div>
          {!q.items.length && <p>Drop files or folders here to build your queue.</p>}
          {q.items.map(
            (entry, i) =>
              matches(entry.path) && (
                <div
                  className="entry"
                  key={entry.id}
                  data-active={q.active === entry}
                  onPointerEnter={(e) => {
                    if (drag !== null && e.buttons === 1 && drag !== i) {
                      q.move(drag, i);
                      setDrag(i);
                    }
                  }}
                >
                  <button
                    className="grip icon"
                    aria-label="Drag to reorder"
                    onPointerDown={(e) => {
                      if (e.button === 0) setDrag(i);
                    }}
                  >
                    <GripVertical />
                  </button>
                  <button
                    className="filename"
                    onClick={() => void q.play(entry)}
                    title={basename(entry.path)}
                  >
                    {basename(entry.path)}
                  </button>
                  <button
                    className="icon"
                    aria-label="Move up"
                    disabled={i === 0}
                    onClick={() => q.move(i, i - 1)}
                  >
                    <ArrowUp />
                  </button>
                  <button
                    className="icon"
                    aria-label="Move down"
                    disabled={i === q.items.length - 1}
                    onClick={() => q.move(i, i + 1)}
                  >
                    <ArrowDown />
                  </button>
                  <button className="icon" aria-label="Remove" onClick={() => q.remove(entry)}>
                    <X />
                  </button>
                </div>
              ),
          )}
          {!!q.items.length && (
            <div className="line">
              <button className="small" onClick={() => void q.save()}>
                <Save />
                Save playlist
              </button>
              <button className="small" onClick={q.clear}>
                <Trash2 />
                Clear queue
              </button>
            </div>
          )}
        </>
      )}
    </>
  );
}
