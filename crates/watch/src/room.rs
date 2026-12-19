use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub enum Mode {
    Host,
    Everyone,
    Approval,
    Custom,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub enum Policy {
    Wait,
    Continue,
    Decide,
}

#[derive(Clone, Deserialize)]
pub struct Config {
    pub name: String,
    #[serde(default)]
    pub room: String,
    pub direct: bool,
    pub limit: usize,
    pub approval: bool,
    pub mode: Mode,
    pub policy: Policy,
    pub minutes: u64,
    pub invite: String,
}

pub fn clean(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= 80
        && !s.chars().any(|c| {
            c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'/'|'\\')
        })
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub enum Action {
    Pause(bool),
    Seek(f64),
    Speed(f64),
    Replace,
    Admit(u32),
    Remove(u32),
    Decide(u32, bool),
    Rights(u32, u8),
    Policy(Policy),
    Mode(Mode),
}
impl Action {
    pub fn bit(&self) -> u8 {
        match self {
            Self::Pause(_) => 1,
            Self::Seek(_) => 2,
            Self::Speed(_) => 4,
            Self::Replace => 8,
            Self::Admit(_) => 16,
            _ => 32,
        }
    }
    pub fn description(&self) -> String {
        match self {
            Self::Pause(true) => "paused playback".into(),
            Self::Pause(false) => "resumed playback".into(),
            Self::Seek(pos) => format!("jumped to {pos:.1} s"),
            Self::Speed(speed) => format!("set speed to {speed:.2}×"),
            Self::Replace => "requested a new video".into(),
            _ => "updated the room".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub id: u32,
    pub name: String,
    pub rights: u8,
    pub approved: bool,
    pub status: String,
    pub ready: bool,
    pub buffering: bool,
    pub rtt: u32,
    pub path: String,
    pub request: Option<String>,
}
impl Member {
    pub(crate) fn new(id: u32, name: String, approved: bool) -> Self {
        Self {
            id,
            name,
            rights: if id == 0 { 63 } else { 0 },
            approved,
            status: if approved {
                "Select your video"
            } else {
                "Waiting for approval"
            }
            .into(),
            ready: false,
            buffering: false,
            rtt: 0,
            path: String::new(),
            request: None,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    pub room: String,
    pub mode: Mode,
    pub policy: Policy,
    pub members: Vec<Member>,
    pub media: u64,
    pub line: Timeline,
    pub notice: String,
    pub holding: bool,
    pub event: u64,
}
impl Board {
    pub fn new(c: &Config) -> Self {
        Self {
            room: c.room.clone(),
            mode: c.mode.clone(),
            policy: c.policy.clone(),
            members: vec![Member::new(0, c.name.clone(), true)],
            media: 1,
            line: Timeline::default(),
            notice: String::new(),
            holding: false,
            event: 0,
        }
    }
    pub fn find(&self, id: u32) -> Option<&Member> {
        self.members.iter().find(|p| p.id == id)
    }
    pub fn member(&mut self, id: u32) -> Option<&mut Member> {
        self.members.iter_mut().find(|p| p.id == id)
    }
    pub fn valid(&self) -> bool {
        self.members.len() <= 16
            && self.members.first().is_some_and(|m| m.id == 0)
            && self.members.iter().all(|m| {
                clean(&m.name)
                    && clean(&m.status)
                    && m.rights <= 63
                    && matches!(m.path.as_str(), "" | "Direct" | "Relay" | "Connecting")
                    && m.request.as_ref().is_none_or(|s| clean(s))
            })
            && (self.room.is_empty() || clean(&self.room))
            && self.line.valid()
            && self.notice.len() <= 192
            && !self.notice.chars().any(char::is_control)
    }
    pub fn notify(&mut self, text: String) {
        self.event += 1;
        self.notice = text;
    }
}
pub(crate) struct Seat {
    pub id: u32,
    pub link: u64,
    pub seen: u64,
    pub stamp: u64,
    pub seq: u64,
    pub attempt: u64,
}
#[derive(Default)]
pub(crate) struct Registry {
    pub next: u32,
    pub seats: HashMap<iroh::EndpointId, Seat>,
    pub banned: HashSet<iroh::EndpointId>,
    pub pending: HashMap<u32, Action>,
    pub waiting: Option<u64>,
    pub intent: Option<bool>,
    pub proposed: Option<Proof>,
    pub proofs: HashMap<u32, Proof>,
}
impl Core {
    pub(crate) fn replace(&mut self, proposed: Option<Proof>) {
        self.board.media += 1;
        self.board.line = Timeline::default();
        self.registry.proposed = proposed;
        self.registry.pending.clear();
        self.registry.proofs.clear();
        self.registry.waiting = None;
        self.registry.intent = None;
        self.board.holding = false;
        self.flush();
        for m in &mut self.board.members {
            m.ready = false;
            m.buffering = false;
            m.request = None;
            if m.approved {
                m.status = "Select your video".into();
            }
        }
    }
    pub(crate) fn remove(&mut self, id: u32, ban: bool) {
        if id == 0 {
            return;
        }
        self.board.members.retain(|m| m.id != id);
        let reg = &mut self.registry;
        reg.pending.remove(&id);
        reg.proofs.remove(&id);
        reg.seats.retain(|peer, s| {
            if s.id != id {
                return true;
            }
            if ban {
                reg.banned.insert(*peer);
            }
            false
        });
    }
    pub(crate) fn action(&mut self, id: u32, action: Action, granted: bool) -> Result<(), String> {
        use Action::*;
        let m = self
            .board
            .find(id)
            .filter(|m| m.approved)
            .ok_or("Not admitted")?;
        let name = m.name.clone();
        let bit = action.bit();
        if bit <= 4 && !m.ready {
            return Err("Verify a matching video first".into());
        }
        if matches!(action,Seek(p) if !(0.0..=self.duration).contains(&p))
            || matches!(action,Speed(s) if !(0.25..=4.).contains(&s))
        {
            return Err("Invalid playback value".into());
        }
        if id != 0 && !granted {
            match self.board.mode {
                room::Mode::Everyone if bit <= 4 => {}
                room::Mode::Custom if m.rights & bit != 0 => {}
                room::Mode::Approval if bit <= 8 => {
                    self.board.member(id).unwrap().request = Some(action.description());
                    self.registry.pending.insert(id, action);
                    self.board
                        .notify(format!("{name} requested a playback change"));
                    return Ok(());
                }
                _ => return Err("Host permission required".into()),
            }
        }
        let description = action.description();
        match action {
            Pause(value) => {
                self.registry.intent = Some(!value);
                if !value
                    && self.board.policy == room::Policy::Wait
                    && self.board.members.iter().any(|m| m.approved && !m.ready)
                {
                    self.board.holding = true;
                }
                if !value && self.board.line.ended {
                    self.board.line.position = 0.;
                    self.board.line.seek += 1;
                    self.board.line.ended = false;
                }
                self.board.line.paused = value || self.board.holding;
            }
            Seek(pos) => {
                self.board.line.position = pos;
                self.board.line.ended = false;
                self.board.line.seek += 1;
            }
            Speed(v) => self.board.line.rate = v,
            Replace if id == 0 => {
                self.replace(None);
            }
            Replace => {
                let proof = *self
                    .registry
                    .proofs
                    .get(&id)
                    .ok_or("Verify the replacement first")?;
                self.replace(Some(proof));
            }
            Admit(who) => {
                if self.token.is_none() || self.expires <= net::wall() {
                    return Err("Invitation is no longer active".into());
                }
                let member = self.board.member(who).ok_or("Participant left")?;
                member.approved = true;
            }
            Remove(who) if who != 0 && who != id => self.remove(who, true),
            Rights(who, bits) if id == 0 && bits <= 63 && who != 0 => {
                self.board.member(who).ok_or("Participant left")?.rights = bits
            }
            Mode(mode) if id == 0 => {
                self.board.mode = mode;
                self.registry.pending.clear();
                for m in &mut self.board.members {
                    m.request = None;
                }
            }
            Policy(policy) => self.board.policy = policy,
            Decide(who, allow) if who != id => {
                let request = self
                    .registry
                    .pending
                    .remove(&who)
                    .ok_or("Request no longer active")?;
                self.board.member(who).ok_or("Participant left")?.request = None;
                if allow {
                    return self.action(who, request, true);
                }
            }
            _ => return Err("Only the host may grant permissions".into()),
        }
        if bit <= 4 {
            self.board.line.revision += 1;
            self.board.line.stamp = self.now();
        }
        self.board.notify(format!("{name} {description}"));
        Ok(())
    }
    pub(crate) fn ready_check(&mut self, now: u64) {
        let reg = &mut self.registry;
        let waiting = self
            .board
            .members
            .iter()
            .any(|m| m.approved && (!m.ready || m.buffering));
        let sustained = waiting && now.saturating_sub(*reg.waiting.get_or_insert(now)) >= 1200;
        if !waiting {
            reg.waiting = None;
        }
        let hold =
            self.board.policy == Policy::Wait && (sustained || (waiting && self.board.holding));
        if hold != self.board.holding {
            if hold {
                reg.intent.get_or_insert(!self.board.line.paused);
            }
            self.board.holding = hold;
            self.board.line.paused = hold || reg.intent != Some(true);
            self.board.line.revision += 1;
            self.board.notify(
                if hold {
                    "Waiting for everyone"
                } else {
                    "Ready check released"
                }
                .into(),
            );
        } else if sustained
            && self.board.policy == Policy::Decide
            && !self.board.notice.starts_with("Someone is waiting")
        {
            self.board
                .notify("Someone is waiting · pause or continue".into());
        }
    }
}
