import { test, expect } from '@playwright/test';

test('Dual captions, private dialogue search, review and audio bypass', async ({ page }, testInfo) => {
  await page.setViewportSize({ width: 720, height: 560 });
  await page.addInitScript(() => {
    window.isTauri = true;
    window.logs = [];
    const playback = {
      status: 'ready',
      generation: 1,
      fileName: 'Bilingual.mkv',
      warnings: [],
      position: 75,
      duration: 280,
      hasVideo: true,
      paused: true,
      volume: 75,
      details: {
        tracks: [
          { kind: 'sub', id: 1, language: 'fa', codec: 'ass', flags: [] },
          { kind: 'sub', id: 2, language: 'tr', codec: 'srt', flags: [] },
          { kind: 'audio', id: 1, language: 'en', codec: 'AAC', flags: [] },
        ],
        audioId: 1,
        subtitleId: 1,
        subtitlesVisible: true,
        subtitleDelay: 0,
        audioDelay: 0,
        speed: 1,
        chapters: [],
        seekable: true,
      },
    };
    const report = {
      fingerprint: 'local',
      device: 'auto',
      devices: [],
      layout: 'stereo',
      mix: { profile: 'original', normalize: false, target: -23, bands: [0, 0, 0, 0, 0] },
      secondary: null,
      visible: true,
      secondaryDelay: 0,
      speed: 1,
      font: 'Arial',
      primaryScale: 1,
      secondaryScale: 1,
      secondaryPos: 0,
    };
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'hud' }, currentWebview: { label: 'hud' } },
      transformCallback: () => 1,
      invoke: async (name, args) => {
        if (name === 'snapshot')
          return {
            playback: structuredClone(playback),
            hardware: { cpu: 'CPU', graphics: [] },
            profile: 'normal',
            requestedDecoder: 'auto-safe',
            display: null,
            connectedDisplays: [],
          };
        if (name === 'startup_files') return [];
        if (name === 'plugin:app|version') return '0.2.0';
        if (name === 'studio') {
          const { type, value } = args.edit;
          if (type === 'secondary') report.secondary = value;
          if (type === 'process') report.mix = value;
          logs.push(args.edit);
          return structuredClone(report);
        }
        if (name === 'analyze_media') {
          if (args.kind === 'transcript')
            return [
              { start: 17.5, end: 19, text: 'خوبی؟' },
              { start: 33, end: 34, text: 'Teşekkürler' },
            ];
          if (args.kind === 'loudness') return { integrated: -23, peak: -2, short_max: -15 };
          return { delay: 1850, confidence: 0.21, rate: 1, reliable: false };
        }
        if (name === 'seek') logs.push({ type: 'jump', value: args.position });
        return true;
      },
    };
  });
  await page.goto('/');
  await expect(page.locator('.video')).toBeVisible();
  await page.mouse.click(300, 200, { button: 'right' });
  await page.getByRole('menuitem', { name: 'Subtitles & audio' }).click();
  const panel = page.locator('.mt-panel');
  await panel.getByRole('combobox', { name: 'Second track' }).selectOption('2');
  await expect(panel.getByText('Show second track')).toBeVisible();
  await panel.getByText('Remember for this file').click();
  await panel.getByText('Restore 0 ms', { exact: false }).click();
  await panel.getByText('Forget', { exact: true }).first().click();
  await expect(panel.getByText('Restore 0 ms', { exact: false })).toHaveCount(0);
  await panel.getByText('Find alignment').click();
  await expect(panel.getByText(/Uncertain timing/)).toBeVisible();
  await expect(panel.getByText('Apply timing')).toHaveCount(0);
  await expect(panel.getByText('Apply sound')).toHaveCount(0);
  await panel.getByText('Dialogue', { exact: true }).click();
  await panel.getByText('Read transcript').click();
  await panel.getByLabel('Search dialogue').fill('خوب');
  await expect(panel.locator('.mt-cue')).toHaveCount(1);
  await panel.getByText('خوبی؟').click();
  await expect
    .poll(() => page.evaluate(() => logs.some((l) => l.type === 'jump' && l.value === 17.15)))
    .toBe(true);
  await expect(panel.evaluate((el) => el.scrollWidth <= el.clientWidth)).resolves.toBeTruthy();
  await page.screenshot({ path: testInfo.outputPath('dialogue.png') });
  await panel.getByText('Audio', { exact: true }).click();
  await panel.getByRole('combobox', { name: 'Preset' }).selectOption('voice');
  await panel.getByText('Apply sound').click();
  await panel.getByText('Bypass all').click();
  await expect
    .poll(() => page.evaluate(() => logs.filter((l) => l.type === 'process').map((l) => l.value.profile)))
    .toEqual(['voice', 'original']);
  await panel.getByText('Loudness report').click();
  await panel.getByText('Measure audio').click();
  await expect(panel.getByText(/Integrated -23 LUFS/)).toBeVisible();
  await page.screenshot({ path: testInfo.outputPath('audio.png') });
});
