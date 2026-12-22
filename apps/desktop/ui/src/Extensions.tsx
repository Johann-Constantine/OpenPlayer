import { useEffect, useState } from 'react';
import { Puzzle, ShieldCheck, History } from 'lucide-react';
import { api } from './model';
import './extensions.css';
import { useText } from './locale';
import { extLanguages } from './ext-languages';

type Grant = 'once' | 'session';
type Hub = {
  port?: number;
  secret?: string;
  tools: string[];
  policy: { grants: Record<string, Grant>; requests: number; audit: string[] };
};
const titles: Record<string, string> = {
  next_chapter: 'Skip to the next chapter',
  playback_status: 'Read timeline and play state',
  video_info: 'Read video dimensions, fps and depth',
  pause: 'Pause',
  resume: 'Resume',
  seek: 'Seek to a timestamp',
  rewind: 'Rewind up to 10 minutes',
  set_speed: 'Set speed · 0.5–2×',
  select_subtitle: 'Select a subtitle language or turn it off',
  subtitle_delay: 'Adjust subtitles by up to 30 seconds',
};
const samples = {
  timeline: ['Minutes left at current speed', 'Read position, duration and speed'],
  video_info: ['Source frame area', 'Read dimensions and frame rate'],
  subtitle_timing: ['Subtitle adjustment', 'Read position, cue timestamp and subtitle delay'],
};
type Plugin = {
  identity: string;
  package: {
    id: string;
    publisher: string;
    name: string;
    version: string;
    license: string;
    category: keyof typeof samples;
    unit: string;
  };
};
const storageKey = 'openplayer.wasm.v1';
type Item = { current: Plugin; previous?: Plugin };
const source = (p: Plugin) => JSON.stringify(p.package);
const key = (p: Plugin) => 'wasm:' + p.identity;
const inspect = (source?: string) => api<Plugin | null>('extension_import', { source });

