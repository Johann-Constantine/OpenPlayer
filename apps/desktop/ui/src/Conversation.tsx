import { useText } from './locale';
import { useEffect, useRef, useState } from 'react';
import { Bell, BellOff, MessageCircle, Send, VolumeX } from 'lucide-react';
import { api } from './model';
import type { WatchView } from './Watch';
import './conversation.css';

type Post = { seq: number; sender: number; name: string; text: string; time: number };
export type Extra = {
  enabled: boolean;
  approval: boolean;
  direct: boolean;
  last?: Post;
  sharing: boolean;
  available: boolean;
  receiving: boolean;
  sent: number;
  mbps: number;
};

export function useConversation(v: WatchView | undefined, visible: boolean) {
  const [muted, mute] = useState<number[]>([]);
  const [alerts, toggle] = useState(false);
  const [cleared, clear] = useState(0);
  const [unread, count] = useState(0);
  const [overlay, show] = useState<Post>();
  const seen = useRef(0);
  const last = v?.extra?.last;
  useEffect(() => {
    if (!v) {
      mute([]);
      toggle(false);
      clear(0);
      show(undefined);
      seen.current = 0;
      count(0);
    }
  }, [!!v]);
  useEffect(() => {
    if (visible) {
      count(0);
      show(undefined);
    }
    if (!last || !v || last.seq <= seen.current) return;
    seen.current = last.seq;
    if (visible || muted.includes(last.sender) || last.sender === v.id) return;
    count((n) => n + 1);
    if (alerts) show(last);
  }, [visible, last?.seq]);
  useEffect(() => {
    if (!overlay) return;
    const id = setTimeout(() => show(undefined), 3200);
    return () => clearTimeout(id);
  }, [overlay]);
  return { muted, mute, alerts, toggle, cleared, clear, unread, overlay };
}
export function Conversation({
  v,
  chat,
  send,
}: {
  v: WatchView;
  chat: ReturnType<typeof useConversation>;
  send: (text: string) => Promise<boolean>;
}) {
  const t = useText();
  const [posts, set] = useState<Post[]>([]);
  const [draft, type] = useState('');
  const [error, fail] = useState('');
  const messages = useRef<HTMLDivElement>(null);
  const last = v.extra?.last?.seq ?? 0;
  useEffect(() => {
    if (!last) return;
    let active = true;
    api<Post[]>('watch_messages')
      .then((list) => {
        if (active) set(list);
      })
      .catch(() => {
        if (active) fail('Could not read messages');
      });
    return () => {
      active = false;
    };
  }, [last]);
  useEffect(() => {
    if (messages.current) messages.current.scrollTop = messages.current.scrollHeight;
  }, [posts]);
  if (!v.extra?.enabled) return null;
  return (
    <section className="conversation" aria-label={t('Room chat')}>
      <div className="watch-actions">
        <MessageCircle size={17} />
        <strong>{t('Room chat')}</strong>
        <button
          className="small"
          aria-label="Show messages over video"
          title="Show messages over video"
          aria-pressed={chat.alerts}
          onClick={() => chat.toggle(!chat.alerts)}
        >
          {chat.alerts ? <Bell size={15} /> : <BellOff size={15} />}
        </button>
        <button className="small" onClick={() => chat.clear(last)}>
          {t('Clear here')}
        </button>
      </div>
      <div role="log" ref={messages}>
        {posts
          .filter((p) => p.seq > chat.cleared && !chat.muted.includes(p.sender))
          .map((p) => (
            <div key={p.seq}>
              <bdi>{p.name}</bdi>{' '}
              <time>
                {new Date(p.time * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
              </time>
              <div dir="auto">{p.text}</div>
            </div>
          ))}
      </div>
      <form
        onSubmit={async (e) => {
          e.preventDefault();
          const text = draft.trim();
          if (!text) return;
          if (new TextEncoder().encode(text).length > 480) {
            fail('Shorten this message to 480 bytes.');
            return;
          }
          fail('');
          if (await send(text)) type((current) => (current.trim() === text ? '' : current));
        }}
      >
        <input
          dir="auto"
          autoComplete="off"
          placeholder={t('Message the room')}
          aria-label={t('Message the room')}
          maxLength={480}
          value={draft}
          onChange={(e) => type(e.target.value)}
        />
        <button className="small primary" disabled={!draft.trim()} aria-label={t('Send message')}>
          <Send size={16} />
        </button>
      </form>
      {error && <p role="alert">{error}</p>}
      <div className="react-row">
        {['❤️', '😂', '😮', '😢', '🔥', '👏'].map((r) => (
          <button type="button" key={r} onClick={() => void send(r)}>
            {r}
          </button>
        ))}
      </div>
      <p>Session only · New participants can see the last 80 messages. The bell shows previews over video.</p>
      {v.board.members
        .filter((m) => m.approved && m.id !== v.id)
        .map((m) => (
          <button
            key={m.id}
            className="small"
            aria-pressed={chat.muted.includes(m.id)}
            onClick={() =>
              chat.mute((ids) => (ids.includes(m.id) ? ids.filter((id) => id !== m.id) : [...ids, m.id]))
            }
          >
            <VolumeX size={14} />
            {chat.muted.includes(m.id) ? 'Unmute' : 'Mute'} <bdi>{m.name}</bdi>
          </button>
        ))}
    </section>
  );
}
