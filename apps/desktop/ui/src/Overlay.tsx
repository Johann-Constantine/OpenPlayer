import { useText } from './locale';
import { useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { useDwell } from './useHud';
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
export type Popup = { x: number; y: number; name: string; above?: boolean; preview?: boolean };

export function Menu({
  popup,
  items,
  close,
  keep,
  leave,
  backToParent,
}: {
  popup: Popup;
  items: Item[];
  close: () => void;
  keep: () => void;
  leave: () => void;
  backToParent?: () => void;
}) {
  const t = useText();
  const dwell = useDwell();
  const [fly, setFly] = useState<{ index: number; popup: Popup }>();
  const child = useRef<HTMLDivElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const [path, select] = useState<number[]>([]);
  const [position, move] = useState({ left: popup.x, top: popup.y });
  const current = path.reduce<Item>((parent, index) => parent.children?.[index] ?? parent, {
    label: popup.name,
    children: items,
  });
  function back() {
    dwell.cancel();
    if (fly) setFly(undefined);
    else if (path.length) select(path.slice(0, -1));
    else if (backToParent) backToParent();
    else close();
  }
  useLayoutEffect(() => {
    const node = panel.current!;
    function place() {
      move({
        left: Math.max(6, Math.min(popup.x, innerWidth - node.offsetWidth - 6)),
        top: Math.max(
          6,
          Math.min(popup.above ? popup.y - node.offsetHeight : popup.y, innerHeight - node.offsetHeight - 6),
        ),
      });
    }
    place();
    node.scrollTop = 0;
    if (!popup.preview)
      (node.querySelector<HTMLButtonElement>(':scope > [role=menuitem]:enabled') ?? node).focus({
        preventScroll: true,
      });
    window.addEventListener('resize', place);
    return () => window.removeEventListener('resize', place);
  }, [path, popup.x, popup.y]);
  return (
    <div
      ref={panel}
      onPointerEnter={keep}
      onPointerLeave={(e) => {
        if (!(e.relatedTarget instanceof Node && child.current?.contains(e.relatedTarget))) leave();
      }}
      onScroll={(e) => {
        if (e.target === panel.current) {
          setFly(undefined);
          dwell.cancel();
        }
      }}
      role="menu"
      tabIndex={-1}
      aria-label={t(current.label)}
      className="panel popup"
      style={position}
      onKeyDown={(e) => {
        dwell.cancel();
        const buttons = Array.from(
          panel.current!.querySelectorAll<HTMLButtonElement>(':scope > [role=menuitem]:enabled'),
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
          {t(current.label)}
        </button>
      )}
      {current.children?.map((item, i) => (
        <button
          key={i}
          role="menuitem"
          aria-haspopup={item.children ? 'menu' : undefined}
          aria-current={item.selected || undefined}
          aria-expanded={item.children ? fly?.index === i : undefined}
          onPointerEnter={(e) => {
            if (!e.isTrusted || e.pointerType !== 'mouse' || e.buttons || popup.preview || backToParent)
              return;
            const button = e.currentTarget;
            dwell.wait(() => {
              if (!button.matches(':hover')) return;
              const parent = panel.current!.getBoundingClientRect();
              const side =
                parent.right + parent.width + 6 <= innerWidth
                  ? parent.right - 1
                  : parent.left - parent.width + 1;
              // On cramped windows keep the in-place, click/keyboard path.
              if (!item.children || side < 6) {
                setFly(undefined);
                return;
              }
              setFly({
                index: i,
                popup: {
                  name: item.label,
                  x: side,
                  y: button.getBoundingClientRect().top - 6,
                  preview: true,
                },
              });
            });
          }}
          onPointerLeave={dwell.cancel}
          disabled={item.disabled}
          onClick={() => {
            dwell.cancel();
            setFly(undefined);
            if (item.children) select([...path, i]);
            else {
              close();
              item.action?.();
            }
          }}
        >
          <span>{t(item.label)}</span>
          {item.selected && <Check />}
          {item.shortcut && <kbd>{item.shortcut}</kbd>}
          {item.children && <ChevronRight />}
        </button>
      ))}
      {fly && current.children?.[fly.index]?.children && (
        <div ref={child} className="flyout" onKeyDown={(e) => e.stopPropagation()}>
          <Menu
            key={fly.index}
            popup={fly.popup}
            items={current.children[fly.index].children!}
            keep={dwell.cancel}
            leave={() => {}}
            close={close}
            backToParent={() => {
              setFly(undefined);
              panel.current?.focus();
            }}
          />
        </div>
      )}
    </div>
  );
}

export function Drawer({
  message,
  title,
  children,
  close,
}: {
  title: string;
  children: ReactNode;
  message?: string;
  close: () => void;
}) {
  const t = useText();
  const ref = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    if (!ref.current?.contains(document.activeElement)) ref.current?.focus();
  }, []);
  return (
    <aside
      ref={ref}
      tabIndex={-1}
      aria-label={t(title)}
      className={title === 'Settings' ? 'panel drawer preferences' : 'panel drawer'}
    >
      <header>
        <h2>{t(title)}</h2>
        <button className="icon" title={t('Close')} aria-label={t('Close panel')} onClick={close}>
          <X />
        </button>
      </header>
      <div className="drawer-content">{children}</div>
      {message && (
        <output className="drawer-feedback" dir="auto">
          {message}
        </output>
      )}
    </aside>
  );
}

export function Timeline({
  animate,
  pending,
  media,
  seek,
  active,
  remaining,
  toggle,
}: {
  animate: boolean;
  pending: boolean;
  media?: Snapshot['playback'];
  seek: (seconds: number) => void;
  active: boolean;
  remaining: boolean;
  toggle: (next: boolean) => void;
}) {
  const duration = media?.duration ?? 0;
  const enabled = active && duration > 0 && media?.details.seekable;
  const [draft, scrub] = useState<number>();
  const [hover, preview] = useState<number>();

  const dragging = useRef(false);
  const position = media?.position ?? 0;
  const running =
    animate &&
    enabled &&
    draft === undefined &&
    !pending &&
    !media?.seekPending &&
    !media?.paused &&
    !media?.details.seeking &&
    !media?.details.buffering &&
    media?.status === 'ready';
  const [clockPos, move] = useState(position);
  const anchor = useRef({ position, when: performance.now(), running: false });
  useLayoutEffect(() => {
    const now = performance.now(),
      last = anchor.current;
    const forward = !!running && last.running && position >= last.position;
    anchor.current = { position, when: now, running: !!running };
    if (!running) {
      move(position);
      return;
    }
    // Bound extrapolation to one normal idle polling interval. Repeated
    // timestamps indicate a stalled clock. Discontinuities reset immediately.
    const rate = media?.details.speed || 1;
    const max = forward && position === last.position ? 0 : 0.5;
    let id = 0;
    function tick() {
      const elapsed = Math.min(max, (performance.now() - now) / 1000);
      const projected = position + elapsed * rate;
      move((old) => (forward && old - position <= 0.55 * rate ? Math.max(old, projected) : projected));
      if (elapsed < max) id = requestAnimationFrame(tick);
    }
    tick();
    return () => cancelAnimationFrame(id);
  }, [media?.details.tracks, media?.details.speed, running, position]);
  const value = Math.max(0, Math.min(draft ?? (running ? clockPos : position), duration || Infinity));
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
