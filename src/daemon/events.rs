//! Events on the live stream (`s` with `SUBSCRIBE_EVENTS`; docs/PROTOCOL.md,
//! "Events"): while a subscriber asks for them, the daemon keeps what it
//! last saw of the agent sessions, jobs, listening sockets and alerts, and
//! after each sample says what changed, one `H` frame per privacy view,
//! through a bounded queue per subscriber.
use crate::links::{AgentSnap, JobLink};
use crate::proto::alerts::{Alert, State};
use crate::proto::events::{self, AgentDetails, AgentSession, AgentState, EventKind, Job};
use crate::proto::listening::Listener;
use crate::proto::{self, resp};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::net::IpAddr;
use std::rc::Rc;

/// How often the agent sessions are looked at for events (a process scan
/// and the sessions' list, as for a `g`).
pub(super) const AGENTS_EVERY_NS: u64 = 2_000_000_000;
/// How often the listening sockets are read for events (as for a `t`).
pub(super) const LISTENING_EVERY_NS: u64 = 5_000_000_000;
/// Most events of one pass; past it the pass is a `resync` for everyone.
pub(super) const MAX_PER_PASS: usize = 4096;
/// A subscriber's queue: at most this many events, or bytes of frames,
/// wait for it; past either, the queue is dropped for one `resync`.
pub(super) const QUEUE_EVENTS: usize = 1024;
pub(super) const QUEUE_BYTES: usize = 256 << 10;
/// Events go to a subscriber's output only while less than this of it is
/// unread (samples and answers do not wait for events).
pub(super) const HOLD_OUT: usize = 256 << 10;

/// What a connection may see of an event: the `[api]` disclosure settings
/// applied to its session (`api::disclose`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct View {
    /// `agent_details`: where a session runs, its id and title (also in
    /// a waiting session's alert), a job's agent, repository, label and
    /// a service's unit name
    pub(super) details: bool,
    /// `proc_args`: a listening process's command line
    pub(super) args: bool,
}

impl View {
    /// The views, as an index into a pass's frames.
    pub(super) fn index(self) -> usize {
        usize::from(self.details) | usize::from(self.args) << 1
    }
}

/// One subscriber's events not yet in its output.
pub(super) struct Queue {
    pub(super) view: View,
    frames: VecDeque<(Rc<Vec<u8>>, usize)>,
    events: usize,
    bytes: usize,
    /// events lost since the last `resync` went out
    dropped: u64,
}

impl Queue {
    pub(super) fn new(view: View) -> Queue {
        Queue { view, frames: VecDeque::new(), events: 0, bytes: 0, dropped: 0 }
    }

    /// Queue a frame of `n` events; past the bounds, drop what waits and
    /// the frame, and owe a `resync`.
    pub(super) fn push(&mut self, frame: Rc<Vec<u8>>, n: usize) {
        if self.events + n > QUEUE_EVENTS || self.bytes + frame.len() > QUEUE_BYTES {
            self.dropped += (self.events + n) as u64;
            self.frames.clear();
            self.events = 0;
            self.bytes = 0;
            return;
        }
        self.events += n;
        self.bytes += frame.len();
        self.frames.push_back((frame, n));
    }

    /// Move what waits into `out` while less than `HOLD_OUT` of the
    /// output is unread (`pending`): the `resync` owed first, then the
    /// frames in order.
    pub(super) fn drain(&mut self, out: &mut Vec<u8>, mut pending: usize, t_ms: i64) {
        if self.dropped > 0 && pending < HOLD_OUT {
            let before = out.len();
            resync_frame(out, t_ms, self.dropped);
            pending += out.len() - before;
            self.dropped = 0;
        }
        while self.dropped == 0 && pending < HOLD_OUT {
            let Some((f, n)) = self.frames.pop_front() else { break };
            out.extend_from_slice(&f);
            pending += f.len();
            self.events -= n;
            self.bytes -= f.len();
        }
    }

