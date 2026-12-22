//! Account-free control plane. Control, optional private room chat and authorized direct streams.
mod extra;
pub use extra::{Post, Summary};
mod media;
mod net;
mod room;
mod sync;
use media::{Proof, Scan};
pub use room::{Action, Board, Config, Mode, Policy};
use room::{Registry, clean};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fs::File,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Instant,
};
pub use sync::{Caption, Correction, Timeline};
use sync::{Clock, Follower};
use tokio_util::sync::CancellationToken;

type Shared = Arc<Mutex<Core>>;
pub struct Session {
    inner: Shared,
    stop: CancellationToken,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

#[derive(Serialize, Clone)]
pub struct View {
    pub extra: Summary,
    pub host: bool,
    pub id: u32,
    pub state: String,
    pub board: Board,
    pub code: Option<String>,
    pub expires: u64,
    pub progress: Option<u8>,
    pub rtt: f64,
    pub jitter: f64,
    pub latency: f64,
    pub drift: f64,
    pub correction: String,
    pub attempt: u64,
    pub follow: bool,
    pub warning: String,
    pub protocol: u8,
    pub linked: bool,
}
#[derive(Deserialize)]
pub enum Command {
    Post(String),
    Share(u64),
    Unshare,
    Verify,
    Cancel,
    Rotate,
    Revoke,
    Follow(bool),
    Send(Action),
}

pub struct Local {
    pub generation: u64,
    pub path: Option<PathBuf>,
    pub duration: f64,
    pub fps: f64,
    pub actual: Timeline,
    pub buffering: bool,
    pub seeking: bool,
}

struct Core {
    extra: extra::Extras,
    #[cfg(test)]
    interrupt: bool,
    acknowledged: Option<Proof>,
    config: Config,
    host: bool,
    begin: Instant,
    id: u32,
    board: Board,
    registry: Registry,
    token: Option<[u8; 32]>,
    expires: u64,
    room: [u8; 16],
    key: Option<[u8; 32]>,
    addr: Option<iroh::EndpointAddr>,
    state: String,
    warning: String,
    attempt: u64,
    connected: bool,
    queue: VecDeque<Action>,
    clock: Clock,
    follow: bool,
    follower: Follower,
    generation: Option<u64>,
    duration: f64,
    scan: Option<Scan>,
    proof: Option<Proof>,
    guard: Option<File>,
    verify: bool,
    failed: bool,
    applied: u64,
    last_seek: u64,
    linked: bool,
    restore: Option<f64>,
    last_rx: u64,
    buffering: bool,
}
impl Core {
    fn new(mut c: Config) -> Result<Self, String> {
        let host = c.invite.trim().is_empty();
        if !clean(&c.name)
            || (!c.room.is_empty() && !clean(&c.room))
            || !(2..=16).contains(&c.limit)
            || !(1..=1440).contains(&c.minutes)
        {
            return Err("Check the name, room size and invitation lifetime".into());
        }
        let mut room = random()?;
        let mut addr = None;
        let mut token = Some(random()?);
        if !host {
            let inv = net::decode(&c.invite, c.direct)?;
            addr = Some(inv.addr);
            room = inv.room;
            token = Some(inv.token);
            c.direct = inv.direct;
            c.invite.clear();
        }
        let mut board = Board::new(&c);
        if !host {
            board.members.clear();
        }
        Ok(Self {
            extra: Default::default(),
            #[cfg(test)]
            interrupt: false,
            acknowledged: None,
            host,
            room,
            token,
            addr,
            expires: net::wall() + c.minutes * 60,
            key: if host { Some(random()?) } else { None },
            begin: Instant::now(),
            id: if host { 0 } else { u32::MAX },
            config: c,
            board,
            registry: Registry::default(),
            state: "Connecting".into(),
            warning: String::new(),
            attempt: 0,
            connected: false,
            queue: VecDeque::new(),
            clock: Clock::default(),
            follow: false,
            follower: Follower::default(),
            generation: None,
            duration: 0.,
            scan: None,
            proof: None,
            guard: None,
            verify: host,
            failed: false,
            applied: 0,
            last_seek: 0,
            linked: false,
            restore: None,
            last_rx: 0,
            buffering: false,
        })
    }
    fn now(&self) -> u64 {
        self.begin.elapsed().as_millis() as u64
    }
    fn flush(&mut self) {
        self.linked = false;
        self.acknowledged = None;
        self.queue.clear();
        self.applied = 0;
        self.last_seek = 0;
        self.follower = Follower::default();
    }
    fn clear(&mut self) {
        self.extra.reset();
        self.flush();
        self.scan = None;
        self.proof = None;
        self.guard = None;
        self.failed = false;
    }
    fn available(&self) -> bool {
        self.connected && (self.host || self.now().saturating_sub(self.last_rx) < 2500)
    }
    fn send(&mut self, a: Action) -> Result<(), String> {
        if !self.available() {
            return Err("Waiting for the room to reconnect".into());
        }
        if self.host {
            return self.action(0, a, false);
        }
        if a.bit() <= 4
            && (self.board.mode == Mode::Host
                || self.board.mode == Mode::Custom
                    && self
                        .board
                        .find(self.id)
                        .is_none_or(|m| m.rights & a.bit() == 0))
        {
            return Err("Host permission required".into());
        }
        if self.queue.len() >= 8 {
            return Err("Waiting for the host".into());
        }
        self.queue.push_back(a);
        Ok(())
    }
    fn check_file(&mut self, local: &Local) {
        if self.generation != Some(local.generation) {
            let opening = self.generation.is_some();
            self.clear();
            self.generation = Some(local.generation);
            if opening {
                self.verify = true;
                if self.host {
                    // A host selecting the proposed file completes a delegated replacement.
                    self.replace(self.registry.proposed);
                }
            }
        }
        if let Some(job) = &mut self.scan
            && job.task.is_finished()
        {
            use std::task::{Context, Poll, Waker};
            match std::pin::Pin::new(&mut job.task).poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(Ok(Ok((proof, file)))) => {
                    self.proof = Some(proof);
                    self.guard = Some(file);
                }
                Poll::Ready(_) => self.failed = true,
                Poll::Pending => return,
            }
            self.scan = None;
        }
        self.duration = local.duration;
        if self.verify
            && self.scan.is_none()
            && self.proof.is_none()
            && local.duration > 0.
            && let (Some(key), Some(path)) = (self.key, local.path.clone())
        {
            self.scan = Some(Scan::start(path, self.duration, local.fps, key));
            self.verify = false;
        }
    }
    fn tick(&mut self, mut local: Local) -> Correction {
        let now = self.now();
        if self.extra.is_stream() && !self.extra.active(local.generation) {
            self.clear();
        }
        if self.extra.active(local.generation) {
            self.proof = self.extra.proof(local.duration);
        } else if local.path.is_none() && (self.proof.is_some() || self.scan.is_some()) {
            self.clear();
            if self.host {
                self.replace(None);
            }
        }
        self.buffering = local.buffering;
        self.check_file(&local);
        let mut out = Correction::default();
        if self.host {
            let host = &mut self.board.members[0];
            host.ready = self.proof.is_some()
                && (self.registry.proposed.is_none() || self.proof == self.registry.proposed);
            host.status = if host.ready {
                "Ready"
            } else if self.proof.is_some() {
                "Select proposed video"
            } else if self.scan.is_some() {
                "Verifying video"
            } else {
                "Select your video"
            }
            .into();
            host.buffering = local.buffering;
            if host.ready {
                self.registry.proposed = None;
            }
            if host.ready && !self.linked {
                local.actual.stamp = now;
                self.board.line = local.actual.clone();
                self.registry.intent = Some(!local.actual.paused);
            }
            if host.ready {
                self.ready_check(now);
            }
        }
        self.linked = self.available()
            && (self.host || self.acknowledged == self.proof)
            && self.proof.is_some()
            && self.board.find(self.id).is_some_and(|m| m.ready);
        if !self.linked {
            out.rate = self.restore.take();
            return out;
        }
        if self.host {
            let line = &mut self.board.line;
            if line.seek != self.last_seek {
                out.seek = Some(line.position);
                self.last_seek = line.seek;
            } else if !local.seeking {
                line.position = local.actual.position;
                if local.actual.ended && self.applied == line.revision {
                    line.ended = true;
                    line.paused = true;
                    self.registry.intent = Some(false);
                }
            }
            line.stamp = now;
            line.caption = local.actual.caption;
            if !line.ended && local.actual.paused != line.paused {
                out.paused = Some(line.paused);
            }
            if (local.actual.rate - line.rate).abs() > 0.0001 {
                out.rate = Some(line.rate);
            }
            self.applied = line.revision;
        } else {
            let mut target = self.board.line.clone();
            target.position = target.at(now as f64 + self.clock.offset).min(self.duration);
            out = self.follower.follow(
                now,
                &target,
                &local.actual,
                local.buffering || local.seeking,
            );
            self.restore = Some(target.rate);
            if self.follow && target.caption != local.actual.caption {
                out.caption = target.caption;
            }
        }
        out
    }
    fn view(&self) -> View {
        let state = if !self.available() {
            if self.connected {
                "Connection interrupted · local playback".into()
            } else {
                self.state.clone()
            }
        } else if self.failed {
            "Could not read video · retry verification".into()
        } else if self.scan.is_some() {
            "Verifying video".into()
        } else if self.linked {
            if self.board.holding {
                "Waiting for participants"
            } else if self.board.line.ended {
                "Ended"
            } else if self.follower.drift.abs() > 150. {
                "Synchronizing"
            } else if self.board.line.paused {
                "Ready"
            } else {
                "Watching together"
            }
            .into()
        } else {
            self.board
                .find(self.id)
                .map(|m| m.status.clone())
                .unwrap_or_else(|| self.state.clone())
        };
        View {
            extra: self.summary(),
            host: self.host,
            id: self.id,
            state,
            board: self.board.clone(),
            code: net::encode(self),
            expires: self.expires,
            progress: self.scan.as_ref().map(Scan::percent),
            rtt: self.clock.rtt,
            jitter: self.clock.jitter,
            latency: self.clock.latency,
            drift: self.follower.drift,
            correction: self.follower.activity.into(),
            attempt: self.attempt,
            follow: self.follow,
            warning: self.warning.clone(),
            protocol: 1,
            linked: self.linked,
        }
    }
}

fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| "System randomness unavailable")?;
    Ok(bytes)
}
impl Session {
    pub fn start(config: Config) -> Result<Self, String> {
        let inner = Arc::new(Mutex::new(Core::new(config)?));
        let stop = CancellationToken::new();
        tokio::spawn(net::run(inner.clone(), stop.clone()));
        Ok(Self { inner, stop })
    }
    pub fn view(&self) -> View {
        self.inner.lock().unwrap().view()
    }
    pub fn tick(&self, local: Local) -> Correction {
        self.inner.lock().unwrap().tick(local)
    }
    pub fn caption(&self, id: Option<i64>, language: &str, title: &str, delay: f64) -> Caption {
        let key = self.inner.lock().unwrap().key.unwrap_or_default();
        Caption {
            id,
            language: language
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                .take(32)
                .collect(),
            title: *blake3::keyed_hash(&key, title.as_bytes()).as_bytes(),
            delay,
        }
    }
    pub fn warn(&self, s: &str) {
        self.inner.lock().unwrap().warning = s.into();
    }
    pub fn restore(&self) -> Option<f64> {
        self.inner.lock().unwrap().restore
    }
    pub fn intercept(&self, action: Action) -> Result<bool, String> {
        let mut c = self.inner.lock().unwrap();
        if !c.linked || !c.available() {
            return Ok(false);
        }
        c.send(action)?;
        Ok(true)
    }
    pub fn command(&self, cmd: Command) -> Result<(), String> {
        let mut c = self.inner.lock().unwrap();
        c.warning.clear();
        if c.host && matches!(cmd, Command::Rotate | Command::Revoke) {
            let pending: Vec<u32> = c
                .board
                .members
                .iter()
                .filter(|m| !m.approved)
                .map(|m| m.id)
                .collect();
            for id in pending {
                c.remove(id, false);
            }
        }
        match cmd {
            Command::Post(text) => {
                let id = c.id;
                return c.post(id, text);
            }
            Command::Share(generation) => return c.share(generation),
            Command::Unshare if c.host => {
                c.extra.reset();
            }

            Command::Verify => {
                c.clear();
                c.verify = true;
            }
            Command::Cancel => {
                c.clear();
                c.verify = false;
            }
            Command::Rotate if c.host => {
                c.token = Some(random()?);
                c.expires = net::wall() + c.config.minutes * 60;
            }
            Command::Revoke if c.host => c.token = None,
            Command::Follow(v) => c.follow = v,
            Command::Send(a) => return c.send(a),
            _ => return Err("Only the host controls invitations".into()),
        }
        Ok(())
    }
    pub fn qr(&self) -> Result<Vec<String>, String> {
        let code = self.view().code.ok_or("No active invitation")?;
        let qr = qrcode::QrCode::new(code.as_bytes()).map_err(|_| "Invitation too large for QR")?;
        Ok((0..qr.width())
            .map(|y| {
                (0..qr.width())
                    .map(|x| {
                        if qr[(x, y)] == qrcode::Color::Dark {
                            '1'
                        } else {
                            '0'
                        }
                    })
                    .collect()
            })
            .collect())
    }
}

#[cfg(test)]
mod tests;
