import { useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { Check, ChevronLeft, ChevronRight, X } from 'lucide-react';
import { clock, type Snapshot } from './model';

export type Item = {
  label: string;
  action?: () => void;
  children?: Item[];
  shortcut?: string;
  selected?: boolean;
  disabled?: boolean;
};
export type Popup = { x: number; y: number; name: string };

export function Menu({ popup, items, close }: { popup: Popup; items: Item[]; close: () => void }) {
  const panel = useRef<HTMLDivElement>(null);
  const [path, select] = useState<number[]>([]);
  const [position, move] = useState({ left: popup.x, top: popup.y });
  const current = path.reduce<Item>((parent, index) => parent.children?.[index] ?? parent, {
    label: popup.name,
    children: items,
  });
  function back() {
    if (path.length) select(path.slice(0, -1));
    else close();
  }
  useLayoutEffect(() => {
    const node = panel.current!;
    function place() {
      move({
        left: Math.max(6, Math.min(popup.x, innerWidth - node.offsetWidth - 6)),
        top: Math.max(6, Math.min(popup.y, innerHeight - node.offsetHeight - 6)),
      });
    }
    place();
    node.scrollTop = 0;
    (node.querySelector<HTMLButtonElement>('[role=menuitem]:enabled') ?? node).focus({ preventScroll: true });
    window.addEventListener('resize', place);
    return () => window.removeEventListener('resize', place);
  }, [path, popup]);
  return (
    <div
      ref={panel}
      role="menu"
      tabIndex={-1}
      aria-label={current.label}
      className="panel popup"
      style={position}
      onKeyDown={(e) => {
        const buttons = Array.from(
          panel.current!.querySelectorAll<HTMLButtonElement>('[role=menuitem]:enabled'),
        );
        const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
        if (e.key === 'ArrowLeft' || e.key === 'Escape') back();
        else if (['ArrowDown', 'ArrowUp', 'Home', 'End', 'Tab'].includes(e.key)) {
          const delta = e.key === 'ArrowUp' || e.shiftKey ? -1 : 1;
          buttons[
            e.key === 'Home'
              ? 0
              : e.key === 'End'
                ? buttons.length - 1
                : (index + delta + buttons.length) % buttons.length
          ]?.focus();
        } else if (e.key === 'ArrowRight' && buttons[index]?.hasAttribute('aria-haspopup'))
          buttons[index].click();
        else return;
        e.stopPropagation();
        e.preventDefault();
      }}
    >
      {path.length > 0 && (
        <button className="back" onClick={back}>
          <ChevronLeft />
          {current.label}
        </button>
      )}
      {current.children?.map((item, i) => (
        <button
          key={i}
          role="menuitem"
          aria-haspopup={item.children ? 'menu' : undefined}
          aria-current={item.selected || undefined}
          disabled={item.disabled}
          onClick={() => {
            if (item.children) select([...path, i]);
            else {
              close();
              item.action?.();
            }
          }}
        >
          <span>{item.label}</span>
          {item.selected && <Check />}
          {item.shortcut && <kbd>{item.shortcut}</kbd>}
          {item.children && <ChevronRight />}
        </button>
      ))}
    </div>
  );
}

export function Drawer({
  title,
  children,
  close,
}: {
  title: string;
  children: ReactNode;
  close: () => void;
}) {
  const ref = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    if (!ref.current?.contains(document.activeElement)) ref.current?.focus();
  }, []);
  return (
    <aside ref={ref} tabIndex={-1} aria-label={title} className="panel drawer">
      <header>
        <h2>{title}</h2>
        <button className="icon" title="Close" aria-label="Close panel" onClick={close}>
          <X />
        </button>
      </header>
      <div className="drawer-content">{children}</div>
    </aside>
  );
}

export function Timeline({
  media,
  seek,
  active,
}: {
  media?: Snapshot['playback'];
  seek: (seconds: number) => void;
  active: boolean;
}) {
  const duration = media?.duration ?? 0;
  const enabled = active && duration > 0 && media?.details.seekable;
  const [draft, scrub] = useState<number>();
  const [hover, preview] = useState<number>();
  const [remaining, toggle] = useState(false);
  const dragging = useRef(false);
  const value = Math.max(0, Math.min(draft ?? media?.position ?? 0, duration || Infinity));
  const percent = (time: number) =>
    duration ? Math.min(100, Math.max(0, (100 * time) / duration)) + '%' : '0%';
  const chapter = media?.details.chapters.filter((c) => c.time <= (hover ?? 0)).at(-1);
  function commit(position: number) {
    dragging.current = false;
    scrub(undefined);
    seek(position);
  }
  function cancel() {
    dragging.current = false;
    scrub(undefined);
    preview(undefined);
  }
  return (
    <div className="timeline">
      <time>{clock(value)}</time>
      <div className="track" style={{ '--progress': percent(value) } as CSSProperties}>
        <div className="groove">
          {duration > 0 &&
            media?.details.chapters.map((c, i) => <i key={i} style={{ left: percent(c.time) }} />)}
          {[media?.details.loopA, media?.details.loopB].map(
            (t, i) => t != null && <b key={i} style={{ left: percent(t) }} />,
          )}
        </div>
        <input
          type="range"
          min={0}
          max={duration || 1}
          value={duration ? value : 0}
          step="0.01"
          aria-label="Seek"
          aria-valuetext={clock(value)}
          disabled={!enabled}
          onPointerMove={(e) => {
            const rect = e.currentTarget.getBoundingClientRect();
            preview(Math.max(0, Math.min(duration, ((e.clientX - rect.left) * duration) / rect.width)));
          }}
          onPointerLeave={() => preview(undefined)}
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            dragging.current = true;
            e.currentTarget.setPointerCapture(e.pointerId);
          }}
          onChange={(e) => {
            if (dragging.current) scrub(+e.target.value);
          }}
          onPointerCancel={cancel}
          onPointerUp={(e) => {
            if (dragging.current) commit(+e.currentTarget.value);
          }}
          onKeyDown={(e) => {
            if (e.key === 'Escape' && dragging.current) {
              cancel();
              e.stopPropagation();
              e.preventDefault();
              return;
            }
            const keys: Record<string, number> = {
              ArrowLeft: value - 5,
              ArrowRight: value + 5,
              Home: 0,
              End: duration,
              ArrowUp: value + 1,
              ArrowDown: value - 1,
            };
            if (e.key in keys) {
              e.preventDefault();
              e.stopPropagation();
              commit(keys[e.key]);
            }
          }}
        />
        {enabled && hover !== undefined && (
          <output style={{ left: 'clamp(52px,' + percent(hover) + ',100% - 52px)' }}>
            {clock(hover)}
            {chapter && <small>{chapter.title}</small>}
          </output>
        )}
      </div>
      <button title="Toggle remaining time" onClick={() => toggle(!remaining)}>
        {duration ? (remaining ? '−' + clock(duration - value) : clock(duration)) : '––:––'}
      </button>
    </div>
  );
}