    /// Lose `n` events (a pass too large to send): drop what waits, and
    /// owe a `resync`.
    pub(super) fn lose(&mut self, n: usize) {
        self.dropped += (self.events + n) as u64;
        self.frames.clear();
        self.events = 0;
        self.bytes = 0;
    }

    /// Events waiting (tests and the cost measurement).
    #[cfg(test)]
    pub(super) fn waiting(&self) -> (usize, usize, u64) {
        (self.events, self.bytes, self.dropped)
    }
}

/// A `H` frame of one `resync`.
fn resync_frame(out: &mut Vec<u8>, t_ms: i64, dropped: u64) {
    let mut s = String::new();
    events::write_header(&mut s, t_ms);
    events::write_line(&mut s, &EventKind::Resync { dropped });
    let at = proto::begin(out, resp::EVENTS);
    out.extend_from_slice(s.as_bytes());
    proto::end(out, at);
}

/// A session as last seen.
struct Tracked {
    id: u64,
    /// working or idle: started and not ended
    running: bool,
    snap: AgentSnap,
}

/// The listening socket rows are told apart by these.
type SockKey = (u8, IpAddr, u16, Option<u32>);

fn sock_key(l: &Listener) -> SockKey {
    (l.proto as u8, l.addr, l.port, l.pid)
}

/// What the daemon last saw of each source (None: not looked at yet; the
/// first look sets it without events).
#[derive(Default)]
pub(super) struct Feed {
    agents: Option<HashMap<(&'static str, String), Tracked>>,
    pub(super) agents_ns: u64,
    jobs: Option<BTreeMap<String, JobLink>>,
    listeners: Option<BTreeMap<SockKey, Listener>>,
    pub(super) listening_ns: u64,
    /// the sockets could not be read (logged once while the feed runs)
    listening_failed: bool,
    alerts: Option<Vec<Alert>>,
    /// the newest cleared alert seen
    alerts_head: Option<HistKey>,
}

/// The events of a pass, with everything in them (details, command lines),
/// to be cut down per view.
pub(super) type Pass = Vec<EventKind>;

/// A text that is there: None for an empty one.
fn some(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| s.to_string())
}

/// A time that is known: None for 0 (or before).
fn known(t: i64) -> Option<i64> {
    (t > 0).then_some(t)
}

fn session_of(s: &AgentSnap, id: u64, state: &str, details: bool) -> AgentSession {
    let mut a = AgentSession::default();
    (a.id, a.kind, a.state) = (id, s.kind.to_string(), AgentState::from_name(state));
    a.pid = u32::try_from(s.pid).ok().filter(|&p| p > 0);
    (a.model, a.start, a.last) = (some(&s.model), known(s.start), known(s.last));
    a.details = details.then(|| {
        let mut d = AgentDetails::default();
        (d.session, d.cwd, d.repo) = (some(&s.session), some(&s.cwd), some(&s.repo));
        (d.worktree, d.branch, d.title) = (some(&s.worktree), some(&s.branch), some(&s.title));
        d
    });
    a
}

impl Feed {
    /// The agent sessions now (`AgentsTracker::sessions`): started, working,
    /// waiting, ended. A session runs while it is working or idle (its
    /// process waits for input); one with no process (`recent`) does not.
    pub(super) fn agents(&mut self, now: Vec<AgentSnap>, out: &mut Pass) {
        let first = self.agents.is_none();
        let mut prev = self.agents.take().unwrap_or_default();
        let mut next = HashMap::with_capacity(now.len());
        for s in now {
            let key = (s.kind, if s.session.is_empty() { format!("pid {}", s.pid) } else { s.session.clone() });
            let running = s.state == "working" || s.state == "idle";
            let t = match prev.remove(&key) {
                Some(t) => t,
                None => Tracked { id: crate::links::agent_session_id(s.kind, &s.session, s.pid), running: false, snap: AgentSnap::default() },
            };
            if !first {
                let ev = |s: &AgentSnap| session_of(s, t.id, s.state, true);
                match (t.running, running) {
                    (false, true) => out.push(EventKind::AgentStarted(ev(&s))),
                    (true, false) => out.push(EventKind::AgentEnded(ev(&s))),
                    (true, true) if t.snap.state != s.state => {
                        out.push(if s.state == "working" { EventKind::AgentWorking(ev(&s)) } else { EventKind::AgentWaiting(ev(&s)) })
                    }
                    _ => {}
                }
            }
            next.insert(key, Tracked { id: t.id, running, snap: s });
        }
        // left the list
        if !first {
            let mut gone: Vec<Tracked> = prev.into_values().filter(|t| t.running).collect();
            gone.sort_by_key(|t| t.id);
            out.extend(gone.into_iter().map(|t| EventKind::AgentEnded(session_of(&t.snap, t.id, "gone", true))));
        }
        self.agents = Some(next);
    }