export function Extensions() {
  const t = useText(extLanguages);
  const [tab, choose] = useState('Plugins');
  const [hub, update] = useState<Hub>();
  const [token, reveal] = useState('');
  const [message, notify] = useState('');
  const [plugins, set] = useState<Item[]>([]);
  const [preview, review] = useState<Plugin>();
  const [query, search] = useState('');
  const [cue, stamp] = useState('0');
  const [output, result] = useState<{ id: string; value: number }>();
  const [busy, lock] = useState(false);

  async function manage(action = 'status', name?: string, mode?: Grant) {
    const next = await api<Hub>('extension_hub', { action, name, mode });
    update(next);
    if (next.secret || !next.port) reveal(next.secret || '');
  }
  async function run(work: () => Promise<void>) {
    if (busy) return;
    notify('');
    lock(true);
    try {
      await work();
    } catch (e) {
      notify(String(e));
    } finally {
      lock(false);
    }
  }
  useEffect(() => {
    let active = true;
    void run(async () => {
      await manage();
      const data: unknown = JSON.parse(localStorage.getItem(storageKey) || '[]');
      if (!Array.isArray(data) || data.length > 16) throw Error('Invalid plugin library.');
      const restored: Item[] = [];
      for (const row of data) {
        if (!active) return;
        try {
          const current = await inspect(source(row.current));
          const previous = row.previous ? await inspect(source(row.previous)) : undefined;
          if (
            !current ||
            current.identity !== row.current.identity ||
            (previous &&
              (previous.identity !== row.previous.identity || previous.package.id !== current.package.id))
          )
            throw Error();
          restored.push({ current, previous: previous || undefined });
        } catch {
          notify('A damaged plugin was skipped. Import a clean copy to repair it.');
        }
      }
      if (active) set(restored);
    });
    return () => {
      active = false;
    };
  }, []);
  useEffect(() => {
    if (!hub?.port || busy || tab === 'Plugins') return;
    let active = true;
    const timer = window.setInterval(() => {
      void api<Hub>('extension_hub', { action: 'status' })
        .then((h) => {
          if (active) update(h);
        })
        .catch(() => {
          if (active) notify('Could not refresh session.');
        });
    }, 2000);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [hub?.port, busy, tab]);
  async function change(old?: Item, next?: Plugin) {
    const items = plugins.filter((i) => i !== old);
    if (next)
      items.unshift({
        current: next,
        previous: old?.current.identity !== next.identity ? old?.current : old?.previous,
      });
    if (items.length > 16) throw Error('Remove another plugin first.');
    if (old) await manage('grant', key(old.current));
    if (next) await manage('grant', key(next));
    localStorage.setItem(storageKey, JSON.stringify(items));
    set(items);
    review(undefined);
    result(undefined);
    notify(next ? 'Installed and disabled. Review access before running.' : 'Plugin removed.');
  }
  function grants(name: string) {
    const mode = hub?.policy?.grants[name];
    return (
      <div className="ext-actions">
        {mode ? (
          <button className="small" onClick={() => void run(() => manage('grant', name))}>
            {t(mode === 'once' ? 'Revoke one use' : 'Revoke session')}
          </button>
        ) : (
          <>
            <button className="small" onClick={() => void run(() => manage('grant', name, 'once'))}>
              {t('Allow once')}
            </button>
            <button className="small" onClick={() => void run(() => manage('grant', name, 'session'))}>
              {t('Allow for session')}
            </button>
          </>
        )}
      </div>
    );
  }
  function description(p: Plugin) {
    const d = p.package;
    return (
      <>
        <strong dir="auto">{d.name === samples[d.category][0] ? t(d.name) : d.name}</strong>
        <p>
          {d.publisher} · v{d.version} · {d.license}
        </p>
        <p>{t(samples[d.category][1])}</p>
        <details>
          <summary>{t('Package identity')}</summary>
          <code>
            {d.id} · API 1<br />
            {p.identity}
          </code>
        </details>
      </>
    );
  }
  const old = plugins.find((i) => i.current.package.id === preview?.package.id);
  return (
    <div className="extension-center">
      <div className="ext-top">
        <div className="segments">
          {['Plugins', 'MCP', 'Activity'].map((label, i) => (
            <button
              key={label}
              aria-pressed={label === tab}
              onClick={() => {
                choose(label);
                notify('');
                reveal('');
              }}
            >
              {[<Puzzle />, <ShieldCheck />, <History />][i]}
              {t(label)}
            </button>
          ))}
        </div>
        <div role="status">{t(message)}</div>
        {hub?.port && (
          <div className="ext-actions active-session">
            <strong>
              MCP · {hub.policy.requests} {t('requests')}
            </strong>
            <button className="small" onClick={() => void manage('stop').catch((e) => notify(String(e)))}>
              {t('Stop MCP')}
            </button>
          </div>
        )}
      </div>
      <fieldset disabled={busy}>
        {tab === 'Plugins' && (
          <>
            <p>
              {t(
                'Local WebAssembly tools. Each runs only on request. No network, file or clipboard access. Permissions reset at restart.',
              )}
            </p>
            <div className="ext-actions">
              <button
                className="small"
                onClick={() => void run(async () => review((await inspect()) || undefined))}
              >
                {t('Import or update')}
              </button>
              <input
                type="search"
                aria-label={t('Filter installed plugins')}
                placeholder={t('Find installed')}
                value={query}
                onChange={(e) => search(e.target.value)}
              />
            </div>
            {preview ? (
              <div className="ext-block">
                <b>{t('Review unsigned package')}</b>
                {description(preview)}
                <p>{t('Publisher details are self-reported. Verify the fingerprint with the author.')}</p>
                <div className="ext-actions">
                  <button className="small primary" onClick={() => void run(() => change(old, preview))}>
                    {t(old ? 'Replace installed copy' : 'Install disabled')}
                  </button>
                  <button className="small" onClick={() => review(undefined)}>
                    {t('Cancel')}
                  </button>
                </div>
              </div>
            ) : (
              <details open={!plugins.length}>
                <summary>{t('Included examples')}</summary>
                {Object.entries(samples).map(([id, [name]]) => (
                  <button
                    key={id}
                    className="small"
                    onClick={() => void run(async () => review((await inspect(id)) || undefined))}
                  >
                    {t(name)}
                  </button>
                ))}
              </details>
            )}
            {plugins
              .filter((i) =>
                [
                  i.current.package.name,
                  i.current.package.publisher,
                  i.current.package.category,
                  t(samples[i.current.package.category][0]),
                ]
                  .join(' ')
                  .toLowerCase()
                  .includes(query.toLowerCase()),
              )
              .map((item) => {
                const p = item.current;
                const scope = key(p);
                return (
                  <div className="ext-block" key={scope}>
                    {description(p)}
                    {p.package.category === 'subtitle_timing' && (
                      <label>
                        {t('Original cue time (ms)')}
                        <input type="number" min={0} value={cue} onChange={(e) => stamp(e.target.value)} />
                      </label>
                    )}
                    {grants(scope)}
                    {hub?.policy.grants[scope] && (
                      <button
                        className="small primary"
                        onClick={() =>
                          void run(async () => {
                            result(undefined);
                            try {
                              const value = await api<number>('extension_run', {
                                source: source(p),
                                reference: p.package.category === 'subtitle_timing' ? Number(cue) : undefined,
                              });
                              result({ id: scope, value });
                            } finally {
                              await manage();
                            }
                          })
                        }
                      >
                        {t('Run now')}
                      </button>
                    )}
                    {output?.id === scope && (
                      <output>
                        {output.value.toLocaleString()} {p.package.unit}
                      </output>
                    )}
                    <div className="ext-actions">
                      {item.previous && (
                        <button className="small" onClick={() => void run(() => change(item, item.previous))}>
                          {t('Roll back')} · {item.previous.package.version}
                        </button>
                      )}
                      <button className="small" onClick={() => void run(() => change(item))}>
                        {t('Uninstall')}
                      </button>
                    </div>
                  </div>
                );
              })}
          </>
        )}
        {tab === 'MCP' && (
          <>
            <p>
              {t(
                'Connect one trusted assistant on this PC. Anyone with the token shares its permissions. Control commands can affect a synchronized room.',
              )}
            </p>
            {!hub?.port ? (
              <button className="small primary" onClick={() => void run(() => manage('start'))}>
                {t('Start local MCP')}
              </button>
            ) : (
              <>
                <div className="ext-block">
                  <label>
                    Streamable HTTP
                    <input
                      dir="ltr"
                      readOnly
                      value={'http://127.0.0.1:' + hub.port + '/mcp'}
                      onFocus={(e) => e.target.select()}
                    />
                  </label>
                  <p>
                    {t(
                      'Use Authorization with Bearer and the token. Restarting changes the port, invalidates the token and clears MCP grants.',
                    )}
                  </p>
                  {token && (
                    <label>
                      {t('Private token')}
                      <input
                        type="password"
                        dir="ltr"
                        readOnly
                        autoComplete="off"
                        value={token}
                        onFocus={(e) => e.target.select()}
                      />
                    </label>
                  )}
                  <div className="ext-actions">
                    {token && (
                      <>
                        <button
                          className="small"
                          onClick={() =>
                            void run(async () => {
                              await navigator.clipboard.writeText(token);
                              notify('Token copied. Keep it private.');
                            })
                          }
                        >
                          {t('Copy token')}
                        </button>
                        <button className="small" onClick={() => reveal('')}>
                          {t('Hide')}
                        </button>
                      </>
                    )}
                    <button className="small" onClick={() => void run(() => manage('rotate'))}>
                      {t('Rotate token')}
                    </button>
                  </div>
                </div>
                {hub.tools.map((tool) => (
                  <div key={tool} className="ext-block">
                    {t(titles[tool])}
                    {grants(tool)}
                  </div>
                ))}
              </>
            )}
          </>
        )}
        {tab === 'Activity' && (
          <>
            <p>{t('Latest permission events in this session · UTC')}</p>
            <div className="ext-actions">
              <button className="small" onClick={() => void run(() => manage('revokeAll'))}>
                {t('Revoke all access')}
              </button>
              <button className="small" onClick={() => void run(() => manage('clear'))}>
                {t('Clear history')}
              </button>
            </div>
            {hub?.policy.audit.map((event, i) => (
              <code key={i}>{event}</code>
            ))}
          </>
        )}
      </fieldset>
    </div>
  );
}
