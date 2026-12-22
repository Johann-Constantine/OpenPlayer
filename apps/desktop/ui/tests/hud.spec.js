import { test, expect } from '@playwright/test';

// Use real DOM controls, with the native boundary replaced by a small IPC fixture.
// DLL playback and Win32 embedding run separately in the Rust smoke tests.
test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    window.isTauri = true;
    window.commands = [];
    window.state = {
      hardware: { cpu: 'CPU', graphics: [{ name: 'GPU' }] },
      requestedDecoder: 'auto-safe',
      profile: 'highRefresh',
      display: null,
      connectedDisplays: [],
      playback: {
        status: 'ready',
        warnings: [],
        fileName: 'Video.mp4',
        generation: 1,
        hasVideo: true,
        paused: false,
        muted: false,
        subtitleDelay: 0,
        audioDelay: 0,
        position: 1000,
        duration: 1420,
        volume: 85,
        decoder: 'd3d11va',
        decoderKnown: true,
        version: 'mpv 0.40',
        details: {
          width: 1920,
          height: 1080,
          fps: 60,
          codec: 'hevc',
          audioId: 1,
          subtitleId: 1,
          subtitlesVisible: true,
          speed: 1,
          seekable: true,
          tracks: [
            { kind: 'audio', id: 1, codec: 'AAC', language: 'eng', channels: '5.1', flags: ['default'] },
            { kind: 'sub', id: 1, codec: 'ass', language: 'jpn', flags: [] },
          ],
          chapters: [
            { time: 90, title: 'Intro' },
            { time: 700, title: 'Second act' },
          ],
        },
      },
    };
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'hud' }, currentWebview: { label: 'hud' } },
      transformCallback: () => 1,
      invoke: async (name, args) => {
        if (name === 'configure') state.requestedDecoder = args.options.decoder;
        if (name === 'diagnostics')
          return {
            generation: state.playback.generation,
            renderer: 'gpu-next',
            backend: 'd3d11',
            configuredHwdec: state.requestedDecoder,
          };
        if (name === 'snapshot') {
          const result = structuredClone(state);
          state.playback.warnings = [];
          return result;
        }
        commands.push({ name, args });
        if (name === 'calibrate') return { elapsedMs: 1750, filterFps: 48, recommendedHeight: 180, drops: 0 };
        if (name === 'exclusive') state.exclusive = args.enabled;
        if (name === 'components')
          return [
            {
              id: 'mpv-af46702',
              url: 'https://github.com/zhongfly/mpv-winbuild',
              size: 33641848,
              status: args.action === 'install' ? 'Verified' : 'Available',
            },
          ];
        if (name === 'startup_files') return [];
        if (name === 'watch_messages') return [state.watch.extra.last];
        if (name === 'plugin:dialog|open') return ['A.mp4', 'B.mp4', 'C.mp4'];
        if (name === 'plugin:app|version') return '0.1.0';
        if (name === 'toggle_mute') state.playback.muted = args.muted;
        if (name === 'control' && ['speed', 'subtitleDelay', 'audioDelay'].includes(args.control.type))
          state.playback.details[args.control.type] = args.control.value;
        if (name === 'toggle_pause') state.playback.paused = !state.playback.paused;
        if (name === 'window_action' && args.action === 'fullscreen') state.fullscreen = !state.fullscreen;
        if (name === 'set_volume') state.playback.volume = args.volume;
        if (name === 'seek') state.playback.position = args.position;
        if (name === 'import_files') return { files: args.paths, skipped: 0, truncated: false };
        if (name === 'open_media') {
          state.playback.generation++;
          state.playback.fileName = args.path;
          state.playback.status = 'ready';
          return state.playback.generation;
        }
        return true;
      },
    };
  });
  await page.goto('/');
  await expect(page.locator('.video')).toBeVisible();
});

