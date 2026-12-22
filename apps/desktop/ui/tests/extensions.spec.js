import { test, expect } from '@playwright/test';

// Browser controls only. Authentication and hostile Wasm run in the native suite.
async function openMenu(page, language = 'en') {
  await page.setViewportSize({ width: 720, height: 540 });
  await page.addInitScript((language) => {
    localStorage.setItem('openplayer.preferences.v2', JSON.stringify({ language }));
    window.isTauri = true;
    let port = null;
    const policy = { requests: 0, grants: {}, audit: [] };
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'hud' }, currentWebview: { label: 'hud' } },
      transformCallback: () => 1,
      invoke: async (name, args) => {
        if (name === 'startup_files') return [];
        if (name === 'plugin:app|version') return '0.2.0-beta.2+2';
        if (name === 'extension_import')
          return {
            identity: 'abcd',
            package: {
              id: 'openplayer.timeline',
              category: 'timeline',
              version: '1.0.0',
              name: 'Example',
              unit: 'min',
              publisher: 'OpenPlayer',
              license: 'MIT',
            },
          };
        if (name === 'extension_run') {
          delete policy.grants['wasm:abcd'];
          return 6;
        }
        if (name === 'extension_hub') {
          if (args.action === 'start') port = 33172;
          if (args.action === 'stop') port = null;
          if (args.action === 'grant') policy.grants[args.name] = args.mode;
          return {
            policy: structuredClone(policy),
            tools: ['playback_status'],
            port,
            secret: args.action === 'start' ? 'mock' : undefined,
          };
        }
        if (name === 'snapshot')
          return {
            hardware: { cpu: 'CPU', graphics: [] },
            profile: 'highRefresh',
            display: null,
            connectedDisplays: [],
            requestedDecoder: 'auto-safe',
            playback: {
              status: 'ready',
              fileName: 'Video.mp4',
              generation: 1,
              hasVideo: true,
              warnings: [],
              paused: true,
              position: 60,
              duration: 420,
              volume: 85,
              details: { tracks: [], chapters: [], speed: 1, width: 1920, height: 1080, seekable: true },
            },
          };
      },
    };
  }, language);
  await page.goto('/');
  await expect(page.locator('.video')).toBeVisible();
  await page.mouse.click(330, 260, { button: 'right' });
}

test('Extensions require permission and MCP can be stopped without leaving the drawer', async ({ page }) => {
  await openMenu(page);
  await page.getByRole('menuitem', { name: 'Extensions & MCP' }).click();
  const drawer = page.locator('.extension-center');
  const button = (name) => drawer.getByRole('button', { name, exact: true });
  await button('Minutes left at current speed').click();
  await button('Install disabled').click();
  await expect(button('Run now')).toHaveCount(0);
  await button('Allow once').click();
  await button('Run now').click();
  await expect(drawer.locator('output')).toContainText('6 min');
  await expect(button('Run now')).toHaveCount(0);
  if (process.env.OP_EXT_SHOTS) await page.screenshot({ path: process.env.OP_EXT_SHOTS + '/plugins.png' });
  await button('MCP').click();
  await expect(button('Stop MCP')).toHaveCount(0);
  await button('Start local MCP').click();
  await expect(drawer.getByLabel('Streamable HTTP')).toHaveValue('http://127.0.0.1:33172/mcp');
  await button('Allow for session').click();
  await button('Revoke session').click();
  if (process.env.OP_EXT_SHOTS) await page.screenshot({ path: process.env.OP_EXT_SHOTS + '/mcp.png' });
  await button('Stop MCP').click();
  await expect(button('Start local MCP')).toBeVisible();
  await expect(drawer.getByLabel('Private token')).toHaveCount(0);
  await expect.poll(() => drawer.evaluate((node) => node.scrollWidth <= node.clientWidth)).toBeTruthy();
});

for (const [language, start] of [
  ['tr', 'Yerel MCP’yi başlat'],
  ['fa', 'شروع MCP محلی'],
]) {
  test('Local MCP controls adapt to ' + language, async ({ page }) => {
    await openMenu(page, language);
    await page.getByRole('menuitem', { name: /MCP/ }).click();
    const drawer = page.locator('.extension-center');
    await drawer.getByRole('button', { name: 'MCP', exact: true }).click();
    await expect(drawer.getByRole('button', { name: start })).toBeVisible();
    await expect.poll(() => drawer.evaluate((node) => node.scrollWidth <= node.clientWidth)).toBeTruthy();
  });
}
