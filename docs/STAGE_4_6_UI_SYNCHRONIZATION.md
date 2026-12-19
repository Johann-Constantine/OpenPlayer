# Stage 4.6 control synchronization

The prior volume draft ended at command return. The scrub preview ended at pointer release. Either exposed an earlier poll before a new backend value was available.

## Reconciliation

- `useTransport` keeps one in-flight writer per field. Wheel and key deltas read the latest requested value. Newer requests replace queued ones. An older completion or rejection cannot clear newer input.
- Snapshot reads remain serialized at the existing active and idle cadence. Command success records the highest poll serial already started. Only a later poll reconciles the draft. This respects backend clamps and external changes without a second arbitrary timer. Failure removes the affected draft, reports the error and lets polling restore truth.
- Position, speed and delays are file-scoped. Rust checks generation under the player lock. Opening a replacement invalidates previous drafts. Volume and mute follow the player. Mute is idempotent and preserves volume.
- The timeline keeps drag state locally until commit. The backend marks accepted seeks pending until playback restart, queue overflow or a terminal state. The UI holds the target during seeking and buffering. The final decoder timestamp can legitimately differ. Chapters, shortcuts and pointer seeks share this path.
- While visible and advancing, the timeline projects the last sample by monotonic elapsed time times playback speed. The projection stops after 500 ms and repeated timestamps stall it. Small polling jitter is absorbed. Pauses, frame steps, seeks, buffering, discontinuities, replacement and EOF return to backend positions. No animation IPC runs. A stalled poll cannot advance the entire movie.

## Other controls

Decoder, custom picture values, language, theme and tone preferences come from local settings. Unsent obsolete configuration writes are skipped. Native options cache limits and changed fields. Smart Enhance, profiles, Motion and GPU requests retain their existing serial queue, generation and report tickets. The UI separates pending settings from measured renderer status. Startup cleanup prevents a second mount restoring volume twice. Wheel shortcuts ignore open overlays and browser zoom. The existing focus, hover, drag, lock and hotkey tests remain in place.

Playwright exercises slow commands, a held stale snapshot, 50 → 80 input coalescing, drag with clamp, failed writes, mute, external changes, speed, forward motion, paused rapid seeks, buffering and file replacement. Windows lifecycle tests exercise real restart events and the advanced 200% limit. WebView2 pointer timing and native fullscreen remain physical checks.