test('idle timeout, pointer wake, lock and fullscreen', async ({ page }) => {
  await page.mouse.move(500, 400);
  await expect(page.locator('.hud')).toBeHidden({ timeout: 3500 });
  await expect(page.locator('.surface')).toHaveCSS('cursor', 'none');
  await page.mouse.move(510, 400);
  await expect(page.locator('.hud')).toBeVisible();
  await page.keyboard.press('Control+l');
  await expect(page.locator('.unlock')).toBeVisible();
  await page.keyboard.press('f');
  expect(await page.evaluate(() => !!state.fullscreen)).toBe(false);
  await page.keyboard.press('Control+l');
  await page.mouse.dblclick(500, 400);
  await expect(page.locator('.windows')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(page.locator('.windows')).toHaveCount(1);
});

test('small window, pinned timeline, system theme and saved appearance', async ({ page }) => {
  await page.setViewportSize({ width: 640, height: 480 });
  await page.emulateMedia({ colorScheme: 'dark' });
  const html = page.locator('html');
  await expect(html).toHaveAttribute('data-theme', 'dark');
  await page.keyboard.press('Control+,');
  await page.locator('.category').first().click();
  await page.getByText('light', { exact: true }).click();
  await expect(html).toHaveAttribute('data-theme', 'light');
  const seek = page.getByRole('slider', { name: 'Seek' });
  await seek.hover({ position: { x: 100, y: 12 } });
  await expect(page.locator('.track output')).toContainText('Intro');
  await page.mouse.down();
  await page.mouse.move(310, 402);
  await page.keyboard.press('Escape');
  await page.mouse.up();
  expect(await page.evaluate(() => commands.some((c) => c.name === 'seek'))).toBe(false);
  await seek.click({ position: { x: 200, y: 12 } });
  expect(await page.evaluate(() => commands.some((c) => c.name === 'seek'))).toBe(true);
  await expect(page.locator('.drawer')).toBeVisible();
  await page.reload();
  await expect(html).toHaveAttribute('data-theme', 'light');
});

test('context menu track selection and keyboard navigation', async ({ page }) => {
  await page.mouse.click(330, 260, { button: 'right' });
  await page.getByRole('menuitem', { name: 'Audio track' }).focus();
  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('menuitem', { name: 'ENG · AAC · 5.1 · default' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveAccessibleName('More');
  await page.getByRole('menuitem', { name: 'Subtitle track' }).click();
  await page.getByRole('menuitem', { name: 'Off', exact: true }).click();
  expect(await page.evaluate(() => commands.at(-1).args.control)).toEqual({ type: 'subtitle', value: null });
});

test('typing, shortcut conflicts and remapping', async ({ page }) => {
  await page.keyboard.press('F1');
  await page.getByPlaceholder('Find a shortcut').pressSequentially('pause');
  await page.locator('.binding [data-record]').first().click();
  await page.keyboard.press('f');
  await expect(page.getByRole('alert')).toContainText('Fullscreen');
  await page.keyboard.press('y');
  await page.keyboard.press('Escape');
  await page.keyboard.press('y');
  expect(await page.evaluate(() => state.playback.paused)).toBe(true);
});

test('playlist reorder, search and advance on end', async ({ page }) => {
  await page.keyboard.press('Control+o');
  await page.keyboard.press('p');
  const files = page.locator('.filename');
  await expect(files).toHaveText(['A.mp4', 'B.mp4', 'C.mp4']);
  await page.getByLabel('Move up').last().click();
  await expect(files).toHaveText(['A.mp4', 'C.mp4', 'B.mp4']);
  await page.getByLabel('Search files').fill('C.');
  await expect(files).toHaveCount(1);
  await page.evaluate(() => (state.playback.status = 'ended'));
  await expect.poll(() => page.evaluate(() => state.playback.fileName)).toBe('C.mp4');
});

test('GitHub release checks require an explicit request', async ({ page }) => {
  let requests = 0;
  await page.route('https://api.github.com/**', (route) =>
    route.fulfill({ json: { tag_name: ++requests === 1 ? 'v0.2.0' : 'v0.1.0' } }),
  );
  await page.keyboard.press('Control+,');
  await page.locator('.category').filter({ hasText: 'Updates' }).click();
  expect(requests).toBe(0);
  await page.getByRole('button', { name: 'Check for Updates' }).click();
  await expect(page.getByText(/New release available/)).toBeVisible();
  await page.keyboard.press('Escape');
  await page.mouse.click(330, 260, { button: 'right' });
  await page.getByRole('menuitem', { name: 'Check for Updates' }).click();
  await expect(page.getByText(/up to date/)).toBeVisible();
  expect(requests).toBe(2);
});

test('theme token validation and restricted engine options', async ({ page }) => {
  await page.keyboard.press('Control+,');
  await page.locator('.category').first().click();
  await page.getByText('Custom theme').click();
  const json = page.getByLabel('Theme JSON');
  const tokens = { accent: '#ffffff', mode: 'dark', density: 110, radius: 18 };
  await json.fill(JSON.stringify({ ...tokens, css: 'url(https://example.org)' }));
  await expect(page.getByRole('button', { name: 'Apply' })).toBeDisabled();
  await json.fill(JSON.stringify(tokens));
  await page.getByRole('button', { name: 'Apply' }).click();
  const properties = await page.evaluate(() =>
    ['--op-radius', '--op-density', '--op-on-accent'].map((k) =>
      document.documentElement.style.getPropertyValue(k),
    ),
  );
  expect(properties).toEqual(['18px', '1.1', '#000000']);

  await page.getByRole('button', { name: 'Advanced' }).click();
  await page.getByRole('button', { name: /Engine & security/ }).click();
  const options = page.getByPlaceholder('contrast=5');
  await options.fill('load-scripts=yes');
  const apply = page.getByRole('button', { name: 'Apply options' });
  await expect(apply).toBeDisabled();
  await options.fill('brightness=5');
  await apply.click();
  await expect
    .poll(() =>
      page.evaluate(() => commands.filter((c) => c.name === 'configure').at(-1).args.options.custom),
    )
    .toBe('brightness=5');
});

test('reopening local files offers resume and history can be cleared', async ({ page }) => {
  await page.evaluate(() =>
    localStorage.setItem('openplayer.history', JSON.stringify([{ path: 'A.mp4', position: 45 }])),
  );
  await page.reload();
  await expect(page.locator('.video')).toBeVisible();
  await page.keyboard.press('Control+o');
  await page.getByRole('button', { name: 'Resume at 00:45' }).click();
  expect(await page.evaluate(() => state.playback.position)).toBe(45);
  await page.keyboard.press('Control+r');
  await page.getByRole('button', { name: 'Clear history' }).click();
  await expect(page.getByText('No recent files')).toBeVisible();
  expect(await page.evaluate(() => localStorage.getItem('openplayer.history'))).toBe('[]');
});

test('desktop has transport speed and no floating rail', async ({ page }) => {
  await expect(page.locator('.rail')).toHaveCount(0);
  await page.getByRole('button', { name: 'Playback speed' }).click();
  await page.getByRole('menuitem', { name: '1.25×' }).click();
  expect(await page.evaluate(() => commands.at(-1).args.control)).toEqual({ type: 'speed', value: 1.25 });
});

test.describe('hybrid input', () => {
  test.use({ hasTouch: true, viewport: { width: 640, height: 480 } });
  test('touch can lock and unlock, mouse removes the rail, pen restores it', async ({ page }) => {
    await page.touchscreen.tap(350, 210);
    const lock = page.getByRole('button', { name: /^Lock/ });
    await expect(lock).toHaveCSS('opacity', '1');
    expect((await lock.boundingBox()).height).toBeGreaterThanOrEqual(44);
    await lock.tap();
    await page.getByRole('button', { name: /Unlock/ }).tap();
    await expect(lock).toBeVisible();
    const play = await page.locator('.center').boundingBox();
    const audio = await page.locator('.right').boundingBox();
    expect(play.x + play.width).toBeLessThanOrEqual(audio.x);
    await page.mouse.move(450, 260);
    await expect(lock).toHaveCount(0);
    await page.locator('.surface').dispatchEvent('pointermove', { pointerType: 'pen' });
    await expect(lock).toHaveCount(0);
    const session = await page.context().newCDPSession(page);
    await session.send('Input.dispatchMouseEvent', {
      type: 'mouseMoved',
      pointerType: 'pen',
      x: 300,
      y: 200,
    });
    await expect(lock).toBeVisible();
  });
});

test('stationary control hover, lost WebView focus and snapshot churn still expire', async ({ page }) => {
  await page.evaluate(() => {
    Object.defineProperty(document, 'hasFocus', { value: () => false });
    setInterval(() => {
      state.playback.position += 0.1;
      document.querySelector('main').dispatchEvent(
        new PointerEvent('pointermove', {
          pointerType: 'mouse',
          bubbles: true,
          screenX: Math.random() * 200,
        }),
      );
    }, 70);
  });
  const play = page.locator('.play');
  await play.hover();
  await expect(page.locator('.hud')).toBeHidden({ timeout: 3200 });
  await expect(page.locator('.surface')).toHaveCSS('cursor', 'none');
  await page.keyboard.press('f');
  await expect(page.locator('.hud')).toBeVisible();
  await expect(page.locator('.windows')).toHaveCount(0);
  await expect(page.locator('.hud')).toBeHidden({ timeout: 3400 });
  await page.mouse.move(350, 266);
  await expect(page.locator('.surface')).not.toHaveCSS('cursor', 'none');
});

test('menus, pauses and active timeline drag hold HUD until released', async ({ page }) => {
  await page.clock.install();
  await page.keyboard.press('Control+,');
  await page.clock.fastForward(3000);
  await expect(page.locator('.hud')).toBeVisible();
  await page.keyboard.press('Escape');
  await page.getByLabel('Seek', { exact: true }).hover();
  await page.mouse.down();
  await page.clock.fastForward(3000);
  await expect(page.locator('.hud')).toBeVisible();
  await page.mouse.up();
  await page.clock.fastForward(2600);
  await expect(page.locator('.hud')).toBeHidden();
  await page.keyboard.press('k');
  await expect.poll(() => page.evaluate(() => state.playback.paused)).toBe(true);
  await page.clock.fastForward(4000);
  await expect(page.locator('.hud')).toBeVisible();
});
test('hover on tracks and context submenus previews choices without applying them', async ({ page }) => {
  await page.getByRole('button', { name: 'Audio track' }).hover();
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(page.getByRole('menu', { name: 'Audio' })).toBeVisible();
  await page.mouse.move(470, 300);
  await expect(page.getByRole('menu')).toHaveCount(0);
  await page.mouse.click(260, 200, { button: 'right' });
  await page.getByRole('menuitem', { name: 'Playback speed' }).hover();
  const option = page.getByRole('menuitem', { name: '1.25×' });
  await expect(option).toBeVisible();
  await option.hover();
  expect(await page.evaluate(() => commands.filter((c) => c.name === 'control'))).toEqual([]);
  await option.click();
  await expect(page.getByRole('menu')).toHaveCount(0);
});

test('mode persists, hover navigates, decoder preference is separate from fallback', async ({ page }) => {
  await page.evaluate(() => {
    state.playback.decoder = null;
    state.hardware.graphics = [
      { name: 'UHD', integrated: true, software: false },
      { name: 'RTX', integrated: false, software: false },
      { name: 'Basic', software: true },
    ];
  });
  await page.keyboard.press('Control+,');
  await expect(page.locator('.category', { hasText: 'Diagnostics' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Advanced' }).click();
  for (const name of ['Integrated', 'Dedicated', 'Software'])
    await expect(page.locator('.adapter span', { hasText: name })).toBeVisible();
  await page.locator('.category', { hasText: 'Video output' }).hover();
  await expect(page.getByRole('combobox', { name: 'Decoder', exact: true })).toHaveValue('auto-safe');
  await page.getByRole('combobox', { name: 'Decoder', exact: true }).selectOption('sw');
  await page.reload();
  await expect(page.locator('.video')).toBeVisible();
  await page.keyboard.press('Control+,');
  await expect(page.getByRole('button', { name: 'Advanced' })).toHaveAttribute('aria-pressed', 'true');
  await page.locator('.category', { hasText: 'Video output' }).click();
  await expect(page.getByRole('combobox', { name: 'Decoder', exact: true })).toHaveValue('sw');
  await expect.poll(() => page.evaluate(() => state.requestedDecoder)).toBe('sw');
  await page.keyboard.press('Escape');
  await expect(page.locator('.decoder')).toHaveText('HW+');
  await page.evaluate(() => (state.playback.decoder = null));
  await expect(page.locator('.decoder')).toHaveText('SW');
  await page.evaluate(() => (state.playback.decoderKnown = false));
  await expect(page.locator('.decoder')).toHaveText('…');
});

test('settings adapt to small and large desktops without covering seek', async ({ page }) => {
  await page.keyboard.press('Control+,');
  await page.getByRole('button', { name: 'Advanced' }).click();
  for (const [width, height] of [
    [640, 480],
    [960, 540],
    [1600, 900],
  ]) {
    await page.setViewportSize({ width, height });
    for (const item of await page.locator('.category').all()) {
      await item.click();
      const section = page.locator('.settings-layout section');
      expect(await section.evaluate((n) => n.scrollWidth <= n.clientWidth + 1)).toBe(true);
      const drawer = await page.locator('.drawer').boundingBox();
      expect(drawer.y + drawer.height).toBeLessThan((await page.locator('.timeline').boundingBox()).y);
    }
  }
});

test('diagnostics are opt-in, deduplicate warnings, clear and outlive the HUD', async ({ page }) => {
  expect(await page.evaluate(() => commands.some((c) => c.name === 'diagnostics'))).toBe(false);
  await page.keyboard.press('i');
  await expect(page.locator('.stats')).toContainText('gpu-next');
  await expect(page.locator('.hud')).toBeHidden({ timeout: 3200 });
  await expect(page.locator('.stats')).toBeVisible();
  await page.keyboard.press('i');
  await page.keyboard.press('Control+,');
  await page.getByRole('button', { name: 'Advanced' }).click();
  await page.locator('.category', { hasText: 'Diagnostics' }).click();
  await page.evaluate(() => {
    state.playback.warnings = ['Same warning', 'Same warning', 'https://example.net/secret'];
  });
  await expect(page.locator('.log')).toContainText('Same warning ×2');
  await expect(page.locator('.log')).not.toContainText('secret');
  await page.getByRole('button', { name: 'Clear log' }).click();
  await expect(page.locator('.log')).toContainText('No events yet');
});

test('idle delay, keyboard focus, popup dismissal and next file rearm', async ({ page }) => {
  await page.evaluate(() => localStorage.setItem('openplayer.preferences.v2', JSON.stringify({ hide: 1 })));
  await page.reload();
  await page.locator('.play').focus();
  await expect(page.locator('.hud')).toBeHidden({ timeout: 1800 });
  await page.mouse.click(350, 300, { button: 'right' });
  await expect(page.getByRole('menu')).toBeVisible();
  await page.waitForTimeout(1200);
  await expect(page.locator('.hud')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('.hud')).toBeHidden({ timeout: 1800 });
  await page.evaluate(() => state.playback.generation++);
  await expect(page.locator('.hud')).toBeVisible();
  await expect(page.locator('.hud')).toBeHidden({ timeout: 1800 });
});

test('the first mouse movement wakes a player started from the keyboard', async ({ page }) => {
  await expect(page.locator('.hud')).toBeHidden({ timeout: 3300 });
  await page.mouse.move(600, 310);
  await expect(page.locator('.hud')).toBeVisible();
  await page.keyboard.press('k');
  await expect.poll(() => page.evaluate(() => state.playback.paused)).toBe(true);
  await page.waitForTimeout(2300);
  await expect(page.locator('.hud')).toBeVisible();
});

test('display-scoped controls survive reload and identical names never select an override', async ({
  page,
}) => {
  const setup = () =>
    page.evaluate(() => {
      state.display = {
        name: 'Same screen',
        key: 'a'.repeat(64),
        width: 2560,
        height: 1600,
        refreshHz: 165.04,
        hdrActive: false,
      };
      state.plan = { reason: 'Fast display.', colorReason: 'Using SDR.' };
    });
  await setup();
  await page.keyboard.press('Control+,');
  await page.locator('.category', { hasText: 'Video' }).click();
  await expect(page.locator('.optimization')).toContainText('165.04 Hz');
  await expect(page.locator('.optimization')).toContainText('Hardware accelerated');
  await page.getByRole('button', { name: 'Advanced' }).click();
  await page.locator('.category', { hasText: 'Video output' }).click();
  const scope = page.getByRole('checkbox', { name: 'Use separate settings for this display' });
  const decoder = page.getByRole('combobox', { name: 'Decoder', exact: true });
  await scope.check();
  await decoder.selectOption('sw');
  await page.getByRole('combobox', { name: 'Tone mapping' }).selectOption('bt.2390');
  await page.getByLabel('HDR peak (nits)').fill('600');
  await page.getByLabel('HDR peak (nits)').press('Enter');
  await page.getByRole('combobox', { name: 'Color output' }).selectOption('sdr');
  await expect
    .poll(() =>
      page.evaluate(
        () => commands.filter((c) => c.name === 'configure').at(-1).args.tuning.overrides['a'.repeat(64)],
      ),
    )
    .toEqual({ decoder: 'sw', output: 'sdr', tone: 'bt.2390', peak: 600 });
  await page.reload();
  await setup();
  await page.keyboard.press('Control+,');
  await page.locator('.category', { hasText: 'Video output' }).click();
  await expect(decoder).toHaveValue('sw');
  await page.evaluate(() => (state.display.key = 'b'.repeat(64)));
  await expect(decoder).toHaveValue('auto-safe');
  await page.evaluate(() => (state.display.key = null));
  await expect(scope).toBeDisabled();
  await page.evaluate(() => (state.display.key = 'a'.repeat(64)));
  await expect(decoder).toHaveValue('sw');
  await page.getByRole('button', { name: 'Restore automatic settings' }).click();
  await expect(decoder).toHaveValue('auto-safe');
  await expect(page.getByLabel('HDR peak (nits)')).toHaveValue('');
  await expect(page.getByRole('combobox', { name: 'Tone mapping' })).toHaveValue('auto');
  await scope.uncheck();
  await expect
    .poll(() =>
      page.evaluate(() => commands.filter((c) => c.name === 'configure').at(-1).args.tuning.overrides),
    )
    .toEqual({});
});

test('hardware details, rescan, rollback retry and private diagnostics', async ({ page }) => {
  await page.evaluate(() => {
    state.display = {
      name: 'Private monitor',
      width: 3840,
      height: 2160,
      key: 'f'.repeat(64),
      refresh: [144000, 1000],
      refreshHz: 144,
      hdrActive: true,
      whiteNits: 190,
    };
    state.connectedDisplays = [state.display];
    state.activeIndex = 0;
    state.hardware.graphics = [
      {
        name: 'Private GPU',
        driver: '1.2.3.4',
        featureLevel: '11.0',
        decode: [{ profile: 'HEVC Main 10', format: 'P010', sizes: [[1920, 1080]] }],
      },
    ];
    state.profileError = 'Restored previous settings.';
    Object.defineProperty(navigator, 'clipboard', {
      value: {
        writeText: async (t) => {
          window.copied = t;
        },
      },
    });
  });
  await page.keyboard.press('Control+,');
  await page.getByRole('button', { name: 'Advanced' }).click();
  await page.getByRole('button', { name: 'Rescan hardware' }).click();
  await page.getByText('Display and color details').click();
  await expect(page.getByText('190 nits').first()).toBeVisible();
  await page.getByText('Adapter and decode capabilities').click();
  await expect(page.getByText('HEVC Main 10 · P010')).toBeVisible();
  await page.locator('.category', { hasText: 'Video output' }).click();
  await page.getByRole('button', { name: 'Retry configuration' }).click();
  await page.locator('.category', { hasText: 'Diagnostics' }).click();
  await page.getByRole('button', { name: 'Copy diagnostics' }).click();
  const text = await page.evaluate(() => window.copied);
  expect(text).toContain('Swap chain · Unknown');
  expect(text).not.toMatch(/Private|Video\.mp4|ffffffff|1\.2\.3\.4/);
  expect(await page.evaluate(() => commands.map((c) => c.name))).toEqual(
    expect.arrayContaining(['rescan_hardware', 'retry_profile']),
  );
});

test('enhancement presets, hold bypass, custom constraints and file scope', async ({ page }) => {
  const last = () => page.evaluate(() => commands.filter((c) => c.name === 'set_effects').at(-1)?.args);
  await page.keyboard.press('Control+o');
  await expect.poll(() => page.evaluate(() => state.playback.generation)).toBe(2);
  await page.getByRole('button', { name: 'Video & shader profile' }).click();
  const drawer = page.locator('.enhance');
  await drawer.getByText('Anime', { exact: true }).click();
  await expect.poll(async () => (await last())?.effects.upscale).toBe('small');
  await page.keyboard.down('b');
  await expect.poll(async () => (await last())?.bypass).toBe(true);
  await page.keyboard.up('b');
  await expect.poll(async () => (await last())?.bypass).toBe(false);
  await drawer.getByLabel('Only for this file').check();
  await drawer.getByText('Balanced', { exact: true }).click();
  await expect.poll(async () => (await last())?.effects.upscale).toBe('fastB');
  await drawer.getByText('Advanced', { exact: true }).click();
  await drawer.getByLabel('Chroma').selectOption('krig');
  await expect(drawer.locator('option[value=fsrcnn]')).toBeEnabled();
  await expect(drawer.getByLabel('Anime4K soft restoration')).toBeDisabled();
  await drawer.getByLabel('Only for this file').uncheck();
  await expect.poll(async () => (await last())?.effects.upscale).toBe('small');
  await drawer.getByLabel('Enable enhancements').uncheck();
  await expect.poll(async () => (await last())?.effects.upscale).toBe('off');
  await expect(page.locator('.timeline')).toBeVisible();
});
test('named profiles, reset and recovery from a malformed preference', async ({ page }) => {
  await page.evaluate(() =>
    localStorage.setItem(
      'openplayer.enhancements.v1',
      JSON.stringify({ global: { preset: 'Anime', effects: { upscale: 'bogus' } } }),
    ),
  );
  await page.reload();
  await expect(page.locator('.video')).toBeVisible();
  await page.keyboard.press('e');
  const panel = page.locator('.enhance');
  await expect(panel.getByLabel('Enable enhancements')).not.toBeChecked();
  await panel.getByText('Cinema', { exact: true }).click();
  await panel.locator('summary').click();
  const name = panel.getByLabel('Profile name');
  const select = panel.getByLabel('Saved profile', { exact: true });
  await name.fill('Film');
  await panel.getByText('Save current').click();
  await select.selectOption('0');
  await name.fill('Copy');
  await panel.getByRole('button', { name: 'Duplicate' }).click();
  await select.selectOption('1');
  await name.fill('Second');
  await panel.getByRole('button', { name: 'Rename' }).click();
  await expect(select.locator('option')).toHaveText(['Current settings', 'Film', 'Second']);
  await select.selectOption('0');
  await panel.getByText('Delete').click();
  await panel.getByText('Reset all').click();
  await panel.getByText('Erase all profiles and overrides').click();
  await expect(select.locator('option')).toHaveCount(1);
  await expect(panel.getByLabel('Enable enhancements')).not.toBeChecked();
});
test('split comparison centers, moves and dismisses on resume', async ({ page }) => {
  await page.evaluate(() => {
    const invoke = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = async (name, args) => {
      if (name === 'set_effects') state.enhancement = { status: 'Configured', effective: args.effects };
      if (name === 'compare_frame') return new Uint8Array([1, 0, 0, 0, 0, 0]).buffer;
      return invoke(name, args);
    };
    state.playback.paused = true;
  });
  await page.keyboard.press('e');
  await page.getByText('Cinema', { exact: true }).click();
  await page.getByText('Compare paused frame').click();
  const split = page.getByLabel('Comparison divider');
  await expect(split).toHaveValue('50');
  await split.press('ArrowRight');
  await expect(split).toHaveValue('51');
  await page.getByLabel('Center divider').click();
  await expect(split).toHaveValue('50');
  await page.evaluate(() => (state.playback.paused = false));
  await expect(split).toHaveCount(0);
});
test('interrupted activation starts in Original until explicit recovery', async ({ page }) => {
  await page.keyboard.press('e');
  await page.locator('.enhance').getByText('Anime', { exact: true }).click();
  await page.addInitScript(() => localStorage.setItem('openplayer.enhancements.v1.applying', 'true'));
  await page.reload();
  await expect(page.locator('.video')).toBeVisible();
  await page.keyboard.press('e');
  const panel = page.locator('.enhance');
  await expect(panel.getByText('Safe start')).toBeVisible();
  const mode = () =>
    page.evaluate(() => commands.filter((c) => c.name === 'set_effects').at(-1)?.args.effects.upscale);
  await expect.poll(mode).toBe('off');
  await panel.getByLabel('Enable enhancements').check();
  await expect.poll(mode).toBe('small');
  await page.setViewportSize({ width: 640, height: 480 });
  await panel.getByText('Advanced', { exact: true }).click();
  expect(await panel.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
  const rect = await page.locator('.drawer').boundingBox();
  const timeline = await page.locator('.timeline').boundingBox();
  expect(rect.y + rect.height).toBeLessThanOrEqual(timeline.y);
});

test('processors suspend duplicate enlargement and preserve profiles through bypass', async ({ page }) => {
  const last = () => page.evaluate(() => commands.filter((c) => c.name === 'set_effects').at(-1)?.args);
  await page.keyboard.press('Control+o');
  await expect.poll(() => page.evaluate(() => state.playback.generation)).toBe(2);
  await page.keyboard.press('e');
  const drawer = page.locator('.enhance');
  const scale = drawer.getByLabel('Upscaling', { exact: true });
  const hdr = drawer.getByLabel('RTX Video HDR');
  const motion = drawer.getByLabel('Motion', { exact: true });
  await expect(scale).toHaveValue('off');
  await expect(motion).toHaveValue('off');
  await expect(hdr).not.toBeChecked();
  await drawer.getByText('Anime', { exact: true }).click();
  await scale.selectOption('nvidia');
  await expect.poll(async () => (await last())?.effects.provider).toBe('nvidia');
  expect((await last()).effects.upscale).toBe('off');
  await hdr.check();
  await expect.poll(async () => (await last())?.effects.provider).toBe('nvidiaHdr');
  await hdr.uncheck();
  await expect.poll(async () => (await last())?.effects.provider).toBe('nvidia');
  await expect(motion).toBeDisabled();
  await page.keyboard.down('b');
  await expect.poll(async () => (await last())?.bypass).toBe(true);
  await page.keyboard.up('b');
  await expect.poll(async () => (await last())?.bypass).toBe(false);
  await scale.selectOption('off');
  await expect.poll(async () => (await last())?.effects.upscale).toBe('small');
  await hdr.check();
  await expect.poll(async () => (await last())?.effects.provider).toBe('hdr');
  await expect(drawer.getByText(/PNG divider/)).toHaveCount(0);
  await hdr.uncheck();
  await motion.selectOption('motion');
  await expect.poll(async () => (await last())?.effects.provider).toBe('motion');
  await page.reload();
  await expect(page.locator('.video')).toBeVisible();
  await page.keyboard.press('e');
  await expect(motion).toHaveValue('motion');
  await drawer.getByText('Reset current').click();
  await expect(motion).toHaveValue('off');
  await expect(drawer.getByLabel('Enable enhancements')).not.toBeChecked();
});

test('vendor divider asks for standard scaling and labels the control image', async ({ page }) => {
  await page.evaluate(() => {
    const invoke = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = async (name, args) => {
      if (name === 'set_effects') state.enhancement = { status: 'Unknown', effective: args.effects };
      if (name === 'compare_frame' && args.reference === 'standard')
        return new Uint8Array([1, 0, 0, 0, 0, 0]).buffer;
      return invoke(name, args);
    };
    state.playback.paused = true;
  });
  await page.keyboard.press('e');
  await page.locator('.enhance').getByLabel('Upscaling', { exact: true }).selectOption('intel');
  await page.getByText('Compare with standard scaling').click();
  await expect(page.locator('.wipe span').first()).toHaveText('Standard');
  await page.getByLabel('Close comparison').click();
  await expect(page.locator('.wipe')).toHaveCount(0);
});

test('Smart Enhance stores edits while off, toggles without navigation and resets without losing playback', async ({
  page,
}) => {
  const last = () =>
    page.evaluate(() => commands.filter((c) => c.name === 'set_effects').at(-1)?.args.effects);
  const button = page.locator('.smart-button');
  await expect(button).toHaveAttribute('aria-pressed', 'false');
  await page.keyboard.press('Control+,');
  await page.getByRole('button', { name: 'Advanced' }).click();
  await page.locator('.category', { hasText: 'Video enhancements' }).click();
  const tune = page.locator('.smart-tuning');
  await expect(tune.getByRole('slider')).toHaveCount(12);
  await tune.getByLabel('Sharpening', { exact: true }).fill('53');
  await expect(tune.getByLabel('Enable Smart Enhance')).not.toBeChecked();
  await expect.poll(async () => (await last())?.smart).toBeUndefined();
  await page.keyboard.press('Escape');
  await button.click();
  await expect.poll(async () => (await last())?.smart?.detail).toBe(53);
  await expect(page.locator('.drawer')).toHaveCount(0);
  await button.click();
  await expect.poll(async () => (await last())?.smart).toBeUndefined();
  await page.reload();
  await expect(button).toHaveAttribute('aria-pressed', 'false');
  await button.click();
  await expect.poll(async () => (await last())?.smart?.detail).toBe(53);
  await page.keyboard.press('e');
  await page.getByText('Adjust Smart Enhance').click();
  await expect(tune.getByLabel('Sharpening', { exact: true })).toHaveValue('53');
  await tune.getByLabel('Overall intensity').fill('0');
  await expect.poll(async () => (await last())?.smart).toBeUndefined();
  await tune.getByLabel('Reset Smart Enhance').click();
  await expect.poll(async () => (await last())?.smart?.detail).toBe(38);
  await expect(tune.getByLabel('Overall intensity')).toHaveValue('78');
  expect(
    await page.evaluate(() => commands.some((c) => ['seek', 'toggle_pause', 'open_media'].includes(c.name))),
  ).toBe(false);
});

test('Smart Enhance preserves Cinema, named settings, file overrides and the isolated comparison', async ({
  page,
}) => {
  await page.evaluate(() => {
    const invoke = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = async (name, args) => {
      if (name === 'set_effects') state.enhancement = { status: 'Configured', effective: args.effects };
      if (name === 'compare_frame' && args.reference === 'smart')
        return new Uint8Array([1, 0, 0, 0, 0, 0]).buffer;
      return invoke(name, args);
    };
    state.playback.paused = true;
  });
  const last = () =>
    page.evaluate(() => commands.filter((c) => c.name === 'set_effects').at(-1)?.args.effects);
  await page.keyboard.press('Control+o');
  await expect.poll(() => page.evaluate(() => state.playback.generation)).toBe(2);
  await page.keyboard.press('e');
  const drawer = page.locator('.enhance');
  await drawer.getByText('Cinema', { exact: true }).click();
  await drawer.getByLabel('Smart Enhance', { exact: true }).check();
  await expect.poll(async () => (await last())?.smart?.intensity).toBe(78);
  expect((await last()).scale).toBe('spline36');
  await drawer.getByText('Saved profiles', { exact: true }).click();
  await drawer.getByLabel('Profile name').fill('Smart cinema');
  await drawer.getByText('Save current').click();
  await drawer.getByText('Adjust Smart Enhance').click();
  const tune = page.locator('.smart-tuning');
  await tune.getByLabel('Only for this file').check();
  await tune.getByLabel('Adaptive saturation').fill('19');
  await expect.poll(async () => (await last())?.smart?.saturation).toBe(19);
  await tune.getByLabel('Only for this file').uncheck();
  await expect.poll(async () => (await last())?.smart?.saturation).toBe(32);
  await page.keyboard.press('Escape');
  await page.locator('.smart-button').click();
  await expect.poll(async () => (await last())?.smart).toBeUndefined();
  expect((await last()).scale).toBe('spline36');
  await page.keyboard.press('e');
  await drawer.getByText('Saved profiles', { exact: true }).click();
  await drawer.getByLabel('Saved profile', { exact: true }).selectOption('0');
  await drawer.getByText('Apply', { exact: true }).click();
  await drawer.getByText('Compare Smart Enhance', { exact: true }).click();
  await expect(page.locator('.wipe span')).toHaveText(['Smart off', 'Smart on']);
  await page.getByLabel('Close comparison').click();
  await page.keyboard.down('b');
  await expect
    .poll(() => page.evaluate(() => commands.filter((c) => c.name === 'set_effects').at(-1).args.bypass))
    .toBe(true);
  await page.keyboard.up('b');
  await expect
    .poll(() => page.evaluate(() => commands.filter((c) => c.name === 'set_effects').at(-1).args.bypass))
    .toBe(false);
});

test('Smart Enhance keeps the saved request visible when the renderer declines it', async ({ page }) => {
  await page.setViewportSize({ width: 640, height: 480 });
  await page.evaluate(() => {
    const original = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = async (name, args) => {
      if (name === 'set_effects' && args.effects.smart) {
        state.enhancement = { status: 'Failed', effective: null, reason: 'Renderer unavailable' };
      }
      return original(name, args);
    };
  });
  const smart = page.locator('.smart-button');
  await smart.click();
  await expect(smart).toHaveAccessibleName('Smart Enhance · Renderer unavailable');
  await expect(smart).toHaveAttribute('aria-pressed', 'true');
  const track = await page.getByRole('button', { name: 'Audio track', exact: true }).boundingBox();
  const button = await smart.boundingBox();
  expect(button.x + button.width).toBeLessThanOrEqual(track.x);
  await smart.click();
  await expect(smart).toHaveAccessibleName('Smart Enhance · Off');
});

test('GPU preferences are app-only and do not relabel the active adapter', async ({ page }) => {
  await page.evaluate(() => {
    state.hardware.graphics = [
      { name: 'Intel UHD', vendorId: 32902, deviceId: 1 },
      { name: 'RTX 3060', vendorId: 4318, deviceId: 2 },
      { name: 'Remote', remote: true },
    ];
    state.rendererIndex = 0;
    state.rendererEvidence = 'D3D11 LUID';
  });
  await page.keyboard.press('Control+,');
  await page.getByRole('button', { name: 'Advanced' }).click();
  const gpu = page.getByLabel('Preferred renderer');
  await expect(gpu.locator('option')).toHaveCount(5);
  await gpu.selectOption({ label: 'RTX 3060' });
  await expect(page.getByText(/Saved for next launch/)).toBeVisible();
  expect(await page.evaluate(() => commands.find((c) => c.name === 'set_gpu_preference').args.key)).toBe(
    '4318-2-RTX 3060',
  );
  await expect(page.getByText('Active renderer').locator('..')).toContainText('Intel UHD');
  await page.getByLabel('Workload policy').selectOption('manual');
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem('openplayer.protection')))).toBe('manual');
});

test('Smart stacks with scaling and motion and preserves a custom rate across reload', async ({ page }) => {
  const last = () => page.evaluate(() => commands.filter((c) => c.name === 'set_effects').at(-1)?.args);
  await page.keyboard.press('Control+o');
  await expect.poll(() => page.evaluate(() => state.playback.generation)).toBe(2);
  await page.keyboard.press('e');
  const drawer = page.locator('.enhance');
  await drawer.getByLabel('Smart Enhance', { exact: true }).check();
  const scale = drawer.getByLabel('Upscaling', { exact: true });
  await scale.selectOption('nvidia');
  await expect.poll(async () => (await last())?.effects.provider).toBe('nvidia');
  expect((await last()).effects.smart.intensity).toBe(78);
  await drawer.getByLabel('Smart Enhance', { exact: true }).uncheck();
  await expect.poll(async () => (await last()).effects.smart).toBeUndefined();
  expect((await last()).effects.provider).toBe('nvidia');
  await scale.selectOption('off');
  await drawer.getByLabel('Motion', { exact: true }).selectOption('motion');
  await drawer.getByLabel('Smart Enhance', { exact: true }).check();
  await drawer.getByText('Advanced', { exact: true }).click();
  await drawer.getByText('Frame Generation', { exact: true }).last().click();
  await drawer.getByRole('combobox', { name: 'Provider' }).selectOption('ffmpeg');
  await drawer.getByLabel('Output rate').selectOption('1');
  const fps = drawer.getByLabel('Custom FPS', { exact: true });
  await fps.fill('59.94');
  await fps.blur();
  await expect.poll(async () => (await last())?.processing.custom).toBe(59940);
  expect((await last()).effects.smart.intensity).toBe(78);
  expect((await last()).effects.provider).toBe('motion');
  await page.reload();
  await expect.poll(async () => (await last())?.processing?.custom).toBe(59940);
});

test('comparison ignores stale tickets, saved Motion and uninstalled processors', async ({ page }) => {
  await page.evaluate(() => {
    state.playback.paused = true;
    const invoke = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = async (name, args) => {
      if (name === 'set_effects') {
        state.enhancement = {
          ticket: args.ticket,
          status: 'Configured',
          effective: { ...args.effects, provider: 'off' },
          provider: { status: 'Available' },
        };
      }
      return invoke(name, args);
    };
  });
  await page.keyboard.press('e');
  const drawer = page.locator('.enhance');
  const split = drawer.getByText('Compare paused frame', { exact: true });
  await expect(split).toBeDisabled();
  await drawer.getByText('Cinema', { exact: true }).click();
  await expect(split).toBeEnabled();
  await drawer.getByLabel('Motion', { exact: true }).selectOption('motion');
  await expect.poll(() => page.evaluate(() => state.enhancement?.ticket)).toBeGreaterThan(1);
  await expect(split).toBeEnabled();
  await page.evaluate(() => {
    state.enhancement.ticket = 0;
    state.enhancement.effective.provider = 'hdr';
  });
  await expect(split).toBeDisabled();
  await expect(drawer.getByText(/PNG divider/)).toHaveCount(0);
  await drawer.getByLabel('Enable enhancements').uncheck();
  await expect(split).toBeDisabled();
  await drawer.getByLabel('Enable enhancements').check();
  await expect(split).toBeEnabled();
  await drawer.getByLabel('Motion', { exact: true }).selectOption('off');
  await expect(split).toBeEnabled();
});

test('motion controls follow the engine and survive restart with old profile values', async ({ page }) => {
  const last = () =>
    page.evaluate(() => commands.filter((c) => c.name === 'set_effects').at(-1)?.args.processing);
  await page.keyboard.press('e');
  const drawer = page.locator('.enhance');
  await drawer.getByText('Cinema', { exact: true }).click();
  await drawer.getByLabel('Motion', { exact: true }).selectOption('motion');
  await drawer.getByText('Advanced', { exact: true }).click();
  await drawer.getByText('Frame Generation', { exact: true }).last().click();
  const engine = drawer.getByRole('combobox', { name: 'Provider' });
  await engine.selectOption('mvtools');
  await drawer.getByLabel('Working resolution').selectOption('360');
  await drawer.getByLabel('Adaptive rate').check();
  await drawer.getByLabel(/MVTools half/).check();
  await expect.poll(last).toMatchObject({ height: 360, engine: 'mvtools', quality: true, autoRate: true });
  await engine.selectOption('amf');
  await expect(drawer.getByLabel('Working resolution')).toHaveCount(0);
  await expect(drawer.getByLabel('Scene cut threshold')).toHaveCount(0);
  await expect.poll(last).toMatchObject({ engine: 'amf', multiple: 2, autoRate: false });
  await engine.selectOption('nvof');
  await drawer.getByLabel('CUDA device').selectOption('1');
  await expect.poll(last).toMatchObject({ cudaDevice: 1, engine: 'nvof' });
  await engine.selectOption('rife');
  await drawer.getByLabel('Vulkan compute device').selectOption('2');
  await expect.poll(last).toMatchObject({ device: 2, height: 360, engine: 'rife' });
  await drawer.getByLabel(/GPU Motion/).check();
  await expect(engine).toHaveCount(0);
  await expect.poll(last).toMatchObject({ displayMotion: true });
  await drawer.getByLabel(/GPU Motion/).uncheck();
  await page.reload();
  await expect.poll(last).toMatchObject({ displayMotion: false, device: 2, height: 360, engine: 'rife' });
});

test('automatic HD playback maps simple choices to the same advanced controls', async ({ page }) => {
  await page.keyboard.press('Control+,');
  await page.locator('.category', { hasText: 'Video' }).click();
  const pick = (name) => page.getByRole('combobox', { name, exact: true });
  await pick('Video enhancement').selectOption('Smart Enhance');
  await pick('Upscaling').selectOption('High Quality');
  await pick('Motion').selectOption('Custom FPS');
  const last = () => page.evaluate(() => commands.filter((c) => c.name === 'set_effects').at(-1)?.args);
  await expect.poll(last).toMatchObject({
    effects: { provider: 'motion', smart: { intensity: 78 }, scale: 'lanczos' },
    processing: { managed: true, multiple: 1, custom: 60000, engine: 'auto' },
  });
  await page.getByRole('button', { name: 'Advanced', exact: true }).click();
  await page.locator('.category', { hasText: 'Video enhancements' }).click();
  await page.getByText('Frame Generation', { exact: true }).click();
  await expect(pick('Output rate')).toHaveValue('1');
  await pick('Output rate').selectOption('2');
  await expect.poll(last).toMatchObject({ processing: { managed: false, multiple: 2 } });
});

test('hardware cache follows display and driver, separate Intel HDR and NVIDIA evidence', async ({
  page,
}) => {
  await page.evaluate(() => {
    state.revision = 7;
    state.display = {
      name: 'Panel',
      adapter: 'Intel integrated',
      hdrUser: true,
      hdrActive: false,
      hdrSupported: true,
      width: 2560,
      height: 1600,
    };
    state.hardware.graphics = [{ name: 'NVIDIA renderer', vendorId: 4318, driver: 'old' }];
    state.rendererIndex = 0;
    state.playback.paused = true;
  });
  await page.keyboard.press('Control+,');
  await page.locator('.category', { hasText: 'Video' }).click();
  await page.getByRole('button', { name: 'Optimize for my PC' }).click();
  await expect(page.getByText(/CPU test ·/)).toBeVisible();
  await page.getByText(/HDR evidence ·/).click();
  await expect(page.getByText(/Windows HDR is enabled but inactive/)).toBeVisible();
  await expect(page.getByText('Intel integrated', { exact: true })).toBeVisible();
  await expect(page.getByText('NVIDIA renderer', { exact: true })).toBeVisible();
  await page.evaluate(() => {
    state.revision++;
    state.hardware.graphics[0].driver = 'new';
  });
  await expect(page.getByText(/CPU test ·/)).toHaveCount(0);
});

test('managed install requires an explicit click and experimental processing is isolated', async ({
  page,
}) => {
  await page.keyboard.press('Control+,');
  await page.locator('.category', { hasText: 'Video' }).click();
  await expect(page.getByText(/DLSS 5/)).toHaveCount(0);
  await page.getByRole('combobox', { name: 'Video enhancement' }).selectOption('Smart Enhance');
  await page.getByText('Manage optional components').click();
  await expect(page.getByRole('button', { name: 'Install', exact: true })).toBeVisible();
  expect(await page.evaluate(() => commands.some((c) => c.args?.action === 'install'))).toBe(false);
  await page.getByRole('button', { name: 'Install', exact: true }).click();
  await expect(page.getByText(/Restart OpenPlayer/)).toBeVisible();
  await page.getByRole('button', { name: 'Advanced', exact: true }).click();
  await page.locator('.category', { hasText: 'Experimental' }).click();
  const toggle = page.getByRole('checkbox', { name: /DLSS 5 full/ });
  await expect(toggle).toBeDisabled();
  await page.getByLabel('Enable experimental processing').check();
  await toggle.click();
  const last = () =>
    page.evaluate(() => !!commands.filter((c) => c.name === 'set_effects').at(-1)?.args.effects.smart);
  await expect.poll(last).toBe(false);
  await toggle.click();
  await expect.poll(last).toBe(true);
  expect(await page.evaluate(() => commands.some((c) => c.name === 'render_external'))).toBe(false);
});

async function videoAdvice(page) {
  await page.evaluate(() => {
    state.revision = 9;
    state.hardware.graphics = [
      { name: 'Intel display', vendorId: 0x8086, integrated: true },
      { name: 'RTX renderer', vendorId: 0x10de, dedicatedMib: 6144 },
    ];
    state.display = {
      name: 'Panel',
      key: 'panel',
      adapterIndex: 0,
      hdrSupported: false,
      hdrActive: false,
      width: 1920,
      height: 1080,
      refreshHz: 60,
    };
    state.rendererIndex = 1;
    state.scan = { battery: false, stale: false, budgets: [null, [5000, 600]] };
    Object.assign(state.playback.details, {
      fps: 24,
      width: 1280,
      height: 720,
      transfer: 'bt.1886',
      primaries: 'bt.709',
    });
    state.analysis = {
      fit: [1920, 1080],
      ratios: [1.5, 1.5],
      crop: [1280, 720],
      format: 'yuv420p',
      samples: 0,
      cuts: 0,
      bitrate: 700000,
    };
    const invoke = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = async (name, args) => {
      if (name === 'snapshot') window.analysisEnabled = args.analyze;
      if (name === 'compare_frame') {
        window.compared = args;
        return new Uint8Array([1, 0, 0, 0, 0, 0]).buffer;
      }
      return invoke(name, args);
    };
  });
  await page.keyboard.press('Control+,');
  await page.locator('.category', { hasText: 'Video' }).click();
  const panel = page.locator('.recommendation');
  await expect(panel).toContainText('RTX renderer');
  return panel;
}
const latestEffects = (page) =>
  page.evaluate(() => commands.filter((c) => c.name === 'set_effects').at(-1)?.args);
async function sampled(page) {
  await page.evaluate(() => {
    state.analysis.samples = 4;
    state.analysis.metrics = {
      flat: 0.74,
      edges: 0.025,
      texture: 0.04,
      sharp: 5.8,
      block: 0.01,
      steps: 0.009,
      halos: 0,
      dark: 0.1,
      black: 0.01,
      white: 0,
      variation: 3,
    };
  });
}
test('metadata, uncertain animation, preview and restore remain local and scoped to the open file', async ({
  page,
}) => {
  const panel = await videoAdvice(page);
  await expect(panel.getByLabel('Auto Enhance')).toHaveValue('Recommend');
  await expect(panel).toContainText('Preliminary');
  await expect(panel).toContainText('Spline36');
  await sampled(page);
  await expect(panel).toContainText('Possible animation');
  await expect(panel).toContainText('Anime4K');
  await expect(panel).toContainText('Deband');
  await panel.getByText('Preview', { exact: true }).click();
  await expect
    .poll(() => latestEffects(page))
    .toMatchObject({ effects: { upscale: 'small' }, processing: { displayMotion: false } });
  await panel.getByText('Restore previous configuration').click();
  await expect.poll(() => latestEffects(page)).toMatchObject({ effects: { upscale: 'off', deband: 0 } });
  await panel.getByLabel('Recommended configuration').selectOption('Natural');
  await panel.getByText('Apply', { exact: true }).click();
  await expect.poll(() => latestEffects(page)).toMatchObject({ effects: { upscale: 'off', deband: 12 } });
  await page.evaluate(() => {
    state.playback.generation++;
    state.analysis.samples = 0;
    state.analysis.metrics = null;
  });
  await expect(panel).toContainText('Preliminary');
  await expect(panel.getByText('Restore previous configuration')).toHaveCount(0);
  await expect
    .poll(() => latestEffects(page))
    .toMatchObject({ generation: 2, effects: { scale: 'off', deband: 0 } });
  await panel.getByLabel('Auto Enhance').selectOption('Disabled');
  await expect.poll(() => page.evaluate(() => window.analysisEnabled)).toBe(false);
  expect(
    await page.evaluate(() =>
      commands.some(
        (c) =>
          /folder|import_files|scan_media/.test(c.name) ||
          c.args?.effects?.provider === 'motion' ||
          c.args?.processing?.displayMotion,
      ),
    ),
  ).toBe(false);
  expect(await page.evaluate(() => localStorage.getItem('openplayer.enhancements.v1'))).toBeNull();
});
test('Automatic waits for samples, rolls back once and respects manual preferences', async ({ page }) => {
  const panel = await videoAdvice(page);
  await panel.getByLabel('Auto Enhance').selectOption('Automatic');
  await expect.poll(() => latestEffects(page)).toMatchObject({ effects: { scale: 'off' } });
  await sampled(page);
  await expect.poll(() => latestEffects(page)).toMatchObject({ effects: { upscale: 'small' } });
  await page.evaluate(() => {
    state.enhancement = { status: 'Failed', reason: 'Rejected', effective: null };
  });
  await expect.poll(() => latestEffects(page)).toMatchObject({ effects: { upscale: 'off', scale: 'off' } });
  await page.evaluate(() => {
    state.enhancement = undefined;
    state.analysis.samples = 5;
  });
  await expect(panel).toContainText('Processing issue');
  await page.getByRole('combobox', { name: 'Video enhancement', exact: true }).selectOption('Smart Enhance');
  await page.evaluate(() => state.playback.generation++);
  await expect(panel).toContainText('Saved manual');
  await expect
    .poll(() => latestEffects(page))
    .toMatchObject({ generation: 2, effects: { smart: { intensity: 78 }, upscale: 'off' } });
  expect(
    await page.evaluate(() =>
      commands.some((c) => c.args?.effects?.provider === 'motion' || c.args?.processing?.displayMotion),
    ),
  ).toBe(false);
});
test('fitted window, high sharpness, live action, memory, battery, HDR streaming and HDR source stay distinct', async ({
  page,
}) => {
  const panel = await videoAdvice(page);
  await sampled(page);
  await expect(panel).toContainText('Display and renderer differ');
  await page.evaluate(() => {
    Object.assign(state.analysis, { fit: [1280, 720], ratios: [1, 1] });
    Object.assign(state.analysis.metrics, { sharp: 19, flat: 0.3, steps: 0 });
  });
  await expect(panel).toContainText('Possible live action');
  await expect(panel).toContainText('Already sharp');
  await expect(panel.getByLabel('Recommended configuration')).toHaveValue('Original');
  await page.evaluate(() => {
    state.fullscreen = true;
    Object.assign(state.analysis, { fit: [1920, 1080], ratios: [1.5, 1.5] });
    state.scan.battery = true;
  });
  await expect(panel.getByLabel('Recommended configuration')).toHaveValue('Performance');
  await page.evaluate(() => {
    state.scan.budgets[1] = [1000, 970];
  });
  await expect(panel).toContainText('Low GPU memory');
  await page.evaluate(() => {
    state.playback.details.transfer = 'pq';
  });
  await expect(panel).toContainText('Preserve HDR');
  await page.getByText(/HDR evidence ·/).click();
  await page.getByLabel('Confirm Windows HDR streaming').selectOption('Supported and enabled');
  await expect(page.getByText(/OpenPlayer maps HDR movies to SDR/)).toBeVisible();
  await page.evaluate(() => {
    state.display.key = 'monitor';
    state.revision++;
  });
  await expect(page.getByLabel('Confirm Windows HDR streaming')).toHaveValue('Unknown');
});
test('paused recommendation compares the active generation only', async ({ page }) => {
  const panel = await videoAdvice(page);
  await sampled(page);
  await expect(panel).toContainText('Anime4K');
  await panel.getByText('Preview', { exact: true }).click();
  await expect.poll(() => latestEffects(page)).toMatchObject({ effects: { upscale: 'small' } });
  await page.evaluate(() => {
    state.playback.paused = true;
    const request = commands.filter((c) => c.name === 'set_effects').at(-1).args;
    state.enhancement = { ticket: request.ticket, status: 'Active', effective: request.effects };
  });
  await panel.getByText('Compare', { exact: true }).click();
  await expect
    .poll(() => page.evaluate(() => window.compared))
    .toMatchObject({ reference: 'original', generation: 1 });
});
test('Performance and calibration never silently shrink HD motion', async ({ page }) => {
  await videoAdvice(page);
  const pick = (name) => page.getByRole('combobox', { name, exact: true });
  await pick('Quality preset').selectOption('Performance');
  await pick('Motion').selectOption('Smooth');
  await expect
    .poll(() => latestEffects(page))
    .toMatchObject({ effects: { provider: 'motion' }, processing: { height: 0, spatial: 'preserve' } });
  await expect(page.locator('.recommendation').getByText('Apply', { exact: true })).toBeDisabled();
  await pick('Motion quality').selectOption('smooth');
  await expect
    .poll(() => latestEffects(page))
    .toMatchObject({ processing: { height: 0, spatial: 'smooth' } });
  await pick('Motion').selectOption('Off');
  await expect.poll(async () => (await latestEffects(page)).effects.provider).not.toBe('motion');
});

test('volume coalesces wheel and keys across slow writes and stale in-flight snapshots', async ({ page }) => {
  const slider = page.locator('.volume input');
  await page.evaluate(() => {
    state.playback.volume = 50;
    state.playback.paused = true;
    const invoke = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = async (name, args) => {
      if (name === 'set_volume' && args.volume === 55)
        await new Promise((resolve) => (window.first = resolve));
      if (name === 'snapshot' && window.hold) {
        window.hold = false;
        const stale = await invoke(name, args);
        await new Promise((resolve) => (window.release = resolve));
        return stale;
      }
      return invoke(name, args);
    };
  });
  await expect(slider).toHaveValue('50');
  await page.keyboard.press('ArrowUp');
  await page.mouse.move(450, 300);
  await page.mouse.wheel(0, -100);
  await expect(slider).toHaveValue('60');
  for (let v = 65; v <= 80; v += 5) {
    await page.keyboard.press('ArrowUp');
    await expect(slider).toHaveValue(String(v));
  }
  await page.evaluate(() => (window.hold = true));
  await page.waitForFunction(() => !!window.release);
  await page.evaluate(() => window.first());
  await page.waitForFunction(() => state.playback.volume === 80);
  await page.evaluate(() => window.release());
  await page.waitForTimeout(110);
  await expect(slider).toHaveValue('80');
  expect(
    await page.evaluate(() => commands.filter((c) => c.name === 'set_volume').map((c) => c.args.volume)),
  ).toEqual([55, 80]);
  await page.keyboard.press('m');
  await expect.poll(() => page.evaluate(() => state.playback.muted)).toBe(true);
  await page.keyboard.press('m');
  await expect.poll(() => page.evaluate(() => state.playback.muted)).toBe(false);
  await expect(slider).toHaveValue('80');
  await page.evaluate(() => (state.playback.volume = 37));
  await expect(slider).toHaveValue('37');
});
test('continuous volume dragging, backend clamp and failure reconcile', async ({ page }) => {
  await page.evaluate(() => {
    state.playback.paused = true;
    const invoke = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = async (n, a) => {
      if (n === 'set_volume') {
        if (window.rejectVolume) throw Error('Write rejected');
        await new Promise((r) => setTimeout(r, 90));
        a.volume = Math.min(a.volume, 70);
      }
      return invoke(n, a);
    };
  });
  const slider = page.locator('.volume input');
  await page.locator('.volume').hover();
  await slider.hover();
  const box = await slider.boundingBox();
  await page.mouse.move(box.x + 3, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width - 2, box.y + box.height / 2, { steps: 22 });
  await page.mouse.up();
  await expect(slider).toHaveValue('70');
  await page.evaluate(() => (window.rejectVolume = true));
  await page.mouse.click(box.x + 4, box.y + box.height / 2);
  await expect(page.getByText(/Write rejected/)).toBeVisible();
  await expect(slider).toHaveValue('70');
});
test('rapid paused seeks hold through buffering and discard obsolete media', async ({ page }) => {
  const slider = page.getByLabel('Seek', { exact: true });
  await page.evaluate(() => {
    state.playback.paused = true;
    const invoke = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = async (n, a) => {
      if (n === 'seek') {
        state.playback.seekPending = true;
        state.playback.details.buffering = true;
        window.goal = a.position;
        return true;
      }
      return invoke(n, a);
    };
  });
  await page.keyboard.press('l');
  await page.keyboard.press('l');
  await expect(slider).toHaveValue('1020');
  await page.waitForTimeout(580);
  await expect(slider).toHaveValue('1020');
  await page.evaluate(() => {
    state.playback.seekPending = false;
    state.playback.details.buffering = false;
    state.playback.position = 1019.8;
  });
  await expect(slider).toHaveValue('1019.8');
  await page.keyboard.press('j');
  await expect(slider).toHaveValue('1009.8');
  await page.evaluate(() => {
    state.playback.generation++;
    state.playback.position = 4;
    state.playback.fileName = 'Replacement.mkv';
  });
  await expect(slider).toHaveValue('4');
});
test('progress is monotonic with forward snapshots, speed changes and pause', async ({ page }) => {
  await page.mouse.move(540, 300);
  await page.evaluate(() => {
    window.timer = setInterval(() => {
      state.playback.position += state.playback.details.speed * 0.05;
    }, 50);
  });
  await page.keyboard.press(']');
  await page.keyboard.press(']');
  await expect.poll(() => page.evaluate(() => state.playback.details.speed)).toBe(1.2);
  const values = await page.evaluate(async () => {
    const result = [];
    for (let i = 0; i < 20; i++) {
      await new Promise((r) => setTimeout(r, 45));
      result.push(+document.querySelector('[aria-label=Seek]').value);
    }
    clearInterval(window.timer);
    state.playback.paused = true;
    return result;
  });
  expect(values.at(-1)).toBeGreaterThan(values[0]);
  expect(values).toEqual([...values].sort((a, b) => a - b));
  await expect(page.getByLabel('Seek', { exact: true })).toHaveValue(
    String(Number((await page.evaluate(() => state.playback.position)).toFixed(2))),
  );
});
test('media details separate file and stream bitrate and redact diagnostic copies', async ({ page }) => {
  await page.evaluate(() => {
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText: async (text) => (window.copied = text) },
    });
    state.playback.details.tracks[0].title = 'Private audio';
    const invoke = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = async (n, a) =>
      n === 'diagnostics'
        ? {
            generation: 1,
            info: {
              'metadata/title': 'Private tag',
              'file-size': '1420000000',
              'current-tracks/video/demux-bitrate': '3800000',
            },
          }
        : invoke(n, a);
  });
  await page.keyboard.press('Control+i');
  await expect(page.getByText(/3.80 Mbps/)).toBeVisible();
  await page.getByText('Advanced information').click();
  await page.getByText('Container', { exact: true }).click();
  await expect(page.getByText('8.00 Mbps')).toBeVisible();
  await page.getByText('Copy diagnostics', { exact: true }).click();
  const safe = await page.evaluate(() => window.copied);
  expect(safe).toContain('3.80 Mbps');
  expect(safe).not.toMatch(/Private|Video.mp4/);
  await page.getByText('Copy with metadata').click();
  expect(await page.evaluate(() => window.copied)).toContain('Private audio');
});
test('optional trace reports session changes without media content', async ({ page }) => {
  await page.evaluate(() => {
    const invoke = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = async (n, a) =>
      n === 'diagnostics'
        ? {
            generation: 1,
            audio: { volume: '85', 'ao-volume': window.level || '75', 'current-ao': 'wasapi' },
          }
        : invoke(n, a);
  });
  await page.keyboard.press('Control+,');
  await page.getByRole('button', { name: 'Advanced' }).click();
  await page.locator('.category', { hasText: 'Audio & subtitles' }).click();
  await page.getByLabel('Local audio trace').check();
  await expect(page.getByText('75.0%')).toBeVisible();
  await page.evaluate(() => (window.level = '65'));
  await expect(page.getByText('2 changes')).toBeVisible();
  await page.getByText('2 changes').click();
  await expect(page.locator('.inspection')).not.toContainText('Video.mp4');
  await page.getByLabel('Local audio trace').uncheck();
  await page.getByText('Clear trace').click();
  await expect(page.getByText('Copy trace')).toHaveCount(0);
});

test('measured compression pressure matters only with evidence in the current video', async ({ page }) => {
  const panel = await videoAdvice(page);
  await sampled(page);
  await page.evaluate(() => {
    Object.assign(state.analysis, { reportedRate: 700000 });
    Object.assign(state.analysis.metrics, { steps: 0, block: 0.23 });
  });
  await expect(panel).toContainText('Low video bit budget and periodic block edges');
  await page.evaluate(() => Object.assign(state.analysis, { reportedRate: 10000000, bitrate: 10000000 }));
  await expect(panel).toContainText('10.00 Mbps video');
  await expect(panel).not.toContainText('Low video bit budget and periodic block edges');
  await page.evaluate(() => {
    Object.assign(state.analysis, { bitrate: 700000, reportedRate: null, rateSamples: 1 });
  });
  await expect(panel).toContainText('0.70 Mbps video');
  await expect(panel).not.toContainText('Low video bit budget and periodic block edges');
});
test('installer details separate failed plugin registration and retry', async ({ page }) => {
  await page.evaluate(() => {
    const invoke = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = async (n, a) => {
      if (n === 'components' && a.action === 'install' && !window.retry)
        throw 'Plugin registration failed. Check quarantine.\nExit 1 (0x00000001)\nOP open-svpflow NVIDIA plugin registration\nFile C:\\Users\\private\\plugin.dll\ntoken=private';
      return invoke(n, a);
    };
  });
  await page.keyboard.press('Control+,');
  await page.locator('.category', { hasText: 'Video' }).click();
  await page.getByText('Manage optional components').click();
  await page.getByRole('button', { name: 'Install', exact: true }).click();
  await expect(page.getByText('Technical information', { exact: true })).toBeVisible();
  await page.evaluate(() =>
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText: async (value) => (window.copied = value) },
    }),
  );
  await page.getByRole('button', { name: 'Copy installation report' }).click();
  expect(await page.evaluate(() => window.copied)).toContain('Exit 1');
  expect(await page.evaluate(() => window.copied)).not.toContain('private');
  await expect(page.getByText(/Exit 1/)).toBeVisible();
  await page.evaluate(() => (window.retry = true));
  await page.getByRole('button', { name: 'Install', exact: true }).click();
  await expect(page.getByText(/Restart OpenPlayer to apply the runtime selection/)).toBeVisible();
});

