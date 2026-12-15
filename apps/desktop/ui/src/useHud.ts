import { useEffect, useRef, useState } from 'react';

// WebView2 focus and Win32 owner focus can diverge. Only real interaction,
// playback transitions and explicit panels participate in the idle deadline.
export function useHud(pinned: boolean, delay: number, fullscreen: boolean, generation: number) {
  const [touch, setTouch] = useState(() => matchMedia('(pointer: coarse)').matches);
  const [awake, wake] = useState(true);
  const last = useRef<{ x: number; y: number } | null>(null);
  const held = useRef(new Set<number>());
  useEffect(() => {
    let timer = 0;
    function restart() {
      wake(true);
      clearTimeout(timer);
      if (!pinned && !held.current.size) timer = window.setTimeout(() => wake(false), delay * 1000);
    }
    function release(event: Event) {
      // Removing the HUD can blur a descendant without changing window focus.
      if (event.target !== window && event.target !== document) return;
      held.current.clear();
      restart();
    }
    function input(e: Event) {
      if (!e.isTrusted) return;
      if (e instanceof PointerEvent) {
        const point = { x: e.screenX, y: e.screenY };
        if (e.type === 'pointermove') {
          const prev = last.current;
          // Resizing, hiding controls and cursor changes can generate stationary moves.
          if (prev && Math.hypot(point.x - prev.x, point.y - prev.y) < 3) return;
          if (e.pointerType === 'mouse' && !e.buttons) held.current.delete(e.pointerId);
        }
        last.current = point;
        if (e.type === 'pointerdown' && (e.target as Element)?.closest?.('input[type=range],button')) {
          held.current.add(e.pointerId);
        }
        if (e.type === 'pointerup' || e.type === 'pointercancel' || e.type === 'lostpointercapture') {
          if (!held.current.delete(e.pointerId) && e.type === 'lostpointercapture') return;
        } else if (e.pointerType === 'touch' || e.pointerType === 'pen') setTouch(true);
        else if (e.pointerType === 'mouse') setTouch(false);
      }
      restart();
    }
    const events = [
      'pointermove',
      'pointerdown',
      'pointerup',
      'pointercancel',
      'lostpointercapture',
      'keydown',
      'wheel',
    ];
    const transitions = ['blur', 'focus', 'resize', 'visibilitychange'];
    events.forEach((name) => window.addEventListener(name, input, true));
    transitions.forEach((name) => window.addEventListener(name, release, true));
    restart();
    return () => {
      clearTimeout(timer);
      events.forEach((name) => window.removeEventListener(name, input, true));
      transitions.forEach((name) => window.removeEventListener(name, release, true));
    };
  }, [pinned, delay, fullscreen, generation]);
  return { touch, visible: awake || pinned };
}

// All hover navigation uses a cancellable dwell. Click/tap always takes precedence.
export function useDwell() {
  const timer = useRef(0);
  function cancel() {
    clearTimeout(timer.current);
  }
  useEffect(() => cancel, []);
  return {
    cancel,
    wait(action: () => void, delay = 300) {
      cancel();
      timer.current = window.setTimeout(action, delay);
    },
  };
}