    /// The live jobs now (`JobsTracker::live_links`): started, ended (at
    /// `t`, Unix seconds).
    pub(super) fn jobs(&mut self, now: Vec<JobLink>, t: i64, out: &mut Pass) {
        let first = self.jobs.is_none();
        let mut prev = self.jobs.take().unwrap_or_default();
        let job = |j: &JobLink, end: Option<i64>| {
            let mut e = Job::default();
            (e.lease, e.label, e.unit) = (some(&j.lease), j.label.clone(), some(&j.unit));
            (e.agent, e.repo, e.start, e.end) = (some(&j.agent), some(&j.repo), known(j.start), end);
            e
        };
        let mut next = BTreeMap::new();
        for j in now {
            if prev.remove(&j.lease).is_none() && !first {
                out.push(EventKind::JobStarted(job(&j, None)));
            }
            next.insert(j.lease.clone(), j);
        }
        if !first {
            out.extend(prev.values().map(|j| EventKind::JobEnded(job(j, Some(t)))));
        }
        self.jobs = Some(next);
    }

    /// The listening sockets now (one row per socket and process, with
    /// command lines): opened, closed.
    pub(super) fn listeners(&mut self, now: Vec<Listener>, out: &mut Pass) {
        let first = self.listeners.is_none();
        let mut prev = self.listeners.take().unwrap_or_default();
        let mut next = BTreeMap::new();
        for l in now {
            let k = sock_key(&l);
            if prev.remove(&k).is_none() && !first {
                out.push(EventKind::ListenerOpened(l.clone()));
            }
            next.insert(k, l);
        }
        if !first {
            out.extend(prev.into_values().map(EventKind::ListenerClosed));
        }
        self.listeners = Some(next);
    }

    /// The active alerts now, and the cleared ones kept (newest first):
    /// fired, cleared (as the history has it; at `t` if it is not there).
    /// An alert that went to the history without being active (a
    /// `jobs.done` notification fires and clears at once) is fired and
    /// cleared in the same pass.
    pub(super) fn alerts<'a>(&mut self, active: Vec<Alert>, cleared: impl Iterator<Item = &'a Alert>, t: i64, out: &mut Pass) {
        let first = self.alerts.is_none();
        let prev = self.alerts.take().unwrap_or_default();
        let same = |a: &Alert, b: &Alert| a.rule == b.rule && a.subject == b.subject && a.since == b.since;
        // the history entries since the last look: those above the newest
        // one seen then
        let head = self.alerts_head.take();
        let mut fresh: Vec<&Alert> = Vec::new();
        for c in cleared.take(256) {
            if self.alerts_head.is_none() {
                self.alerts_head = Some(hist_key(c));
            }
            if head.as_ref() == Some(&hist_key(c)) {
                break;
            }
            fresh.push(c);
        }
        if self.alerts_head.is_none() {
            self.alerts_head = head;
        }
        if !first {
            for a in &active {
                if !prev.iter().any(|p| same(p, a)) {
                    out.push(EventKind::AlertFired(a.clone()));
                }
            }
            for p in prev.iter().filter(|p| !active.iter().any(|a| same(p, a))) {
                let a = match fresh.iter().find(|c| same(c, p)) {
                    Some(c) => (*c).clone(),
                    None => {
                        let mut a = p.clone();
                        (a.state, a.until) = (State::Cleared, Some(t));
                        a
                    }
                };
                out.push(EventKind::AlertCleared(a));
            }
            // oldest first
            for c in fresh.iter().rev().filter(|c| !prev.iter().any(|p| same(p, c))) {
                let mut fired = (*c).clone();
                (fired.state, fired.until) = (State::Active, None);
                out.push(EventKind::AlertFired(fired));
                out.push(EventKind::AlertCleared((*c).clone()));
            }
        }
        self.alerts = Some(active);
    }
}