test('Motion shows engine, device, rate evidence and unavailable reason separately', async ({ page }) => {
  await page.keyboard.press('Control+,');
  await page.locator('.category', { hasText: 'Video' }).click();
  await page.getByRole('combobox', { name: 'Motion', exact: true }).selectOption('Smooth');
  await page.evaluate(() => {
    state.enhancement = {
      requested: { provider: 'motion' },
      provider: {
        status: 'Unavailable',
        reason: 'No compatible GPU route',
        sourceFps: 24,
        targetFps: 48,
        drops: 0,
      },
      order: [],
      observed: [],
    };
  });
  await expect(page.getByText(/Automatic → No engine confirmed/)).toBeVisible();
  await expect(page.getByText(/No compatible GPU route/).first()).toBeVisible();
  await page.evaluate(() => {
    state.enhancement.provider = {
      ...state.enhancement.provider,
      status: 'Active',
      reason: 'Cadence measured',
      engine: 'AMD AMF FRC',
      compute: 'AMD D3D11 renderer',
      measuredFps: 48,
      wallEstimate: 47.4,
      drops: 1,
    };
  });
  await expect(page.getByText(/Automatic → AMD AMF FRC/)).toBeVisible();
  await expect(page.getByText(/Wall-clock estimate · 47.40/)).toBeVisible();
  await expect(page.getByText(/Active · AMD D3D11 renderer/)).toBeVisible();
});
test('Watch Together only starts on request and preserves private room controls', async ({ page }) => {
  await page.getByRole('button', { name: 'Watch Together', exact: true }).click();
  const panel = page.getByRole('complementary', { name: 'Watch Together' });
  await expect(panel.getByText('Direct connections only', { exact: true })).toBeVisible();
  expect(await page.evaluate(() => commands.some((c) => c.name.startsWith('watch_')))).toBe(false);
  await panel.getByLabel('Display name').fill('Sara');
  await panel.getByLabel('Direct connections only').check();
  await panel.getByRole('button', { name: 'Create private room' }).click();
  await expect
    .poll(() => page.evaluate(() => commands.find((c) => c.name === 'watch_start')?.args.config.direct))
    .toBe(true);
  await page.evaluate(() => {
    state.watch = {
      host: true,
      id: 0,
      linked: true,
      code: 'OP1.password',
      extra: {
        direct: true,
        approval: true,
        enabled: true,
        mbps: 6,
        last: { seq: 1, name: 'Sara', sender: 0, time: 1770000000, text: 'آماده‌ای؟' },
      },
      state: 'Ready',
      expires: 2000000000,
      protocol: 1,
      board: {
        room: 'Cinema',
        mode: 'Custom',
        policy: 'Wait',
        line: { revision: 1, rate: 1.25 },
        members: [
          { name: 'Sara', id: 0, approved: true, status: 'Ready', rights: 63 },
          { name: 'Theo', id: 1, approved: false, status: 'Waiting for approval', rights: 0 },
        ],
      },
    };
  });
  await panel.getByRole('button', { name: 'Admit' }).click();
  await expect
    .poll(() => page.evaluate(() => commands.find((c) => c.name === 'watch_action')?.args.cmd.Send.Admit))
    .toBe(1);
  expect(await page.evaluate(() => JSON.stringify(localStorage))).not.toContain('OP1.password');
  await expect(panel.getByRole('log')).toContainText('آماده‌ای؟');
  await panel.getByLabel('Message the room').fill('Evet!');
  await panel.getByLabel('Send message').click();
  await panel.getByRole('button', { name: 'Share current video' }).click();
  await expect
    .poll(() => page.evaluate(() => commands.some((c) => c.args?.cmd?.Post === 'Evet!')))
    .toBe(true);
  await expect.poll(() => page.evaluate(() => commands.some((c) => c.args?.cmd?.Share === 1))).toBe(true);
  await panel.getByRole('button', { name: 'Close room' }).click();
  await expect(panel).toHaveCount(0);
  expect(await page.evaluate(() => commands.some((c) => c.name === 'watch_leave'))).toBe(true);
});

