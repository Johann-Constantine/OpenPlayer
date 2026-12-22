import { useState } from 'react';
import { checkedPreferences, defaults, type Preferences, type Patch } from './model';
import { useText } from './locale';

const groups: Record<number, (keyof Preferences)[]> = {
  0: ['language', 'mode', 'accent', 'radius', 'density', 'hide'],
  1: ['step', 'fine', 'large', 'wheel', 'doubleClick', 'siblings', 'resume'],
  2: ['decoder', 'tone', 'output', 'peak', 'aspect', 'deinterlace', 'overrides'],
  3: ['audioLanguage', 'subtitleLanguage', 'volumeCap', 'fontSize', 'color', 'outline', 'offset'],
  4: ['bindings'],
  6: ['custom'],
};

export function Transfers({
  page,
  p,
  patch,
  apply,
}: {
  page: number;
  p: Preferences;
  patch: Patch;
  apply: () => void;
}) {
  const t = useText();
  const [pending, review] = useState<Partial<Preferences>>();
  const [error, fail] = useState('');
  if (!groups[page]) return null;
  // Keep history policy, device IDs and permissions outside exported profiles.
  const portable = (v: Preferences) =>
    Object.fromEntries(Object.entries(v).filter(([k]) => !['overrides', 'history', 'advanced'].includes(k)));
  const values = portable(p);
  return (
    <div className="settings-transfer">
      <button
        className="small"
        onClick={() => {
          patch(Object.fromEntries(groups[page].map((k) => [k, defaults[k]])));
          apply();
        }}
      >
        {t('Reset section')}
      </button>
      {page === 0 && (
        <details>
          <summary>{t('Transfer settings')}</summary>
          <p>
            {t(
              'Only preferences and shortcuts are included. History, device overrides, media profiles and permissions stay private.',
            )}
          </p>
          <a
            download="OpenPlayer-settings.json"
            href={
              'data:application/json;charset=utf-8,' +
              encodeURIComponent(JSON.stringify({ version: 1, settings: values }, null, 2))
            }
          >
            {t('Export settings')}
          </a>
          <label>
            {t('Import settings')}
            <input
              type="file"
              accept=".json"
              onChange={async (e) => {
                const file = e.target.files?.[0];
                e.target.value = '';
                review(undefined);
                fail('');
                if (!file) return;
                try {
                  if (file.size > 65536) throw Error();
                  const data = JSON.parse(await file.text());
                  if (
                    data?.version !== 1 ||
                    !data.settings ||
                    typeof data.settings !== 'object' ||
                    Array.isArray(data.settings)
                  )
                    throw Error();
                  const safe = portable(checkedPreferences(data.settings));
                  if (
                    !Object.keys(data.settings).length ||
                    Object.keys(data.settings).some(
                      (k) =>
                        !Object.hasOwn(safe, k) ||
                        JSON.stringify(safe[k]) !== JSON.stringify(data.settings[k]),
                    )
                  )
                    throw Error();
                  review(data.settings);
                } catch {
                  fail(t('Choose a valid OpenPlayer settings file under 64 KiB.'));
                }
              }}
            />
          </label>
          {pending && (
            <>
              <p>
                {t('Apply imported preferences?')} ({Object.keys(pending).length})
              </p>
              <button
                className="small"
                onClick={() => {
                  patch(pending);
                  review(undefined);
                  apply();
                }}
              >
                {t('Apply import')}
              </button>
              <button className="small" onClick={() => review(undefined)}>
                {t('Cancel')}
              </button>
            </>
          )}
          {error && <p role="alert">{error}</p>}
        </details>
      )}
    </div>
  );
}
