import { useRef, useState } from 'react';
import { api, type Snapshot } from './model';

type Field = 'position' | 'volume' | 'muted' | 'speed' | 'audioDelay' | 'subtitleDelay';
type Op = { value: number; generation?: number; after?: number };
type Media = Snapshot['playback'];

// One writer per property. A completed IPC call fences off all snapshots
// already in flight. The next read is authoritative, including backend clamps.
export function useTransport(raw: Media | undefined, fail: (reason: unknown) => void) {
  const poll = useRef(0);
  const pending = useRef(new Map<Field, Op>()).current;
  const busy = useRef(new Set<Field>()).current;
  const [, refresh] = useState(0);
  function accept(media: Media, serial: number) {
    for (const [field, op] of pending) {
      if (op.generation !== undefined && op.generation !== media.generation) {
        pending.delete(field);
        continue;
      }
      if (op.after === undefined || serial <= op.after) continue;
      if (
        field === 'position' &&
        media.status === 'ready' &&
        (media.seekPending || media.details.seeking || media.details.buffering)
      )
        continue;
      pending.delete(field);
    }
  }
  function value(key: Field, fallback: number) {
    return pending.get(key)?.value ?? fallback;
  }
  function set(key: Field, value: number) {
    const global = key === 'volume' || key === 'muted';
    const generation = global ? undefined : raw?.generation;
    if (!global && generation === undefined) return;
    pending.set(key, { value, generation });
    refresh((n) => n + 1);
    if (!busy.has(key)) void send(key);
  }
  async function send(key: Field) {
    busy.add(key);
    try {
      while (pending.has(key)) {
        const op = pending.get(key)!;
        const { value, generation } = op;
        try {
          if (key === 'position') await api('seek', { position: value, generation });
          else if (key === 'volume') await api('set_volume', { volume: value });
          else if (key === 'muted') await api('toggle_mute', { muted: !!value });
          else await api('control', { control: { type: key, value }, generation });
          if (pending.get(key) === op) {
            op.after = poll.current;
            break;
          }
        } catch (err) {
          if (pending.get(key) === op) {
            pending.delete(key);
            refresh((n) => n + 1);
            fail(err);
            break;
          }
        }
      }
    } finally {
      busy.delete(key);
    }
  }
  const media = raw && {
    ...raw,
    position: value('position', raw.position),
    volume: value('volume', raw.volume),
    muted: !!value('muted', Number(raw.muted)),
    details: {
      ...raw.details,
      speed: value('speed', raw.details.speed),
      audioDelay: value('audioDelay', raw.details.audioDelay),
      subtitleDelay: value('subtitleDelay', raw.details.subtitleDelay),
    },
  };
  return { media, set, value, begin: () => ++poll.current, accept, seeking: pending.has('position') };
}
