# Beta 2 desktop review

The desktop retains the two-second idle policy, narrow transport bar, hover tools and visible timeline below drawers. Touch and pen retain large controls and lock. The More and right-click menus expose less frequent tools. Settings has a category search, section reset and previewed settings import. Video and audio preferences remain independent from room participants.

## Rendered checks

Chromium rendered the actual React components with a controlled Tauri IPC fixture. Its blank video surface does not test the native compositor. The inspection covered empty player, playing, paused fullscreen, basic and advanced Settings, media info, direct room configuration, two languages side by side in dialogue, loudness controls, clip, frame and GIF editors, plugin permissions, token controls and recovery. NSIS welcome was inspected separately on Wine. Full first launch in WebView2 still needs Windows.

- At compact widths transient pause feedback obscured a heading. Opening a panel now clears the old message. New feedback has its own area outside the scrolling content. Retested at 760 × 540.
- With a missing playback engine, a floating warning could touch the player logo and leave disabled open buttons. The dedicated recovery view distinguishes the developer launcher from installer or portable repair, with separately expandable technical detail. Retested at 640 × 480.
- The clip timestamp link now uses a vector icon. Checked 640 × 480 GIF, 900 × 620 stills and 1200 × 830 clips with the seek bar visible. Frame and clip panes can scroll vertically.
- Theme and settings inputs needed distinct test selectors. The import regression now checks exclusion of private fields, explicit apply and language persistence. The full suite was repeated after an initial hot-reload and timing-sensitive run. No product timing thresholds were relaxed.

Run `npm --prefix apps/desktop/ui run test:ui` with Playwright Chromium installed. The visual states test saves image files to its test output directory. Check the [owner guide](BETA_2_TESTING.md) for Narrator, WebView2 focus, pen, touch, large text, native scaling changes and physical fullscreen tests.