test('Watch Together join accepts a pasted invite and guest can cancel verification', async ({ page }) => {
  await page.mouse.click(330, 260, { button: 'right' });
  await page.getByText('Watch Together', { exact: true }).click();
  const panel = page.getByRole('complementary', { name: 'Watch Together' });
  await panel.getByRole('button', { name: 'Join a room' }).click();
  await panel.getByLabel('Display name').fill('Theo');
  await panel.getByLabel('Invitation or room code').fill('OP1.example');
  await panel.getByRole('button', { name: 'Join room' }).click();
  await expect
    .poll(() => page.evaluate(() => commands.find((c) => c.name === 'watch_start')?.args.config.invite))
    .toBe('OP1.example');
  await page.evaluate(() => {
    state.watch = {
      host: false,
      id: 1,
      state: 'Verifying video',
      progress: 23,
      board: { members: [], line: { rate: 1 } },
    };
  });
  await panel.getByRole('button', { name: 'Cancel verification' }).click();
  expect(
    await page.evaluate(() => commands.some((c) => c.name === 'watch_action' && c.args.cmd === 'Cancel')),
  ).toBe(true);
  await expect(panel.getByLabel('Follow host’s embedded subtitles and delay')).not.toBeChecked();
});

test('Beta 2 preferences search, language and private import', async ({ page }, info) => {
  await page.keyboard.press('Control+,');
  const search = page.getByRole('searchbox', { name: 'Search settings' });
  await search.fill('volume');
  await expect(page.locator('.category')).toHaveCount(1);
  await search.clear();
  await page.getByText('Transfer settings', { exact: true }).click();
  const field = page.locator('.settings-transfer input[type=file]');
  const file = (data) => ({
    name: 'settings.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify({ version: 1, settings: data })),
  });
  await field.setInputFiles(file({ history: true }));
  await expect(page.getByText(/Choose a valid OpenPlayer/)).toBeVisible();
  await field.setInputFiles(file({ language: 'tr' }));
  await page.getByRole('button', { name: 'Apply import', exact: true }).click();
  await expect(page.locator('html')).toHaveAttribute('lang', 'tr');
  await page.locator('.field select').first().selectOption('fa');
  await expect(page.locator('html')).toHaveAttribute('lang', 'fa');
  await page.screenshot({ path: info.outputPath('persian.png') });
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('lang', 'fa');
});

