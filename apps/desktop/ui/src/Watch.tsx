import { useText } from './locale';
import { Conversation, type Extra, type useConversation } from './Conversation';
import { useState } from 'react';
import { Users, Crown, Copy, QrCode, LogOut } from 'lucide-react';
import { api } from './model';

type Member = {
  id: number;
  name: string;
  rights: number;
  approved: boolean;
  status: string;
  ready: boolean;
  buffering: boolean;
  rtt: number;
  path: string;
  request?: string;
};
export type WatchView = {
  extra?: Extra;
  host: boolean;
  id: number;
  state: string;
  linked: boolean;
  follow: boolean;
  code?: string;
  expires: number;
  progress?: number;
  warning: string;
  rtt: number;
  drift: number;
  jitter: number;
  latency: number;
  attempt: number;
  correction: string;
  protocol: number;
  board: {
    room: string;
    mode: string;
    policy: string;
    members: Member[];
    notice: string;
    event: number;
    media: number;
    holding: boolean;
    line: { revision: number; rate: number; paused: boolean };
  };
};
const modes = { Host: 'Host only', Everyone: 'Everyone', Approval: 'Approval required', Custom: 'Custom' };
const policies = { Wait: 'Wait for everyone', Continue: 'Continue playback', Decide: 'Host decision' };
const rights = [
  'Play and pause',
  'Seeking',
  'Playback speed',
  'Propose replacement',
  'Admit participants',
  'Manage room',
];
function Choice({
  label,
  value,
  options,
  change,
}: {
  label: string;
  value: string;
  options: Record<string, string>;
  change: (s: string) => void;
}) {
  const t = useText();
  return (
    <label className="field">
      {t(label)}
      <select value={value} onChange={(e) => change(e.target.value)}>
        {Object.entries(options).map(([k, v]) => (
          <option key={k} value={k}>
            {v}
          </option>
        ))}
      </select>
    </label>
  );
}
export function Watch({
  view: v,
  browse,
  loaded,
  generation,
  chat,
  close,
}: {
  view?: WatchView;
  generation?: number;
  chat: ReturnType<typeof useConversation>;
  browse: () => void;
  loaded: boolean;
  close: () => void;
}) {
  const t = useText();
  const [join, setJoin] = useState(false);
  const [name, setName] = useState('');
  const [room, setRoom] = useState('');
  const [invite, setInvite] = useState('');
  const [limit, setLimit] = useState(6);
  const [minutes, setMinutes] = useState('60');
  const [approval, setApproval] = useState(true);
  const [direct, setDirect] = useState(false);
  const [mode, setMode] = useState('Everyone');
  const [policy, setPolicy] = useState('Wait');
  const [message, setMessage] = useState('');
  const [busy, setBusy] = useState(false);
  const [qr, setQr] = useState<{ code: string; rows: string[] }>();
  async function run(name: string, args: Record<string, unknown> = {}) {
    setBusy(true);
    setMessage('');
    try {
      await api(name, args);
      if (name === 'watch_leave') close();
      if (name === 'watch_start') setInvite('');
      return true;
    } catch (e) {
      setMessage(String(e));
      return false;
    } finally {
      setBusy(false);
    }
  }
  const cmd = (cmd: unknown) => void run('watch_action', { cmd });
  const send = (Send: unknown) => cmd({ Send });
  const copy = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setMessage('Copied · share privately');
    } catch {
      setMessage('Select the room code and press Ctrl+C.');
    }
  };
  const status = <p role="status">{message}</p>;
  if (!v)
    return (
      <div className="watch">
        <div className="segments">
          {['Create a room', 'Join a room'].map((label, i) => (
            <button
              key={label}
              aria-pressed={join === !!i}
              onClick={() => {
                setJoin(!!i);
                setMessage('');
              }}
            >
              {t(label)}
            </button>
          ))}
        </div>
        <p>
          Open the same video to sync, or use Direct connections only to share the host’s original file.
          Sharing requires a separate confirmation.
        </p>
        <label className="field">
          {t('Display name')}
          <input
            autoComplete="off"
            maxLength={24}
            placeholder="Your name"
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
        </label>
        {join ? (
          <label>
            {t('Invitation or room code')}
            <textarea
              autoComplete="off"
              spellCheck={false}
              maxLength={4130}
              rows={3}
              placeholder="OP1.…"
              value={invite}
              onChange={(e) => setInvite(e.target.value)}
            />
          </label>
        ) : (
          <>
            <label className="field">
              {t('Room name')}
              <input
                placeholder="Optional"
                maxLength={32}
                value={room}
                onChange={(e) => setRoom(e.target.value)}
              />
            </label>
            <label className="field">
              {t('People including you')}
              <input
                type="number"
                min={2}
                max={16}
                value={limit || ''}
                onChange={(e) => setLimit(Number(e.target.value))}
              />
            </label>
            <Choice
              label="Invite expires in"
              value={minutes}
              change={setMinutes}
              options={{ '10': '10 minutes', '60': '1 hour', '240': '4 hours', '1440': '24 hours' }}
            />
            <Choice label="Playback controls" value={mode} options={modes} change={setMode} />
            <Choice label="When buffering" value={policy} options={policies} change={setPolicy} />
            <label className="field">
              {t('Approve new participants')}
              <input type="checkbox" checked={approval} onChange={(e) => setApproval(e.target.checked)} />
            </label>
          </>
        )}
        <label className="field">
          {t('Direct connections only')}
          <input type="checkbox" checked={direct} onChange={(e) => setDirect(e.target.checked)} />
        </label>
        {!join && direct && (
          <p>
            {approval
              ? 'After verification, choose Share current video to stream the original.'
              : 'Enable approval to allow Direct Stream.'}
          </p>
        )}
        <p>
          Peers can see network addresses.{' '}
          {direct
            ? 'Some networks may block direct connections.'
            : 'iroh may use public relays for connection setup and encrypted traffic. Relays can see addresses and traffic timing.'}
        </p>
        <button
          className="small primary"
          disabled={busy || !name.trim() || (join ? !invite.trim() : limit < 2 || limit > 16)}
          onClick={() =>
            void run('watch_start', {
              config: {
                name: name.trim(),
                room: room.trim(),
                invite: join ? invite.trim() : '',
                limit,
                minutes: Number(minutes),
                direct,
                approval,
                mode,
                policy,
              },
            })
          }
        >
          <Users />
          {t(join ? 'Join room' : 'Create private room')}
        </button>
        {status}
      </div>
    );
  const b = v.board;
  const self = b.members.find((m) => m.id === v.id);
  const can = (bit: number) => v.host || (b.mode === 'Custom' && !!((self?.rights || 0) & bit));
  const code = v.code;
  return (
    <div className="watch">
      <div className="watch-state">
        <Users />
        <div>
          <strong>{b.room || 'Private room'}</strong>
          <p role="status">{v.state}</p>
        </div>
      </div>
      <button className="small" onClick={() => void run('watch_leave')}>
        <LogOut />
        {t(v.host ? 'Close room' : 'Leave room')}
      </button>
      {v.warning && <p role="alert">{v.warning}</p>}
      {status}
      {v.host && (
        <details className="generation" open>
          <summary>Private invitation</summary>
          {code ? (
            <>
              <p>Expires {new Date(v.expires * 1000).toLocaleString()} · share only with people you trust.</p>
              <input aria-label="Room code" readOnly value={code} onFocus={(e) => e.target.select()} />
              <div className="watch-actions">
                <button className="small" onClick={() => void copy('OpenPlayer Watch Together ' + code)}>
                  <Copy />
                  Copy invitation
                </button>
                <button className="small" onClick={() => void copy(code)}>
                  Copy room code
                </button>
                <button
                  className="small"
                  aria-label="Show QR code"
                  onClick={() =>
                    qr?.code === code
                      ? setQr(undefined)
                      : void api<string[]>('watch_qr')
                          .then((rows) => setQr({ rows, code }))
                          .catch((e) => setMessage(String(e)))
                  }
                >
                  <QrCode />
                </button>
              </div>
              {qr?.code === code && (
                <svg
                  role="img"
                  aria-label="Room QR"
                  shapeRendering="crispEdges"
                  viewBox={`-4 -4 ${qr.rows.length + 8} ${qr.rows.length + 8}`}
                  style={{ background: 'white', width: '100%' }}
                >
                  <path
                    fill="black"
                    d={qr.rows
                      .map((r, y) => [...r].map((v, x) => (v === '1' ? `M${x} ${y}h1v1h-1z` : '')).join(''))
                      .join('')}
                  />
                </svg>
              )}
            </>
          ) : (
            <p>Waiting for a network address or a fresh invitation.</p>
          )}
          <div className="watch-actions">
            <button className="small" onClick={() => cmd('Rotate')}>
              Regenerate
            </button>
            <button className="small" disabled={!code} onClick={() => cmd('Revoke')}>
              Revoke
            </button>
          </div>
        </details>
      )}
      {v.extra && v.host && v.extra.direct && v.extra.approval && (
        <section className="watch-state">
          <strong>{t('Direct stream · Original')}</strong>
          {v.extra.sharing ? (
            <>
              <p>{(v.extra.sent / 1048576).toFixed(1)} MiB sent · New video selections stop sharing.</p>
              <button className="small" onClick={() => cmd('Unshare')}>
                {t('Stop sharing')}
              </button>
            </>
          ) : (
            <>
              <p>
                Share the entire verified video with all current and future admitted members. They can save a
                copy. Share only what you have permission to send.
              </p>
              <p>
                {v.linked
                  ? 'Estimated upload per viewer · ' +
                    v.extra.mbps.toFixed(1) +
                    ' Mbps average. Peaks can be higher.'
                  : 'Open a local video and wait for verification.'}
              </p>
              <button
                className="small"
                disabled={!v.linked || generation == null}
                onClick={() => cmd({ Share: generation })}
              >
                {t('Share current video')}
              </button>
            </>
          )}
        </section>
      )}
      {v.extra?.available && !v.extra.receiving && (
        <section className="watch-state">
          <p>Only accept media from a trusted host. This replaces local playback.</p>
          <button className="small primary" onClick={() => void run('watch_receive')}>
            {t('Watch direct stream')}
          </button>
        </section>
      )}
      {v.extra?.receiving && <p>Receiving original quality · Direct</p>}
      <Conversation v={v} chat={chat} send={(text) => run('watch_action', { cmd: { Post: text } })} />
      {v.progress != null ? (
        <div>
          <progress max="100" value={v.progress} /> {v.progress}%{' '}
          <button className="small" onClick={() => cmd('Cancel')}>
            Cancel verification
          </button>
        </div>
      ) : (
        <div className="watch-actions">
          <button className="small" onClick={browse}>
            {t('Select your video')}
          </button>
          {loaded && !v.linked && !v.extra?.receiving && (
            <button className="small" onClick={() => cmd('Verify')}>
              {t('Verify current file')}
            </button>
          )}
          {v.host && v.state === 'Select proposed video' && (
            <button className="small" onClick={() => send('Replace')}>
              Keep current video
            </button>
          )}
          {!v.host && (can(8) || b.mode === 'Approval') && (
            <button className="small" onClick={() => send('Replace')}>
              Propose current file
            </button>
          )}
        </div>
      )}
      {!v.host && (
        <label className="field">
          Follow host’s embedded subtitles and delay
          <input type="checkbox" checked={v.follow} onChange={(e) => cmd({ Follow: e.target.checked })} />
        </label>
      )}
      {v.host && (
        <Choice label="Playback controls" value={b.mode} options={modes} change={(Mode) => send({ Mode })} />
      )}
      {can(32) && (
        <Choice
          label="When buffering"
          value={b.policy}
          options={policies}
          change={(Policy) => send({ Policy })}
        />
      )}
      <details open className="generation">
        <summary>Participants · {b.members.length}</summary>
        {b.members.map((m) => (
          <div className="watch-member" key={m.id}>
            <strong>
              {m.id === 0 && <Crown size={15} />} {m.name} {m.id === v.id ? ' · You' : ''}
            </strong>
            <p>
              {m.id === 0 ? 'Host · ' : ''}
              {m.buffering ? 'Buffering' : m.status}
              {m.path && ` · ${m.path} · ${m.rtt} ms`}
            </p>
            {m.id !== 0 && m.id !== v.id && (
              <>
                <div className="watch-actions">
                  {!m.approved && can(16) && (
                    <button className="small" onClick={() => send({ Admit: m.id })}>
                      Admit
                    </button>
                  )}
                  {can(32) && (
                    <button className="small" onClick={() => send({ Remove: m.id })}>
                      {m.approved ? 'Remove' : 'Decline'}
                    </button>
                  )}
                </div>
                {m.request && can(32) && (
                  <div className="watch-actions">
                    Request · {m.request}
                    <button className="small" onClick={() => send({ Decide: [m.id, true] })}>
                      Allow
                    </button>
                    <button className="small" onClick={() => send({ Decide: [m.id, false] })}>
                      Deny
                    </button>
                  </div>
                )}
                {v.host && b.mode === 'Custom' && m.approved && (
                  <details>
                    <summary>Permissions</summary>
                    {rights.map((name, i) => (
                      <label className="field" key={name}>
                        {name}
                        <input
                          type="checkbox"
                          checked={!!(m.rights & (1 << i))}
                          onChange={() => send({ Rights: [m.id, m.rights ^ (1 << i)] })}
                        />
                      </label>
                    ))}
                  </details>
                )}
              </>
            )}
          </div>
        ))}
      </details>
      <details className="generation">
        <summary>Connection details</summary>
        <p>
          Protocol {v.protocol} · video {b.media} · command {b.line.revision}
        </p>
        {!v.host && (
          <p>
            RTT {Math.round(v.rtt)} ms · jitter {Math.round(v.jitter)} ms · estimated delivery{' '}
            {Math.round(v.latency)} ms · drift {Math.round(v.drift)} ms · {v.correction} · retries{' '}
            {Math.max(0, v.attempt - 1)}
          </p>
        )}
        <p>{b.notice}</p>
      </details>
    </div>
  );
}