/// A history entry is told apart by these.
type HistKey = (String, String, i64, Option<i64>);

fn hist_key(a: &Alert) -> HistKey {
    (a.rule.clone(), a.subject.clone(), a.since, a.until)
}

impl super::Daemon<'_> {
    /// Whether a subscriber asked for events.
    pub(super) fn events_wanted(&self) -> bool {
        self.clients.iter().any(|c| c.events.is_some() && !c.dead)
    }

    /// Start keeping what the sources hold, if not yet: a first look,
    /// which sends nothing (a subscriber that asked for events is told
    /// what changes from now on).
    pub(super) fn start_feed(&mut self) {
        if self.feed.is_none() {
            let mut f = Feed::default();
            let mut p = Pass::new();
            self.look(&mut f, &mut p);
            self.feed = Some(f);
        }
    }

    /// Look at each source that is due and add what changed to `pass`.
    fn look(&mut self, f: &mut Feed, pass: &mut Pass) {
        let t = if self.sample.t != 0 { self.sample.t } else { crate::sys::now() };
        let now_ns = crate::sys::mono_ns();
        if let Some(a) = &mut self.agents
            && (f.agents.is_none() || now_ns.saturating_sub(f.agents_ns) >= AGENTS_EVERY_NS)
        {
            f.agents_ns = now_ns;
            f.agents(a.sessions(t), pass);
        }
        if let Some(j) = &self.jobs {
            f.jobs(j.live_links(), t, pass);
        }
        if f.listeners.is_none() || now_ns.saturating_sub(f.listening_ns) >= LISTENING_EVERY_NS {
            f.listening_ns = now_ns;
            // command lines only when a subscriber may have them
            let args = self.clients.iter().any(|c| c.events.as_ref().is_some_and(|q| q.view.args));
            match self.listening.collect_with(args, &[]) {
                Ok(l) => f.listeners(l.listeners, pass),
                Err(e) if !f.listening_failed => {
                    f.listening_failed = true;
                    crate::elog!("events: cannot read the listening sockets: {e}");
                }
                Err(_) => {}
            }
        }
        match &self.alerts {
            Some(al) => f.alerts(al.active_alerts(), al.cleared(), t, pass),
            None => f.alerts(Vec::new(), std::iter::empty(), t, pass),
        }
    }

    /// After a sample: what changed since the last pass, as one frame per
    /// view, into each subscriber's queue, and from there into its output
    /// while it keeps up. Nothing is looked at while no subscriber asks.
    pub(super) fn event_pass(&mut self) {
        if !self.events_wanted() {
            self.feed = None;
            return;
        }
        self.start_feed();
        let mut f = self.feed.take().unwrap_or_default();
        let mut pass = Pass::new();
        self.look(&mut f, &mut pass);
        self.feed = Some(f);
        self.deliver(&pass);
    }

    /// Queue `pass` for every subscriber that asked for events and move
    /// what it can take into its output.
    pub(super) fn deliver(&mut self, pass: &Pass) {
        let t_ms = self.sample.t.saturating_mul(1000).saturating_add(i64::from(self.sample_ms));
        let mut frames: [Option<Rc<Vec<u8>>>; 4] = Default::default();
        let mut text = std::mem::take(&mut self.text_buf);
        for c in &mut self.clients {
            if c.dead {
                continue;
            }
            let pending = c.pending();
            let Some(q) = c.events.as_mut() else { continue };
            if pass.len() > MAX_PER_PASS {
                q.lose(pass.len());
            } else if !pass.is_empty() {
                let f = frames[q.view.index()].get_or_insert_with(|| Rc::new(frame(pass, q.view, t_ms, &mut text)));
                q.push(f.clone(), pass.len());
            }
            q.drain(&mut c.out, pending, t_ms);
        }
        self.text_buf = text;
    }
}

