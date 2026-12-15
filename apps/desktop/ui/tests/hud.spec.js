import { test, expect } from '@playwright/test';

// Use real DOM controls, with the native boundary replaced by a small IPC fixture.
// DLL playback and Win32 embedding run separately in the Rust smoke tests.
test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    window.isTauri = true;
    window.commands = [];
    window.state = {
      hardware: { cpu: 'CPU', graphics: [{ name: 'GPU' }] },
      profile: 'balanced',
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
        if (name === 'snapshot') return structuredClone(state);
        commands.push({ name, args });
        if (name === 'startup_files') return [];
        if (name === 'plugin:dialog|open') return ['A.mp4', 'B.mp4', 'C.mp4'];
        if (name === 'plugin:app|version') return '0.1.0';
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
  await page.getByRole('button', { name: /Settings.*Appearance/ }).click();
  await page.getByRole('button', { name: 'Advanced' }).click();
  await page.locator('.category').last().click();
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

test('desktop tools reveal on hover or keyboard focus without moving the speed button', async ({ page }) => {
  const speed = page.getByRole('button', { name: 'Playback speed' });
  const lock = page.getByRole('button', { name: /^Lock/ });
  await expect(lock).toHaveCSS('opacity', '0');
  const before = await speed.boundingBox();
  await speed.hover();
  await expect(lock).toHaveCSS('opacity', '1');
  expect(await speed.boundingBox()).toEqual(before);
  await lock.hover();
  await page.mouse.move(510, 400);
  await expect(lock).toHaveCSS('opacity', '0');
  await speed.focus();
  await page.keyboard.press('Tab');
  await expect(lock).toHaveCSS('opacity', '1');
});

test.describe('hybrid input', () => {
  test.use({ hasTouch: true, viewport: { width: 640, height: 480 } });
  test('touch can lock and unlock, mouse restores the compact rail', async ({ page }) => {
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
    await expect(lock).toHaveCSS('opacity', '0');
    await page.locator('.surface').dispatchEvent('pointermove', { pointerType: 'pen' });
    await expect(lock).toHaveCSS('opacity', '1');
  });
});
