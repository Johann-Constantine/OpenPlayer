//! Optional QUIC streams on the authenticated room connection. Control never
//! waits on a media read. The guest gives mpv a temporary local range URL.
use super::*;
use iroh::endpoint::Connection;
use std::{
    collections::HashMap,
    io::{Read, Seek, SeekFrom},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::{sleep, timeout},
};
const BLOCK: u64 = 1024 * 1024;
const WAIT: Duration = Duration::from_secs(6);

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Post {
    pub seq: u64,
    pub sender: u32,
    pub name: String,
    pub time: u64,
    pub text: String,
}
fn safe(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= 480
        && !s.chars().any(|c| {
            c.is_control() || matches!(c,'<'|'>'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Offer {
    id: [u8; 16],
    media: u64,
    size: u64,
    proof: Proof,
}
struct Source {
    offer: Offer,
    file: Arc<Mutex<File>>,
}
struct Receiving {
    generation: u64,
    id: [u8; 16],
    stop: CancellationToken,
}
impl Drop for Receiving {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}
#[derive(Default)]
pub(super) struct Extras {
    posts: VecDeque<Post>,
    latest: u64,
    last: HashMap<u32, u64>,
    pending: Option<String>,
    source: Option<Source>,
    offer: Option<Offer>,
    connection: Option<Connection>,
    receiving: Option<Receiving>,
    sent: u64,
    enabled: bool,
}
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub direct: bool,
    pub approval: bool,
    pub enabled: bool,
    pub last: Option<Post>,
    pub sharing: bool,
    pub sent: u64,
    pub available: bool,
    pub receiving: bool,
    pub mbps: f64,
}
impl Extras {
    fn store(&mut self, p: Post) {
        self.latest = p.seq;
        if self.posts.len() == 80 {
            self.posts.pop_front();
        }
        self.posts.push_back(p);
    }
    pub(super) fn reset(&mut self) {
        self.source = None;
        self.receiving = None;
        self.sent = 0;
    }
    pub(super) fn disconnect(&mut self) {
        self.connection = None;
        self.enabled = false;
        self.pending = None;
        self.offer = None;
    }
    pub(super) fn proof(&self, duration: f64) -> Option<Proof> {
        self.offer
            .filter(|o| duration > 0. && (duration * 1000. - o.proof.duration as f64).abs() <= 250.)
            .map(|o| o.proof)
    }
    pub(super) fn active(&self, generation: u64) -> bool {
        self.receiving
            .as_ref()
            .is_some_and(|r| r.generation == generation && self.offer.is_some_and(|o| o.id == r.id))
    }
    pub(super) fn is_stream(&self) -> bool {
        self.receiving.is_some()
    }
}

impl Core {
    pub(super) fn summary(&self) -> Summary {
        let e = &self.extra;
        Summary {
            direct: self.config.direct,
            approval: self.config.approval,
            enabled: self.host || e.enabled,
            last: e.posts.back().cloned(),
            sharing: e.source.is_some(),
            sent: e.sent,
            available: e.offer.is_some() && self.available(),
            receiving: e.is_stream(),
            mbps: if self.host && self.duration > 0. {
                self.guard
                    .as_ref()
                    .and_then(|f| f.metadata().ok())
                    .map_or(0., |m| m.len() as f64 * 8. / self.duration / 1e6)
            } else {
                0.
            },
        }
    }
    pub(super) fn post(&mut self, id: u32, text: String) -> Result<(), String> {
        let text = text.trim();
        if !self.available() || (!self.host && !self.extra.enabled) || !safe(text) {
            return Err(
                "Chat requires a connected Beta 2 room and plain text up to 480 bytes".into(),
            );
        }
        let name = self
            .board
            .find(id)
            .filter(|m| m.approved)
            .ok_or("Approval required")?
            .name
            .clone();
        let now = self.now();
        if self
            .extra
            .last
            .get(&id)
            .is_some_and(|last| now.saturating_sub(*last) < 600)
            || self.extra.pending.is_some()
        {
            return Err("Wait a moment before sending again".into());
        }
        self.extra.last.retain(|_, v| now.saturating_sub(*v) < 600);
        self.extra.last.insert(id, now);
        if self.host {
            self.extra.store(Post {
                sender: id,
                seq: self.extra.latest + 1,
                time: net::wall(),
                name,
                text: text.into(),
            });
        } else {
            self.extra.pending = Some(text.into())
        }
        Ok(())
    }
    pub(super) fn share(&mut self, generation: u64) -> Result<(), String> {
        if !self.host
            || !self.config.direct
            || !self.config.approval
            || !self.linked
            || self.generation != Some(generation)
        {
            return Err(
                "Use a direct-only room with approval and verify the current video first".into(),
            );
        }
        let file = self
            .guard
            .as_ref()
            .ok_or("Verify the current video first")?
            .try_clone()
            .map_err(|_| "Video unavailable")?;
        let size = file.metadata().map_err(|_| "Video unavailable")?.len();
        let offer = Offer {
            id: random()?,
            media: self.board.media,
            size,
            proof: self.proof.ok_or("Verify the current video")?,
        };
        self.extra.sent = 0;
        self.extra.source = Some(Source {
            offer,
            file: Arc::new(Mutex::new(file)),
        });
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
enum Request {
    Feed { since: u64, text: Option<String> },
    Block { id: [u8; 16], start: u64 },
}
#[derive(Serialize, Deserialize)]
struct Feed {
    posts: Vec<Post>,
    offer: Option<Offer>,
    rejected: bool,
}

fn authorized(c: &Core, conn: &Connection, link: u64) -> Option<u32> {
    let seat = c.registry.seats.get(&conn.remote_id())?;
    (seat.link == link
        && c.now().saturating_sub(seat.seen) < 2500
        && c.board.find(seat.id)?.approved)
        .then_some(seat.id)
}

async fn respond(
    core: Shared,
    conn: Connection,
    link: u64,
    mut tx: iroh::endpoint::SendStream,
    mut rx: iroh::endpoint::RecvStream,
) -> Option<()> {
    match net::read::<Request>(&mut rx).await? {
        Request::Feed { since, text } => {
            let feed = {
                let mut c = core.lock().ok()?;
                let id = authorized(&c, &conn, link)?;
                let rejected = text.is_some_and(|s| c.post(id, s).is_err());
                Feed {
                    posts: c
                        .extra
                        .posts
                        .iter()
                        .filter(|m| m.seq > since)
                        .take(10)
                        .cloned()
                        .collect(),
                    offer: c.extra.source.as_ref().map(|s| s.offer),
                    rejected,
                }
            };
            net::write(&mut tx, &feed).await?;
        }
        Request::Block { id, start } => {
            let (file, n) = {
                let c = core.lock().ok()?;
                authorized(&c, &conn, link)?;
                let source = c.extra.source.as_ref()?;
                if !c.config.direct
                    || source.offer.id != id
                    || source.offer.media != c.board.media
                    || start >= source.offer.size
                {
                    return None;
                }
                (
                    source.file.clone(),
                    (source.offer.size - start).min(BLOCK) as usize,
                )
            };
            let data = tokio::task::spawn_blocking(move || {
                // Windows duplicated handles share a cursor. Serialize seek + read.
                let mut f = file.lock().ok()?;
                let mut bytes = vec![0; n];
                f.seek(SeekFrom::Start(start)).ok()?;
                f.read_exact(&mut bytes).ok()?;
                Some(bytes)
            })
            .await
            .ok()??;
            {
                let mut c = core.lock().ok()?;
                authorized(&c, &conn, link)?;
                if c.extra.source.as_ref()?.offer.id != id {
                    return None;
                }
                c.extra.sent = c.extra.sent.saturating_add(n as u64);
            }
            tx.write_all(&data).await.ok()?;
        }
    }
    tx.finish().ok()?;
    Some(())
}

pub(super) async fn serve(core: Shared, conn: Connection, link: u64) {
    let mut tasks = tokio::task::JoinSet::new();
    loop {
        while tasks.try_join_next().is_some() {}
        if tasks.len() >= 4 {
            tasks.join_next().await;
            continue;
        }
        let Ok((tx, rx)) = conn.accept_bi().await else {
            return;
        };
        let job = respond(core.clone(), conn.clone(), link, tx, rx);
        tasks.spawn(async move {
            let _ = timeout(WAIT, job).await;
        });
    }
}

pub(super) async fn follow(core: Shared, conn: Connection) {
    loop {
        sleep(Duration::from_millis(550)).await;
        let request = {
            let Ok(mut c) = core.lock() else { return };
            if !c.available() {
                continue;
            }
            Request::Feed {
                since: c.extra.latest,
                text: c.extra.pending.take(),
            }
        };
        let Ok(Some(feed)) = timeout(WAIT, async {
            let (mut tx, mut rx) = conn.open_bi().await.ok()?;
            net::write(&mut tx, &request).await?;
            tx.finish().ok()?;
            net::read::<Feed>(&mut rx).await
        })
        .await
        else {
            // Beta 1 hosts only service the original control stream.
            core.lock().unwrap().extra.disconnect();
            return;
        };
        let mut c = core.lock().unwrap();
        for p in feed.posts {
            if p.seq > c.extra.latest && safe(&p.text) && clean(&p.name) && p.time < 100_000_000_000
            {
                c.extra.store(p);
            }
        }
        c.extra.enabled = true;
        c.extra.connection = Some(conn.clone());
        c.extra.offer = feed.offer.filter(|o| {
            c.config.direct && o.media == c.board.media && o.size > 0 && o.size <= 1 << 44
        });
        if feed.rejected {
            c.warning = "Chat message declined".into()
        }
    }
}

impl Session {
    pub fn messages(&self) -> Vec<Post> {
        self.inner
            .lock()
            .unwrap()
            .extra
            .posts
            .iter()
            .cloned()
            .collect()
    }
    pub fn receiving(&self, generation: u64) -> bool {
        self.inner
            .lock()
            .unwrap()
            .extra
            .receiving
            .as_ref()
            .is_some_and(|r| r.generation == generation)
    }
    pub fn receive(&self, load: impl FnOnce(&str) -> Result<u64, String>) -> Result<(), String> {
        let offer = {
            let c = self.inner.lock().unwrap();
            c.extra
                .offer
                .filter(|_| !c.host && c.config.direct && c.available())
                .ok_or("No direct stream available")?
        };
        let err = |_| "Could not start the local media reader".to_string();
        let socket = std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(err)?;
        socket.set_nonblocking(true).map_err(err)?;
        let addr = socket.local_addr().map_err(err)?.to_string();
        let listener = TcpListener::from_std(socket).map_err(err)?;
        let path = format!("/{:032x}", u128::from_be_bytes(random()?));
        let stop = self.stop.child_token();
        let core = self.inner.clone();
        let close = stop.clone();
        let url = format!("http://{addr}{path}");
        tokio::spawn(async move {
            let mut tasks = tokio::task::JoinSet::new();
            loop {
                tokio::select! {
                    _=close.cancelled()=>break,
                    _=tasks.join_next(),if !tasks.is_empty()=>{},
                    result=listener.accept(),if tasks.len()<6=>{
                        let Ok((tcp,_))=result else{break};
                        let job=http(core.clone(),tcp,addr.clone(),path.clone(),offer);
                        tasks.spawn(job);
                    }
                }
            }
        });
        let generation = load(&url).inspect_err(|_| stop.cancel())?;
        let mut c = self.inner.lock().unwrap();
        c.clear();
        c.generation = Some(generation);
        c.extra.receiving = Some(Receiving {
            generation,
            id: offer.id,
            stop,
        });
        c.verify = false;
        Ok(())
    }
}

async fn http(
    core: Shared,
    mut tcp: TcpStream,
    addr: String,
    path: String,
    offer: Offer,
) -> Option<()> {
    let mut header = [0; 8192];
    let count = timeout(WAIT, async {
        let mut n = 0;
        loop {
            let read = tcp.read(&mut header[n..]).await.ok()?;
            if read == 0 {
                return None;
            }
            n += read;
            if header[..n].ends_with(b"\r\n\r\n") {
                return Some(n);
            }
        }
    })
    .await
    .ok()??;
    let mut lines = std::str::from_utf8(&header[..count]).ok()?.lines();
    let mut parts = lines.next()?.split_whitespace();
    let method = parts.next()?;
    if !matches!(method, "GET" | "HEAD") || parts.next()? != path {
        return None;
    }
    let mut host = false;
    let mut range = None;
    for line in lines.filter(|s| !s.is_empty()) {
        let (k, v) = line.split_once(':')?;
        match k.trim().to_ascii_lowercase().as_str() {
            "host" if !host && v.trim() == addr => host = true,
            "range" if range.is_none() => {
                range = Some(v.trim().strip_prefix("bytes=")?.split_once('-')?)
            }
            "range" | "host" | "origin" | "transfer-encoding" | "upgrade" => return None,
            _ => {}
        }
    }
    if !host {
        return None;
    }
    let mut start = 0;
    let mut end = offer.size - 1;
    let mut status = "200 OK";
    let mut content = String::new();
    if let Some((a, b)) = range {
        start = a.parse::<u64>().ok()?;
        if !b.is_empty() {
            end = end.min(b.parse().ok()?);
        }
        if start > end {
            return None;
        }
        status = "206 Partial Content";
        content = format!("Content-Range: bytes {start}-{end}/{}\r\n", offer.size);
    }
    tcp.write_all(format!("HTTP/1.1 {status}\r\nConnection: close\r\nCache-Control: no-store\r\nAccept-Ranges: bytes\r\nContent-Type: application/octet-stream\r\n{content}Content-Length: {}\r\n\r\n",end-start+1).as_bytes()).await.ok()?;
    if method == "HEAD" {
        return Some(());
    }
    while start <= end {
        let conn = {
            let c = core.lock().ok()?;
            if !c.available() || c.extra.offer?.id != offer.id {
                return None;
            }
            c.extra.connection.clone()?
        };
        let n = (offer.size - start).min(BLOCK) as usize;
        let mut data = vec![0; n];
        timeout(Duration::from_secs(20), async {
            let (mut tx, mut rx) = conn.open_bi().await.ok()?;
            net::write(
                &mut tx,
                &Request::Block {
                    id: offer.id,
                    start,
                },
            )
            .await?;
            tx.finish().ok()?;
            rx.read_exact(&mut data).await.ok()
        })
        .await
        .ok()??;
        let n = n.min((end - start + 1) as usize);
        timeout(Duration::from_secs(30), tcp.write_all(&data[..n]))
            .await
            .ok()?
            .ok()?;
        start += n as u64;
    }
    Some(())
}