/// `e` as a connection of `view` gets it.
fn for_view(e: &EventKind, view: View) -> std::borrow::Cow<'_, EventKind> {
    use std::borrow::Cow;
    match e {
        EventKind::AgentStarted(a) | EventKind::AgentWorking(a) | EventKind::AgentWaiting(a) | EventKind::AgentEnded(a) if !view.details => {
            let mut b = a.clone();
            b.details = None;
            Cow::Owned(match e {
                EventKind::AgentStarted(_) => EventKind::AgentStarted(b),
                EventKind::AgentWorking(_) => EventKind::AgentWorking(b),
                EventKind::AgentWaiting(_) => EventKind::AgentWaiting(b),
                _ => EventKind::AgentEnded(b),
            })
        }
        // as in `j`'s safe view: "job N" for the label, no agent or
        // repository, and no service's name for the unit
        EventKind::JobStarted(j) | EventKind::JobEnded(j) if !view.details => {
            let (lease, unit) = (j.lease.as_deref().unwrap_or(""), j.unit.as_deref().unwrap_or(""));
            let label = crate::links::job_label(if lease.is_empty() { unit } else { lease });
            let mut b = j.clone();
            (b.label, b.unit, b.agent, b.repo) = (label, some(crate::links::job_unit_safe(unit)), None, None);
            Cow::Owned(if matches!(e, EventKind::JobStarted(_)) { EventKind::JobStarted(b) } else { EventKind::JobEnded(b) })
        }
        EventKind::ListenerOpened(l) | EventKind::ListenerClosed(l) if !view.args && l.args.is_some() => {
            let mut b = l.clone();
            b.args = None;
            Cow::Owned(if matches!(e, EventKind::ListenerOpened(_)) { EventKind::ListenerOpened(b) } else { EventKind::ListenerClosed(b) })
        }
        EventKind::AlertFired(a) | EventKind::AlertCleared(a) => match crate::features::alert_for_client(a, view.details) {
            Some(b) => Cow::Owned(if matches!(e, EventKind::AlertFired(_)) { EventKind::AlertFired(b) } else { EventKind::AlertCleared(b) }),
            None => Cow::Borrowed(e),
        },
        _ => Cow::Borrowed(e),
    }
}

