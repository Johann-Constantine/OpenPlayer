use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use iroh::{
    Endpoint, EndpointAddr, RelayMode, TransportAddr,
    endpoint::{Connection, RecvStream, SendStream, presets},
};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::{
    sync::Semaphore,
    time::{Duration, sleep, timeout},
};

const ALPN: &[u8] = b"openplayer/watch/1";
const MAX: usize = 16384;
const DEADLINE: Duration = Duration::from_secs(6);
pub(crate) fn wall() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Invite {
    v: u8,
    pub room: [u8; 16],
    pub addr: EndpointAddr,
    pub token: [u8; 32],
    pub direct: bool,
    expires: u64,
}
pub(super) fn encode(c: &Core) -> Option<String> {
    if !c.host || wall() >= c.expires {
        return None;
    }
    let inv = Invite {
        v: 1,
        room: c.room,
        addr: c.addr.clone()?,
        token: c.token?,
        direct: c.config.direct,
        expires: c.expires,
    };
    Some(format!(
        "OP1.{}",
        B64.encode(serde_json::to_vec(&inv).ok()?)
    ))
}
pub(super) fn decode(input: &str, direct: bool) -> Result<Invite, String> {
    let error = "Invalid invitation · ask for a new room code";
    let code = input
        .trim()
        .strip_prefix("OpenPlayer Watch Together ")
        .unwrap_or(input.trim());
    if code.len() > 4096 {
        return Err(error.into());
    }
    let mut inv: Invite = serde_json::from_slice(
        &B64.decode(code.strip_prefix("OP1.").ok_or(error)?)
            .map_err(|_| error)?,
    )
    .map_err(|_| error)?;
    if inv.expires <= wall() {
        return Err("Invitation expired · ask the host to regenerate it".into());
    }
    if inv.v != 1
        || inv.addr.addrs.len() > 16
        || !inv.addr.addrs.iter().all(|a| match a {
            TransportAddr::Relay(url) => RelayMode::Default.relay_map().contains(url),
            TransportAddr::Ip(a) => {
                a.port() != 0
                    && !a.ip().is_unspecified()
                    && !a.ip().is_multicast()
                    && a.ip().to_canonical() != std::net::Ipv4Addr::BROADCAST
            }
            _ => false,
        })
    {
        return Err(error.into());
    }
    inv.direct |= direct;
    if inv.direct {
        inv.addr.addrs.retain(TransportAddr::is_ip);
    }
    if inv.addr.addrs.is_empty() {
        return Err("No usable route in invitation".into());
    }
    Ok(inv)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Poll {
    room: [u8; 16],
    token: [u8; 32],
    name: String,
    attempt: u64,
    seq: u64,
    media: u64,
    stamp: u64,
    rtt: u32,
    buffering: bool,
    proof: Option<Proof>,
    action: Option<Action>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    room: [u8; 16],
    attempt: u64,
    ack: u64,
    received: u64,
    sent: u64,
    id: u32,
    board: Option<Board>,
    key: Option<[u8; 32]>,
    message: String,
}
pub(super) async fn read<T: serde::de::DeserializeOwned>(stream: &mut RecvStream) -> Option<T> {
    let mut size = [0; 2];
    stream.read_exact(&mut size).await.ok()?;
    let n = u16::from_be_bytes(size) as usize;
    if !(2..=MAX).contains(&n) {
        return None;
    }
    let mut bytes = vec![0; n];
    stream.read_exact(&mut bytes).await.ok()?;
    serde_json::from_slice(&bytes).ok()
}
pub(super) async fn write<T: Serialize>(stream: &mut SendStream, value: &T) -> Option<()> {
    let mut bytes = serde_json::to_vec(value).ok()?;
    if bytes.len() > MAX {
        return None;
    }
    let len = (bytes.len() as u16).to_be_bytes();
    bytes.splice(..0, len);
    stream.write_all(&bytes).await.ok()
}
fn route(conn: &Connection) -> String {
    conn.paths()
        .iter()
        .find(|p| p.is_selected())
        .map_or(
            "Connecting",
            |p| if p.is_relay() { "Relay" } else { "Direct" },
        )
        .into()
}

impl Core {
    fn reject(&self, p: &Poll, reason: &str) -> Reply {
        Reply {
            room: self.room,
            attempt: p.attempt,
            ack: p.seq,
            received: self.now(),
            sent: self.now(),
            id: u32::MAX,
            board: None,
            key: None,
            message: reason.into(),
        }
    }
    fn respond(&mut self, peer: iroh::EndpointId, link: u64, path: String, p: Poll) -> Reply {
        let now = self.now();
        let reg = &mut self.registry;
        if p.room != self.room
            || !clean(&p.name)
            || reg.banned.contains(&peer)
            || p.attempt == 0
            || p.seq == 0
        {
            return self.reject(&p, "Access denied");
        }
        let seat = reg.seats.get(&peer);
        let admitted = seat.is_some_and(|s| self.board.find(s.id).is_some_and(|m| m.approved));
        if !admitted
            && (self
                .token
                .is_none_or(|token| blake3::Hash::from(token) != blake3::Hash::from(p.token))
                || wall() >= self.expires)
        {
            return self.reject(&p, "Invitation expired or revoked");
        }
        if seat.is_none() {
            if p.seq != 1 {
                return self.reject(&p, "Invalid sequence");
            }
            if self.board.members.len() >= self.config.limit || reg.banned.len() >= 256 {
                return self.reject(&p, "Room full or closed to new members");
            }
            reg.next += 1;
            reg.seats.insert(
                peer,
                room::Seat {
                    id: reg.next,
                    link,
                    seen: now,
                    stamp: 0,
                    seq: 0,
                    attempt: p.attempt,
                },
            );
            self.board.members.push(room::Member::new(
                reg.next,
                p.name.clone(),
                !self.config.approval,
            ));
            self.board.notify(format!("{} joined", p.name));
        }
        let seat = self.registry.seats.get_mut(&peer).unwrap();
        let id = seat.id;
        if seat.link != link {
            if p.attempt <= seat.attempt || p.seq != 1 {
                return self.reject(&p, "Stale connection");
            }
            seat.link = link;
            seat.attempt = p.attempt;
            seat.seq = 0;
            self.registry.pending.remove(&id);
            self.registry.proofs.remove(&id);
            self.board.member(id).unwrap().request = None;
        }
        if p.seq != seat.seq + 1 || p.attempt != seat.attempt {
            return self.reject(&p, "Invalid sequence");
        }
        if p.stamp < seat.stamp {
            return self.reject(&p, "Stale timestamp");
        }
        let stale = now.saturating_sub(seat.seen) > 2500;
        seat.stamp = p.stamp;
        seat.seq = p.seq;
        seat.seen = now;
        let fresh = p.media == self.board.media;
        let member = self.board.member(id).unwrap();
        member.rtt = p.rtt.min(60000);
        member.path = path;
        if !member.approved {
            let mut wait = self.reject(&p, "Waiting for approval");
            wait.id = id;
            return wait;
        }
        let proof = p.proof.filter(|_| fresh);
        if let Some(v) = proof {
            self.registry.proofs.insert(id, v);
        } else {
            self.registry.proofs.remove(&id);
        }
        let status = match (self.registry.proposed.or(self.proof), proof) {
            (_, None) => "Select your video",
            (None, Some(_)) => "Waiting for the host",
            (Some(a), Some(b)) => a.compare(&b),
        };
        member.ready = status == "Ready" && self.registry.proposed.is_none();
        member.buffering = member.ready && p.buffering;
        member.status = if member.buffering {
            "Buffering"
        } else {
            status
        }
        .into();
        let mut message = String::new();
        if let Some(action) = p.action {
            if !fresh {
                message = "The room changed video".into();
            } else if stale || p.seq == 1 {
                message = "Delayed command discarded".into();
            } else if let Err(error) = self.action(id, action, false) {
                message = error;
            }
        }
        let mut board = self.board.clone();
        // No timeline or embedded track metadata until the local file matches.
        if !board.find(id).is_some_and(|m| m.ready) {
            board.line = Timeline::default();
        }
        Reply {
            room: self.room,
            attempt: p.attempt,
            ack: p.seq,
            received: now,
            sent: self.now(),
            id,
            board: Some(board),
            key: self.key,
            message,
        }
    }
    fn sweep(&mut self) {
        let now = self.now();
        let mut remove = Vec::new();
        for seat in self.registry.seats.values() {
            let age = now.saturating_sub(seat.seen);
            if let Some(m) = self.board.member(seat.id) {
                if age > 120_000 || (!m.approved && age > 6000) {
                    remove.push(seat.id);
                } else if age > 3000 {
                    m.ready = false;
                    m.status = "Disconnected".into();
                    m.buffering = false;
                }
            }
        }
        for id in remove {
            self.remove(id, false);
        }
    }
    fn accept_reply(&mut self, r: Reply, seq: u64, start: u64) -> bool {
        let end = self.now();
        if end.saturating_sub(start) > 2500 {
            self.state = "Stale host snapshot".into();
            return false;
        }
        if r.attempt != self.attempt
            || r.room != self.room
            || r.ack != seq
            || r.sent < r.received
            || r.message.len() > 128
            || r.message.chars().any(char::is_control)
        {
            self.state = "Invalid host response".into();
            return false;
        }
        let Some(board) = r.board else {
            self.state = r.message;
            self.connected = false;
            return r.id != u32::MAX;
        };
        if !board.valid()
            || !board.find(r.id).is_some_and(|m| m.approved)
            || r.id == 0
            || r.key.is_none()
            || self.key.is_some()
                && (self.key != r.key
                    || board.media < self.board.media
                    || board.media == self.board.media
                        && board.line.revision < self.board.line.revision
                        && board.find(r.id).is_some_and(|m| m.ready))
        {
            self.state = "Invalid room snapshot".into();
            return false;
        }
        if self.board.media != board.media {
            self.flush();
        }
        self.clock.observe(start, r.received, r.sent, end);
        self.connected = true;
        self.id = r.id;
        self.key = r.key;
        self.board = board;
        self.last_rx = end;
        self.state = "Connected".into();
        if !r.message.is_empty() {
            self.warning = r.message;
        }
        true
    }
}
async fn serve(core: Shared, conn: Connection, link: u64) -> Option<()> {
    let (tx, rx) = timeout(DEADLINE, conn.accept_bi()).await.ok()?.ok()?;
    tokio::select! {
        _ = extra::serve(core.clone(),conn.clone(),link)=>None,
        result=control(core,conn,link,tx,rx)=>result
    }
}
async fn control(
    core: Shared,
    conn: Connection,
    link: u64,
    mut tx: SendStream,
    mut rx: RecvStream,
) -> Option<()> {
    let peer = conn.remote_id();
    loop {
        let poll = timeout(DEADLINE, read::<Poll>(&mut rx)).await.ok()??;
        let reply = core.lock().unwrap().respond(peer, link, route(&conn), poll);
        timeout(DEADLINE, write(&mut tx, &reply)).await.ok()??;
        if reply.id == u32::MAX {
            tx.finish().ok()?;
            let _ = timeout(DEADLINE, tx.stopped()).await;
            return None;
        }
        sleep(Duration::from_millis(60)).await;
    }
}
fn update_address(core: &Shared, mut addr: EndpointAddr) {
    let mut c = core.lock().unwrap();
    c.sweep();
    if addr.addrs.len() > 16 {
        let mut left = 14;
        addr.addrs.retain(|a| {
            if a.is_relay() {
                true
            } else if left > 0 {
                left -= 1;
                true
            } else {
                false
            }
        });
    }
    let relay = addr.addrs.iter().any(TransportAddr::is_relay);
    // Give the relay time to register before exposing a LAN-only code.
    if !addr.addrs.is_empty() && (relay || c.config.direct || c.now() > 6000) {
        const WARN: &str = "No relay route yet. This code may work only on your local network.";
        if !relay && !c.config.direct && c.warning.is_empty() {
            c.warning = WARN.into();
        }
        if relay && c.warning == WARN {
            c.warning.clear();
        }
        c.addr = Some(addr);
        c.connected = true;
        c.state = "Connected".into();
    }
}

fn closed_with(conn: &Connection, reason: &[u8]) -> bool {
    matches!(conn.close_reason(), Some(iroh::endpoint::ConnectionError::ApplicationClosed(ref e)) if e.reason.as_ref()==reason)
}

async fn accept_peer(
    core: Shared,
    incoming: iroh::endpoint::Incoming,
    link: u64,
    cancel: CancellationToken,
) {
    let Ok(Ok(conn)) = timeout(DEADLINE, async { incoming.await }).await else {
        return;
    };
    tokio::select! {
        _ = cancel.cancelled() => conn.close(0u32.into(), b"closed"),
        _ = serve(core.clone(), conn.clone(), link) => {}
    }
    if closed_with(&conn, b"left") {
        let mut c = core.lock().unwrap();
        if let Some(id) = c
            .registry
            .seats
            .get(&conn.remote_id())
            .filter(|s| s.link == link)
            .map(|s| s.id)
        {
            c.remove(id, false);
        }
    }
}

async fn host(core: Shared, ep: &Endpoint, cancel: CancellationToken) {
    let permits = Arc::new(Semaphore::new(32));
    let mut timer = tokio::time::interval(Duration::from_millis(500));
    let mut link = 0u64;
    loop {
        let incoming = tokio::select! {
            _ = timer.tick() => {update_address(&core, ep.addr()); continue;}
            incoming = ep.accept() => incoming,
        };
        let Some(incoming) = incoming else {
            return;
        };
        let Ok(permit) = permits.clone().try_acquire_owned() else {
            incoming.refuse();
            continue;
        };
        let shared = core.clone();
        let closed = cancel.clone();
        link += 1;
        tokio::spawn(async move {
            let _permit = permit;
            accept_peer(shared, incoming, link, closed).await;
        });
    }
}
async fn exchange(core: &Shared, conn: &Connection) -> Option<()> {
    let (mut tx, mut rx) = timeout(DEADLINE, conn.open_bi()).await.ok()?.ok()?;
    for seq in 1.. {
        let p = {
            let mut c = core.lock().unwrap();

            #[cfg(test)]
            if std::mem::take(&mut c.interrupt) {
                conn.close(1u32.into(), b"interrupted");
                return None;
            }
            Poll {
                room: c.room,
                token: c.token?,
                name: c.config.name.clone(),
                attempt: c.attempt,
                seq,
                media: c.board.media,
                stamp: c.now(),
                rtt: c.clock.rtt as u32,
                buffering: c.buffering,
                proof: c.proof,
                action: c.queue.pop_front(),
            }
        };
        let r = timeout(DEADLINE, async {
            write(&mut tx, &p).await?;
            read::<Reply>(&mut rx).await
        })
        .await
        .ok()??;
        {
            let mut c = core.lock().unwrap();
            if c.now().saturating_sub(p.stamp) > 2500 {
                return None;
            }
            if !c.accept_reply(r, seq, p.stamp) {
                return Some(());
            }
            if c.board.media == p.media && c.connected {
                c.acknowledged = p.proof;
            }
        }
        sleep(Duration::from_millis(100)).await;
    }
    None
}
async fn guest(core: Shared, ep: &Endpoint, cancel: CancellationToken) {
    let addr = core.lock().unwrap().addr.clone().unwrap();
    let mut errors = 0;
    loop {
        {
            let mut c = core.lock().unwrap();
            c.attempt += 1;
            c.clock = Clock::default();
        }
        if let Ok(Ok(conn)) = timeout(Duration::from_secs(12), ep.connect(addr.clone(), ALPN)).await
        {
            let rejected = tokio::select! {
                biased;
                _ = cancel.cancelled() => {conn.close(0u32.into(), b"left"); return;}
                result = async{
                    let extra=extra::follow(core.clone(),conn.clone());
                    let control=exchange(&core,&conn);
                    tokio::pin!(control);
                    tokio::select!{
                        result=&mut control=>result,
                        _=extra=>control.await
                    }
                } => result.is_some(),
            };
            let closed = closed_with(&conn, b"closed");
            let mut c = core.lock().unwrap();
            if c.connected {
                errors = 0;
            }
            c.connected = false;
            c.extra.disconnect();
            c.flush();
            if rejected || closed {
                if closed {
                    c.state = "Room closed".into();
                }
                c.clear();
                break;
            }
            // Revalidate timing and file after losing the authenticated stream.
            if c.proof.is_some() {
                let locked = cfg!(windows)
                    && c.guard
                        .as_ref()
                        .is_some_and(|f| f.metadata().is_ok_and(|m| m.len() > 0));
                if !locked {
                    c.clear();
                    c.verify = true;
                }
            }
        }
        errors += 1;
        if errors > 10 {
            let mut c = core.lock().unwrap();
            c.state = "Connection timed out · leave and try a fresh invitation".into();
            c.clear();
            break;
        }
        core.lock().unwrap().state = format!("Reconnecting · attempt {errors} of 10");
        sleep(Duration::from_millis((250u64 << errors.min(5)).min(5000))).await;
    }
}
pub(super) async fn run(core: Shared, stop: CancellationToken) {
    let (is_host, direct) = {
        let c = core.lock().unwrap();
        (c.host, c.config.direct)
    };
    let builder = Endpoint::builder(presets::Minimal)
        .relay_mode(if direct {
            RelayMode::Disabled
        } else {
            RelayMode::Default
        })
        .alpns(if is_host { vec![ALPN.to_vec()] } else { vec![] });
    let bound = tokio::select! {
        _ = stop.cancelled() => return,
        result = timeout(DEADLINE,builder.bind()) => result,
    };
    let Ok(Ok(ep)) = bound else {
        core.lock().unwrap().state = "Could not bind network socket · leave and retry".into();
        return;
    };
    let service = async {
        if is_host {
            host(core.clone(), &ep, stop.clone()).await;
        } else {
            guest(core.clone(), &ep, stop.clone()).await;
        }
    };
    // Give active links an opportunity to send the explicit close reason.
    tokio::select! {
        _ = async { stop.cancelled().await; sleep(Duration::from_millis(120)).await; } => {},
        _ = service => {}
    }
    ep.close().await;
}

#[cfg(test)]
mod checks {
    use super::*;
    #[test]
    fn expired_duplicated_delayed_or_out_of_order() {
        let mut c = Core::new(crate::tests::config("H", "")).unwrap();
        let peer = iroh::SecretKey::generate().public();
        let room = c.room;
        let token = c.token.unwrap();
        let packet = |attempt, seq| Poll {
            room,
            token,
            name: "guest".into(),
            attempt,
            seq,
            media: 1,
            stamp: 0,
            rtt: 0,
            buffering: false,
            proof: None,
            action: None,
        };
        c.expires = wall() - 1;
        assert!(
            c.respond(peer, 1, String::new(), packet(1, 1))
                .board
                .is_none()
        );
        c.expires = wall() + 60;
        assert!(
            c.respond(peer, 1, String::new(), packet(1, 1))
                .board
                .is_some()
        );
        for seq in [1, 3, 0] {
            assert!(
                c.respond(peer, 1, String::new(), packet(1, seq))
                    .board
                    .is_none()
            );
        }
        assert!(
            c.respond(peer, 2, String::new(), packet(2, 1))
                .board
                .is_some()
        );
        assert!(
            c.respond(peer, 1, String::new(), packet(1, 2))
                .board
                .is_none()
        );
        c.replace(None);
        let mut old = packet(2, 2);
        old.action = Some(Action::Pause(false));
        assert!(
            c.respond(peer, 2, String::new(), old)
                .message
                .contains("changed")
        );
        assert!(c.board.line.paused);
        assert!(!clean("a\u{202e}b"));
        assert!(decode(&"x".repeat(MAX), true).is_err());
        let data = serde_json::to_string(&packet(1, 1)).unwrap();
        assert!(
            serde_json::from_str::<Poll>(&data.replacen('{', "{\"path\":\"abc\",", 1)).is_err()
        );
    }
}
