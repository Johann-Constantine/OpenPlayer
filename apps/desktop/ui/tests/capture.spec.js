import { test, expect } from '@playwright/test';

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    window.isTauri = true;
    window.events = [];
    const playback = {
      status: 'ready',
      warnings: [],
      fileName: 'شهر.mp4',
      generation: 1,
      hasVideo: true,
      paused: true,
      muted: false,
      duration: 1000,
      position: 50,
      volume: 65,
      decoder: 'auto',
      decoderKnown: true,
      version: 'mpv',
      details: {
        width: 1920,
        height: 1080,
        fps: 25,
        codec: 'h264',
        audioId: 1,
        subtitleId: 1,
        subtitlesVisible: true,
        speed: 1,
        seekable: true,
        tracks: [
          {
            kind: 'audio',
            id: 1,
            codec: 'aac',
            language: 'tur',
            title: 'Türkçe',
            channels: '2.0',
            flags: [],
          },
          { kind: 'sub', id: 1, codec: 'ass', language: 'fas', title: 'فارسی', channels: '', flags: [] },
        ],
        chapters: [
          { time: 0, title: 'Cold open' },
          { time: 40, title: 'Opening' },
          { time: 120, title: 'Episode' },
          { time: 880, title: 'Ending' },
          { time: 965, title: 'Post-credits' },
        ],
      },
    };
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'hud' }, currentWebview: { label: 'hud' } },
      transformCallback: () => 1,
      invoke: async (name, args) => {
        if (name === 'snapshot')
          return {
            hardware: { cpu: 'CPU', graphics: [] },
            requestedDecoder: 'auto-safe',
            profile: 'compatibility',
            connectedDisplays: [],
            playback: structuredClone(playback),
          };
        window.events.push({ name, args });
        if (name === 'seek') playback.position = args.position;
        if (name === 'plugin:app|version') return '0.2.0-beta.2';
        if (name === 'startup_files' || name === 'components') return [];
        if (name === 'export_status') return { active: false, result: '' };
        if (name === 'export_media') return 'Saved the test clip';
        if (name === 'find_opening') return { start: 38, end: 118 };
        return true;
      },
    };
  });
  await page.goto('/');
  await expect(page.locator('.video')).toBeVisible();
});

test('skip offers a bounded chapter and restores the original position', async ({ page }) => {
  await page.getByRole('button', { name: /Skip Opening/ }).click();
  await expect
    .poll(() => page.evaluate(() => events.find((e) => e.name === 'seek')?.args.position))
    .toBe(120);
  await page.getByRole('button', { name: 'Undo skip' }).click();
  await expect
    .poll(() => page.evaluate(() => events.filter((e) => e.name === 'seek').at(-1)?.args.position))
    .toBe(50);
  await expect(page.locator('.skip-prompt')).toHaveCount(0);
});

test('trim, export, correct an opening and prevent invalid GIF ranges', async ({ page }, testInfo) => {
  await page.getByRole('button', { name: 'More', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Clip & capture' }).click();
  await page.getByLabel('Out plus one frame').click();
  await expect(page.getByLabel('Out seconds')).toHaveValue('60.04');
  await page.getByLabel('Burn current subtitles').check();
  await page.getByRole('button', { name: 'Save clip…' }).click();
  await expect
    .poll(() => page.evaluate(() => events.find((e) => e.name === 'export_media')?.args.recipe))
    .toMatchObject({ mode: 'accurate', format: 'mp4', audio: 1, subtitles: 'burn', start: 50, end: 60.04 });
  await page.getByText('Skip suggestions').click();
  await page.getByRole('button', { name: 'Compare with another episode…' }).click();
  await expect(page.getByLabel('In seconds')).toHaveValue('38');
  await page.getByRole('button', { name: 'GIF', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Save GIF…' })).toBeDisabled();
  await page.getByLabel('Out seconds').fill('48');
  await expect(page.getByRole('button', { name: 'Save GIF…' })).toBeEnabled();
  for (const [width, height, tab] of [
    [1200, 830, 'Clip'],
    [640, 480, 'GIF'],
    [900, 620, 'Frame'],
  ]) {
    await page.setViewportSize({ width, height });
    await page.getByRole('button', { name: tab, exact: true }).click();
    const panel = page.locator('.drawer-content');
    await expect.poll(() => panel.evaluate((e) => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(1);
    await page.screenshot({ path: testInfo.outputPath(tab + '.png') });
  }
});
test('Turkish and Persian capture labels preserve export values', async ({ page }) => {
  for (const [language, more, panel, save] of [
    ['tr', 'Diğer', 'Klip ve görüntü al', 'Klibi kaydet…'],
    ['fa', 'بیشتر', 'کلیپ و عکس', 'ذخیرهٔ کلیپ…'],
  ]) {
    await page.evaluate(
      (language) => localStorage.setItem('openplayer.preferences.v2', JSON.stringify({ language })),
      language,
    );
    await page.reload();
    await expect(page.locator('html')).toHaveAttribute('lang', language);
    await page.getByRole('button', { name: more, exact: true }).click();
    await page.getByRole('menuitem', { name: panel }).click();
    await page.getByRole('button', { name: save }).click();
    await expect
      .poll(() => page.evaluate(() => events.find((e) => e.name === 'export_media')?.args.recipe.mode))
      .toBe('accurate');
  }
});