test('Beta 2 capture shortcuts switch editors', async ({ page }, info) => {
  await page.keyboard.press('Control+k');
  await expect(page.getByText('Save clip…')).toBeVisible();
  await page.keyboard.press('Control+Shift+g');
  await expect(page.getByText('Save GIF…')).toBeVisible();
  await page.screenshot({ path: info.outputPath('capture.png') });
});

test('Replay line sends the subtitle seek without changing delay', async ({ page }) => {
  await page.keyboard.press('r');
  await expect
    .poll(() =>
      page.evaluate(() => commands.some((c) => c.name === 'control' && c.args.control.type === 'replayLine')),
    )
    .toBe(true);
  expect(await page.evaluate(() => commands.some((c) => c.args?.control?.type === 'subtitleDelay'))).toBe(
    false,
  );
});

test('Beta 2 visual states and compact desktop recovery', async ({ page }, info) => {
  await page.emulateMedia({ colorScheme: 'dark', reducedMotion: 'reduce' });
  const shot = async (file) => {
    await expect
      .poll(() => page.evaluate(() => document.documentElement.scrollWidth - innerWidth))
      .toBeLessThanOrEqual(1);
    await page.screenshot({ path: info.outputPath(file + '.png'), animations: 'disabled' });
  };
  await page.mouse.move(300, 230);
  await shot('playing');
  await page.keyboard.press('Space');
  await expect.poll(() => page.evaluate(() => state.playback.paused)).toBe(true);
  await page.keyboard.press('f');
  await expect(page.locator('.windows')).toHaveCount(0);
  await shot('fullscreen-paused');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Control+i');
  await expect(page.locator('.drawer')).toBeVisible();
  await shot('information');
  await page.keyboard.press('Escape');
  await page.setViewportSize({ width: 760, height: 540 });
  await page.keyboard.press('Control+,');
  await expect(page.locator('.category').first()).toBeVisible();
  await shot('settings');
  await page.getByRole('button', { name: 'Advanced', exact: true }).click();
  await page.locator('.category', { hasText: 'Video output' }).click();
  await expect(page.getByRole('combobox', { name: 'Decoder', exact: true })).toBeVisible();
  await expect(page.locator('.notifications')).toHaveCount(0);
  await shot('advanced');
  await page.keyboard.press('Escape');
  await page.mouse.click(300, 230, { button: 'right' });
  await page.getByText('Watch Together', { exact: true }).click();
  await page.getByLabel('Direct connections only').check();
  await page.getByText(/After verification, choose/).scrollIntoViewIfNeeded();
  await shot('direct-room');
  await page.keyboard.press('Escape');
  await page.setViewportSize({ width: 640, height: 480 });
  await page.evaluate(() => Object.assign(state.playback, { status: 'idle', fileName: '', hasVideo: false }));
  await expect(page.locator('.welcome')).toBeVisible();
  await shot('idle');
  await page.evaluate(
    () => (state.engineError = 'Playback engine unavailable. Repair OpenPlayer with the Beta 2 installer.'),
  );
  await expect(page.getByRole('heading', { name: 'Playback engine unavailable' })).toBeVisible();
  await expect(page.locator('.notifications')).toHaveCount(0);
  await page.getByText('Technical details', { exact: true }).click();
  await expect(page.getByText(/Repair OpenPlayer with the Beta 2 installer/)).toBeVisible();
  await shot('recovery');
});