/// The `H` frame of `pass` for `view`, taken at `t_ms`.
pub(super) fn frame(pass: &Pass, view: View, t_ms: i64, text: &mut String) -> Vec<u8> {
    text.clear();
    events::write_header(text, t_ms);
    for e in pass {
        events::write_line(text, &for_view(e, view));
    }
    let mut out = Vec::with_capacity(5 + text.len());
    let at = proto::begin(&mut out, resp::EVENTS);
    out.extend_from_slice(text.as_bytes());
    proto::end(&mut out, at);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(session: &str, pid: i32, state: &'static str) -> AgentSnap {
        AgentSnap { kind: "claude", session: session.into(), pid, state, cwd: "/src/secret-project".into(), title: "the title".into(), ..AgentSnap::default() }
    }

    fn names(p: &Pass) -> Vec<&str> {
        p.iter().map(|e| e.name()).collect()
    }

    #[test]
    fn agent_sessions_start_work_wait_and_end() {
        let mut f = Feed::default();
        let mut p = Pass::new();
        // the first look sets what is known: no events
        f.agents(vec![snap("a", 10, "working"), snap("old", 0, "recent")], &mut p);
        assert!(p.is_empty());
        f.agents(vec![snap("a", 10, "idle"), snap("old", 0, "recent"), snap("b", 11, "working")], &mut p);
        assert_eq!(names(&p), ["agent.waiting", "agent.started"]);
        let ids: Vec<u64> = p
            .iter()
            .map(|e| match e {
                EventKind::AgentWaiting(a) | EventKind::AgentStarted(a) => a.id,
                _ => 0,
            })
            .collect();
        assert!(ids[0] != ids[1] && ids.iter().all(|&i| i > 0));
        p.clear();
        // a's process exits (recent), b leaves the list, the old one's log
        // is written again with no process: it runs (working)
        f.agents(vec![snap("a", 0, "recent"), snap("old", 0, "working")], &mut p);
        assert_eq!(names(&p), ["agent.ended", "agent.started", "agent.ended"]);
        let EventKind::AgentEnded(gone) = &p[2] else { panic!() };
        assert_eq!(gone.state, AgentState::Gone);
        p.clear();
        f.agents(vec![snap("a", 12, "idle"), snap("old", 0, "working")], &mut p);
        assert_eq!(names(&p), ["agent.started"]);
        let EventKind::AgentStarted(a) = &p[0] else { panic!() };
        assert_eq!((a.id, &a.state, a.pid), (ids[0], &AgentState::Idle, Some(12)), "the same id for the same session");
        p.clear();
        f.agents(vec![snap("a", 12, "working"), snap("old", 0, "working")], &mut p);
        assert_eq!(names(&p), ["agent.working"]);
    }

    #[test]
    fn jobs_start_and_end() {
        let mut f = Feed::default();
        let mut p = Pass::new();
        let job = |l: &str| JobLink { lease: l.into(), label: "build".into(), start: 100, ..JobLink::default() };
        f.jobs(vec![job("L1")], 100, &mut p);
        assert!(p.is_empty());
        f.jobs(vec![job("L1"), job("L2")], 101, &mut p);
        f.jobs(vec![job("L2")], 102, &mut p);
        assert_eq!(names(&p), ["job.started", "job.ended"]);
        let EventKind::JobEnded(j) = &p[1] else { panic!() };
        assert_eq!((j.lease.as_deref(), j.start, j.end), (Some("L1"), Some(100), Some(102)));
    }

    #[test]
    fn listeners_open_and_close() {
        let mut f = Feed::default();
        let mut p = Pass::new();
        let l = |port: u16, pid: u32| {
            let mut l = Listener::new(crate::proto::listening::Proto::Tcp, "127.0.0.1".parse().unwrap(), port);
            l.pid = Some(pid);
            l.args = Some("srv --token hunter2".into());
            l
        };
        f.listeners(vec![l(22, 1)], &mut p);
        assert!(p.is_empty());
        f.listeners(vec![l(22, 1), l(8080, 7), l(8080, 8)], &mut p);
        f.listeners(vec![l(22, 1), l(8080, 8)], &mut p);
        assert_eq!(names(&p), ["listener.opened", "listener.opened", "listener.closed"]);
        // command lines only to a view that gets them
        let mut s = String::new();
        let with = frame(&p, View { details: false, args: true }, 5, &mut s);
        let without = frame(&p, View { details: true, args: false }, 5, &mut s);
        assert!(String::from_utf8_lossy(&with).contains("hunter2"));
        assert!(!String::from_utf8_lossy(&without).contains("hunter2"));
        assert_eq!(events::parse(&without[5..]).unwrap().events.len(), 3);
    }

    #[test]
    fn alerts_fire_and_clear() {
        let mut f = Feed::default();
        let mut p = Pass::new();
        let a = |rule: &str, since: i64| {
            let mut a = Alert::default();
            (a.rule, a.subject, a.since, a.msg) = (rule.into(), "cpu".into(), since, "m".into());
            a
        };
        f.alerts(vec![a("old", 1)], std::iter::empty(), 10, &mut p);
        assert!(p.is_empty());
        f.alerts(vec![a("old", 1), a("busy", 11)], std::iter::empty(), 11, &mut p);
        let mut old = a("old", 1);
        (old.state, old.until, old.msg) = (State::Cleared, Some(12), "cleared after 1m".into());
        let hist = [old];
        f.alerts(vec![a("busy", 11)], hist.iter(), 12, &mut p);
        // gone without a history entry: cleared now
        f.alerts(vec![], std::iter::empty(), 13, &mut p);
        assert_eq!(names(&p), ["alert.fired", "alert.cleared", "alert.cleared"]);
        let EventKind::AlertCleared(c) = &p[1] else { panic!() };
        assert_eq!((c.state, c.until, c.msg.as_str()), (State::Cleared, Some(12), "cleared after 1m"));
        let EventKind::AlertCleared(c) = &p[2] else { panic!() };
        assert_eq!((c.state, c.until, c.rule.as_str()), (State::Cleared, Some(13), "busy"));
        // a job's alert goes straight to the history: fired and cleared
        p.clear();
        let job = |l: &str| {
            let mut a = Alert::default();
            (a.state, a.rule, a.subject, a.since, a.until) = (State::Cleared, "done".into(), format!("jobs.{l}"), 5, Some(14));
            a
        };
        let hist = [job("L2"), job("L1"), hist[0].clone()];
        f.alerts(vec![], hist.iter(), 14, &mut p);
        assert_eq!(names(&p), ["alert.fired", "alert.cleared", "alert.fired", "alert.cleared"]);
        let (EventKind::AlertFired(a), EventKind::AlertCleared(b)) = (&p[0], &p[1]) else { panic!() };
        assert_eq!((a.subject.as_str(), a.state, a.until, b.state, b.until), ("jobs.L1", State::Active, None, State::Cleared, Some(14)));
        // seen once
        p.clear();
        f.alerts(vec![], hist.iter(), 15, &mut p);
        assert!(p.is_empty(), "{p:?}");
    }

    #[test]
    fn agent_details_only_to_a_view_that_gets_them() {
        let mut f = Feed::default();
        let mut p = Pass::new();
        f.agents(vec![], &mut p);
        f.agents(vec![snap("4f2c-secret-session", 10, "working")], &mut p);
        let mut s = String::new();
        let open = String::from_utf8(frame(&p, View { details: true, args: true }, 5, &mut s)[5..].to_vec()).unwrap();
        let safe = String::from_utf8(frame(&p, View { details: false, args: true }, 5, &mut s)[5..].to_vec()).unwrap();
        for secret in ["4f2c-secret-session", "secret-project", "the title"] {
            assert!(open.contains(secret), "{open}");
            assert!(!safe.contains(secret), "{safe}");
        }
        let id = crate::links::agent_session_id("claude", "4f2c-secret-session", 10);
        assert!(safe.contains(&format!("ev=agent.started\tid={id}\tkind=claude\tstate=working\tpid=10")), "{safe}");
    }

    #[test]
    fn a_queue_that_overflows_owes_one_resync() {
        let mut q = Queue::new(View { details: false, args: false });
        let f = Rc::new(vec![0u8; 100]);
        for _ in 0..QUEUE_EVENTS / 4 {
            q.push(f.clone(), 4);
        }
        assert_eq!(q.waiting(), (QUEUE_EVENTS, QUEUE_EVENTS / 4 * 100, 0));
        q.push(f.clone(), 1);
        assert_eq!(q.waiting(), (0, 0, QUEUE_EVENTS as u64 + 1));
        q.push(f.clone(), 2);
        // nothing goes out while the client is behind
        let mut out = Vec::new();
        q.drain(&mut out, HOLD_OUT, 7);
        assert!(out.is_empty());
        q.drain(&mut out, 0, 7);
        let n = proto::frame_size(&out, usize::MAX).unwrap().unwrap();
        assert_eq!(out[4], resp::EVENTS);
        let ev = events::parse(&out[5..n]).unwrap().events;
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].kind, EventKind::Resync { dropped: QUEUE_EVENTS as u64 + 1 });
        // then the frame queued after the overflow
        assert_eq!(&out[n..], &f[..]);
        assert_eq!(q.waiting(), (0, 0, 0));
        // a pass too large to send is lost whole
        q.push(f.clone(), 3);
        q.lose(MAX_PER_PASS + 1);
        assert_eq!(q.waiting(), (0, 0, MAX_PER_PASS as u64 + 4));
    }
}
