//! Events (`H`, text): what changed on the host, pushed on a subscription
//! that asked for them ([`crate::Subscribe`] with
//! [`crate::SUBSCRIBE_EVENTS`]; docs/PROTOCOL.md, "Events").
//!
//! The first line is `t=<unix milliseconds>`, when the daemon saw the
//! changes. Every other line is one event: tab-separated `key=value` fields
//! in any order, the first `ev=<name>`; values hold no tabs or newlines.
//! A field that is not known or withheld is left out (an empty text value
//! reads the same), and reads as None.
//!
//! [`parse`] tells three kinds of line apart: an event it knows, a
//! well-formed event of a name it does not know ([`EventKind::Unknown`],
//! from a newer daemon: ignore it), and a line that does not read
//! ([`Malformed`], in [`Frame::malformed`]: log it). Unknown keys are
//! ignored.
//!
//! | `ev` | fields |
//! |------|--------|
//! | `agent.started`, `agent.working`, `agent.waiting`, `agent.ended` | `id`, `kind`, `state` (always); `pid`, `model`, `start`, `last` when known; with details also `details=1`, and `session`, `cwd`, `repo`, `worktree`, `branch`, `title` when known |
//! | `job.started`, `job.ended` | `label` (always), `lease`, `unit`, `agent`, `repo` (left out where `[api] agent_details` withholds them), `start`; `end` when ended |
//! | `listener.opened`, `listener.closed` | `proto`, `addr`, `port` (always sent); `pid`, `ppid`, `uid` (each left out when not known), `name`; `args` where `[api] proc_args` allows |
//! | `alert.fired`, `alert.cleared` | the fields of a `W` line ([`crate::alerts`]) |
//! | `resync` | `dropped`: events this subscriber lost (its queue overflowed): ask for the state again |
//!
//! ```
//! use bedside_proto::events::{self, EventKind, Job};
//!
//! let mut text = String::new();
//! events::write_header(&mut text, 1_800_000_000_250);
//! let mut job = Job::default();
//! job.lease = Some("L7".into());
//! job.label = "build".into();
//! job.start = Some(1_800_000_000);
//! events::write_line(&mut text, &EventKind::JobStarted(job.clone()));
//! text.push_str("ev=disk.full\tfs=root\n"); // a newer daemon's event
//! text.push_str("ev=job.ended\tlabel=x\tstart=soon\n"); // not one of a daemon
//! let got = events::parse(text.as_bytes()).unwrap();
//! assert_eq!(got.t_ms, 1_800_000_000_250);
//! assert_eq!(got.events[0].kind, EventKind::JobStarted(job));
//! assert_eq!(got.events[1].kind, EventKind::Unknown("disk.full".into()));
//! assert_eq!(got.malformed[0].why, "bad start");
//! ```

use crate::alerts::{self, Alert};
use crate::codec::Corrupt;
use crate::listening::{Listener, Proto};
use std::fmt::Write as _;

/// The most bytes of one free-text value (a title, a working directory, a
/// label); longer ones are cut on a character boundary.
pub const MAX_VALUE: usize = 1024;

/// One event: when the daemon saw it, and what happened. Later versions
/// may add fields: build one with [`Event::new`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Event {
    /// when the daemon saw the change, Unix milliseconds (the frame's `t`)
    pub t_ms: i64,
    /// what changed
    pub kind: EventKind,
}

/// What changed. More kinds may come in later versions of this crate.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum EventKind {
    /// a coding-agent session started running (its process appeared, or a
    /// session it had ended came back)
    AgentStarted(AgentSession),
    /// a running session started working (a turn began)
    AgentWorking(AgentSession),
    /// a running session is waiting for input (its turn ended)
    AgentWaiting(AgentSession),
    /// a session stopped running: its process exited (state `recent`), or
    /// it left the daemon's list of sessions (state `gone`)
    AgentEnded(AgentSession),
    /// an agent-coord job started
    JobStarted(Job),
    /// an agent-coord job ended
    JobEnded(Job),
    /// a socket started listening (one row per process, as in `T`)
    ListenerOpened(Listener),
    /// a socket stopped listening
    ListenerClosed(Listener),
    /// an alert fired (state active)
    AlertFired(Alert),
    /// an alert cleared (state cleared, with `until`)
    AlertCleared(Alert),
    /// this subscriber's event queue overflowed and `dropped` events were
    /// lost: what the client knows may be stale, so it asks for the state
    /// again (`g`, `j`, `t`, `w`)
    Resync {
        /// events lost
        dropped: u64,
    },
    /// a well-formed line of an event this version does not know (a newer
    /// daemon's): its `ev` name. Ignore it, or log it; it is not an error.
    Unknown(String),
}

impl Event {
    /// An event seen at `t_ms` (Unix milliseconds).
    pub fn new(t_ms: i64, kind: EventKind) -> Event {
        Event { t_ms, kind }
    }
}

impl EventKind {
    /// The name on the wire (`ev=`).
    pub fn name(&self) -> &str {
        match self {
            EventKind::AgentStarted(_) => "agent.started",
            EventKind::AgentWorking(_) => "agent.working",
            EventKind::AgentWaiting(_) => "agent.waiting",
            EventKind::AgentEnded(_) => "agent.ended",
            EventKind::JobStarted(_) => "job.started",
            EventKind::JobEnded(_) => "job.ended",
            EventKind::ListenerOpened(_) => "listener.opened",
            EventKind::ListenerClosed(_) => "listener.closed",
            EventKind::AlertFired(_) => "alert.fired",
            EventKind::AlertCleared(_) => "alert.cleared",
            EventKind::Resync { .. } => "resync",
            EventKind::Unknown(name) => name,
        }
    }
}

/// A session's state, as the `g` answer names it. More states may come:
/// one this version does not know is [`AgentState::Other`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AgentState {
    /// running, in a turn (`working`)
    #[default]
    Working,
    /// running, waiting for input (`idle`; the event is `agent.waiting`)
    Idle,
    /// its process has gone; the session is still listed (`recent`)
    Recent,
    /// it left the daemon's list of sessions (`gone`, only in
    /// `agent.ended`)
    Gone,
    /// a state this version does not know, as sent
    Other(String),
}

impl AgentState {
    /// The state of a wire name; [`AgentState::Other`] for one this version
    /// does not know.
    pub fn from_name(s: &str) -> AgentState {
        match s {
            "working" => AgentState::Working,
            "idle" => AgentState::Idle,
            "recent" => AgentState::Recent,
            "gone" => AgentState::Gone,
            _ => AgentState::Other(s.to_string()),
        }
    }

    /// The name on the wire.
    pub fn name(&self) -> &str {
        match self {
            AgentState::Working => "working",
            AgentState::Idle => "idle",
            AgentState::Recent => "recent",
            AgentState::Gone => "gone",
            AgentState::Other(s) => s,
        }
    }

    /// Whether the session runs: [`AgentState::Working`] or
    /// [`AgentState::Idle`].
    pub fn is_running(&self) -> bool {
        matches!(self, AgentState::Working | AgentState::Idle)
    }
}

impl std::fmt::Display for AgentState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// A coding-agent session, as an event tells of it. A field that is None
/// was not sent: not known, or withheld. Later versions may add fields:
/// build one from [`AgentSession::default`] and its `with_*` methods.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct AgentSession {
    /// the daemon's number for the session, the same in all its events
    /// and in the agents answer's `id` while the daemon runs, in every
    /// view (sessions are told apart by it where the session id is
    /// withheld); always sent
    pub id: u64,
    /// the agent: `claude`, `codex`, `copilot`, `opencode`, ...; always
    /// sent
    pub kind: String,
    /// its state; always sent
    pub state: AgentState,
    /// the agent's process (None: none found)
    pub pid: Option<u32>,
    /// the model it uses
    pub model: Option<String>,
    /// when the session started, Unix seconds
    pub start: Option<i64>,
    /// its log's last write, Unix seconds
    pub last: Option<i64>,
    /// where it runs; None where `[api] agent_details` withholds it
    pub details: Option<AgentDetails>,
}

/// Where a session runs: sent where `[api] agent_details` allows, as for
/// `g`. A field that is None is not known (or, for `worktree`, the main
/// one). Later versions may add fields: build one from
/// [`AgentDetails::default`] and its `with_*` methods.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct AgentDetails {
    /// the session's id (None: a process without a log)
    pub session: Option<String>,
    /// its working directory
    pub cwd: Option<String>,
    /// the git repository root
    pub repo: Option<String>,
    /// the worktree, when not the main one
    pub worktree: Option<String>,
    /// the git branch
    pub branch: Option<String>,
    /// the session's title
    pub title: Option<String>,
}

/// An agent-coord job, as an event tells of it. A field that is None was
/// not sent: not known, or withheld. Later versions may add fields: build
/// one from [`Job::default`] and its `with_*` methods.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Job {
    /// the lease id (`L123`; None: a job without a lease, known by its
    /// unit, whose label is then `job N` for it)
    pub lease: Option<String>,
    /// its label (where `[api] agent_details` withholds it, `job N` as `j`
    /// gives it); always sent
    pub label: String,
    /// its unit (None: none, or a service's name withheld)
    pub unit: Option<String>,
    /// the agent-coord agent that runs it (None: not known, or withheld as
    /// by `[api] agent_details`)
    pub agent: Option<String>,
    /// its repository (None: not known, or withheld as `agent`)
    pub repo: Option<String>,
    /// when it started, Unix seconds
    pub start: Option<i64>,
    /// when it ended, Unix seconds (`job.ended` only)
    pub end: Option<i64>,
}

with_fields!(AgentSession {
    with_id => id = u64,
    with_kind => kind: String,
    with_state => state = AgentState,
} opt {
    with_pid => pid = u32,
    with_model => model: String,
    with_start => start = i64,
    with_last => last = i64,
    with_details => details: AgentDetails,
});
with_fields!(AgentDetails {} opt {
    with_session => session: String,
    with_cwd => cwd: String,
    with_repo => repo: String,
    with_worktree => worktree: String,
    with_branch => branch: String,
    with_title => title: String,
});
with_fields!(Job { with_label => label: String } opt {
    with_lease => lease: String,
    with_unit => unit: String,
    with_agent => agent: String,
    with_repo => repo: String,
    with_start => start = i64,
    with_end => end = i64,
});

/// `s` with control characters (tabs, newlines) made spaces, at most
/// [`MAX_VALUE`] bytes.
fn clean(s: &str, out: &mut String) {
    let mut n = s.len().min(MAX_VALUE);
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    out.extend(s[..n].chars().map(|c| if c.is_control() { ' ' } else { c }));
}

fn field(out: &mut String, k: &str, v: &str) {
    out.push('\t');
    out.push_str(k);
    out.push('=');
    clean(v, out);
}

/// A text field when there is one: None and empty are both left out.
fn opt_field(out: &mut String, k: &str, v: &Option<String>) {
    if let Some(v) = v.as_deref().filter(|v| !v.is_empty()) {
        field(out, k, v);
    }
}

fn opt_num(out: &mut String, k: &str, v: Option<impl std::fmt::Display>) {
    if let Some(v) = v {
        let _ = write!(out, "\t{k}={v}");
    }
}

/// Start an events frame's text: `t=<unix ms>`.
pub fn write_header(out: &mut String, t_ms: i64) {
    let _ = writeln!(out, "t={t_ms}");
}

/// Append `e` as one line. Fields that are None are left out; a text
/// field that is `Some("")` is left out too (it reads back as None).
pub fn write_line(out: &mut String, e: &EventKind) {
    out.push_str("ev=");
    clean(e.name(), out);
    match e {
        EventKind::AgentStarted(a) | EventKind::AgentWorking(a) | EventKind::AgentWaiting(a) | EventKind::AgentEnded(a) => {
            let _ = write!(out, "\tid={}", a.id);
            field(out, "kind", &a.kind);
            field(out, "state", a.state.name());
            opt_num(out, "pid", a.pid);
            opt_field(out, "model", &a.model);
            opt_num(out, "start", a.start);
            opt_num(out, "last", a.last);
            if let Some(d) = &a.details {
                out.push_str("\tdetails=1");
                for (k, v) in
                    [("session", &d.session), ("cwd", &d.cwd), ("repo", &d.repo), ("worktree", &d.worktree), ("branch", &d.branch), ("title", &d.title)]
                {
                    opt_field(out, k, v);
                }
            }
        }
        EventKind::JobStarted(j) | EventKind::JobEnded(j) => {
            opt_field(out, "lease", &j.lease);
            field(out, "label", &j.label);
            for (k, v) in [("unit", &j.unit), ("agent", &j.agent), ("repo", &j.repo)] {
                opt_field(out, k, v);
            }
            opt_num(out, "start", j.start);
            opt_num(out, "end", j.end);
        }
        EventKind::ListenerOpened(l) | EventKind::ListenerClosed(l) => {
            let _ = write!(out, "\tproto={}\taddr={}\tport={}", l.proto.name(), l.addr, l.port);
            for (k, v) in [("pid", l.pid), ("ppid", l.ppid), ("uid", l.uid)] {
                opt_num(out, k, v);
            }
            field(out, "name", &l.name);
            if let Some(a) = &l.args {
                field(out, "args", a);
            }
        }
        EventKind::AlertFired(a) | EventKind::AlertCleared(a) => {
            out.push('\t');
            alerts::write_line(out, a);
            // (write_line ends the line)
            return;
        }
        EventKind::Resync { dropped } => {
            let _ = write!(out, "\tdropped={dropped}");
        }
        EventKind::Unknown(_) => {}
    }
    out.push('\n');
}

/// A line of an events frame that does not read: what it was and why.
/// A daemon never sends one; a client logs it and goes on. Later versions
/// may add fields.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Malformed {
    /// the line as it came (at most [`MAX_VALUE`] bytes of it)
    pub line: String,
    /// what is wrong with it, such as `"no ev"` or `"bad pid"`
    pub why: &'static str,
}

impl Malformed {
    /// `line` (cut to [`MAX_VALUE`] bytes) and why it does not read.
    pub fn new(line: &str, why: &'static str) -> Malformed {
        let mut n = line.len().min(MAX_VALUE);
        while !line.is_char_boundary(n) {
            n -= 1;
        }
        Malformed { line: line[..n].to_string(), why }
    }
}

impl std::fmt::Display for Malformed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "malformed event line ({}): {:?}", self.why, self.line)
    }
}

impl std::error::Error for Malformed {}

/// A line's fields, by key.
struct Fields<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Fields<'a> {
    /// The last of a key's values, as the alerts parser takes it.
    fn get(&self, key: &str) -> Option<&'a str> {
        self.0.iter().rev().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }

    /// A text field: None when absent or empty.
    fn text(&self, key: &str) -> Option<String> {
        self.get(key).filter(|v| !v.is_empty()).map(str::to_string)
    }

    /// A field that must be there (it may be empty).
    fn need(&self, key: &str, why: &'static str) -> Result<&'a str, &'static str> {
        self.get(key).ok_or(why)
    }

    /// A number that may be left out, but reads when it is there.
    fn num<T: std::str::FromStr>(&self, key: &str, why: &'static str) -> Result<Option<T>, &'static str> {
        self.get(key).map(|v| v.parse().map_err(|_| why)).transpose()
    }
}

/// Parse one event line. Err for a line that does not read
/// ([`Malformed`]): no `ev` first, a field without `=`, a field the event
/// must have missing (an agent's `id`, `kind` and `state`; a job's
/// `label`; a listener's `proto`, `addr` and
/// `port`; an alert's `state` and `since`; a resync's `dropped`), or a number that
/// does not read. A well-formed line of an event this version does not
/// know is [`EventKind::Unknown`]; unknown keys are ignored.
pub fn parse_line(line: &str) -> Result<EventKind, Malformed> {
    let line = line.trim_end_matches(['\r', '\n']);
    parse_fields(line).map_err(|why| Malformed::new(line, why))
}

fn parse_fields(line: &str) -> Result<EventKind, &'static str> {
    let mut fields = Vec::new();
    for f in line.split('\t') {
        fields.push(f.split_once('=').ok_or("a field without =")?);
    }
    let f = Fields(fields);
    let name = match f.0.first() {
        Some(("ev", n)) if !n.is_empty() => *n,
        _ => return Err("no ev"),
    };
    let agent = || -> Result<AgentSession, &'static str> {
        let id = f.need("id", "no id")?.parse().map_err(|_| "bad id")?;
        let kind = f.text("kind").ok_or("no kind")?;
        let state = AgentState::from_name(f.get("state").filter(|s| !s.is_empty()).ok_or("no state")?);
        let details = (f.get("details") == Some("1")).then(|| AgentDetails {
            session: f.text("session"),
            cwd: f.text("cwd"),
            repo: f.text("repo"),
            worktree: f.text("worktree"),
            branch: f.text("branch"),
            title: f.text("title"),
        });
        Ok(AgentSession {
            id,
            kind,
            state,
            pid: f.num("pid", "bad pid")?,
            model: f.text("model"),
            start: f.num("start", "bad start")?,
            last: f.num("last", "bad last")?,
            details,
        })
    };
    let job = || -> Result<Job, &'static str> {
        Ok(Job {
            lease: f.text("lease"),
            label: f.need("label", "no label")?.to_string(),
            unit: f.text("unit"),
            agent: f.text("agent"),
            repo: f.text("repo"),
            start: f.num("start", "bad start")?,
            end: f.num("end", "bad end")?,
        })
    };
    let listener = || -> Result<Listener, &'static str> {
        let proto = Proto::from_name(f.need("proto", "no proto")?).ok_or("bad proto")?;
        let addr = f.need("addr", "no addr")?.parse().map_err(|_| "bad addr")?;
        let port = f.need("port", "no port")?.parse().map_err(|_| "bad port")?;
        let mut l = Listener::new(proto, addr, port);
        l.pid = f.num("pid", "bad pid")?;
        l.ppid = f.num("ppid", "bad ppid")?;
        l.uid = f.num("uid", "bad uid")?;
        l.name = f.get("name").unwrap_or("").to_string();
        l.args = f.get("args").map(str::to_string);
        Ok(l)
    };
    let alert = || -> Result<Alert, &'static str> {
        // the alerts parser is lenient (a `W` line it cannot read in part
        // keeps the rest); an event's numbers must read
        f.need("since", "no since")?.parse::<i64>().map_err(|_| "bad since")?;
        f.num::<i64>("until", "bad until")?;
        for (k, why) in [("value", "bad value"), ("peak", "bad peak"), ("limit", "bad limit")] {
            if f.num::<f64>(k, why)?.is_some_and(|v| !v.is_finite()) {
                return Err(why);
            }
        }
        alerts::parse_line(line).ok_or("no alert state")
    };
    Ok(match name {
        "agent.started" => EventKind::AgentStarted(agent()?),
        "agent.working" => EventKind::AgentWorking(agent()?),
        "agent.waiting" => EventKind::AgentWaiting(agent()?),
        "agent.ended" => EventKind::AgentEnded(agent()?),
        "job.started" => EventKind::JobStarted(job()?),
        "job.ended" => EventKind::JobEnded(job()?),
        "listener.opened" => EventKind::ListenerOpened(listener()?),
        "listener.closed" => EventKind::ListenerClosed(listener()?),
        "alert.fired" => EventKind::AlertFired(alert()?),
        "alert.cleared" => EventKind::AlertCleared(alert()?),
        "resync" => EventKind::Resync { dropped: f.need("dropped", "no dropped")?.parse().map_err(|_| "bad dropped")? },
        other => EventKind::Unknown(other.to_string()),
    })
}

/// A parsed `H` payload ([`parse`]). Later versions may add fields.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Frame {
    /// when the daemon looked, Unix milliseconds (the `t` header)
    pub t_ms: i64,
    /// the events, in order, each with the frame's time; unknown ones as
    /// [`EventKind::Unknown`]
    pub events: Vec<Event>,
    /// the lines that did not read, in order: for the client to log
    pub malformed: Vec<Malformed>,
    /// what [`parse_bounded`] did not keep: the events past its bound
    /// (each counted as one, a [`EventKind::Resync`] as the events it
    /// stood for), so that a client owes them as one resync
    pub dropped: u64,
    /// the malformed lines past [`parse_bounded`]'s bound
    pub malformed_dropped: u64,
}

/// Parse a `H` payload: the header `t=<unix ms>`, then one event a line
/// (empty lines are skipped). Err ([`Corrupt`]) for a payload that is not
/// UTF-8 or does not start with the header; a line that does not read is
/// kept in [`Frame::malformed`], and the others still count.
pub fn parse(payload: &[u8]) -> Result<Frame, Corrupt> {
    parse_bounded(payload, usize::MAX, usize::MAX)
}

/// [`parse`], keeping at most `max_events` events and `max_malformed`
/// malformed lines: the rest are counted ([`Frame::dropped`],
/// [`Frame::malformed_dropped`]) but not held, so a large frame costs a
/// client no more memory than the bounds.
pub fn parse_bounded(payload: &[u8], max_events: usize, max_malformed: usize) -> Result<Frame, Corrupt> {
    let text = std::str::from_utf8(payload).map_err(|_| Corrupt)?;
    let mut lines = text.lines();
    let t_ms = lines.next().and_then(|l| l.strip_prefix("t=")).and_then(|t| t.trim().parse().ok()).ok_or(Corrupt)?;
    let mut out = Frame { t_ms, ..Frame::default() };
    for line in lines.filter(|l| !l.is_empty()) {
        let line = line.trim_end_matches('\r');
        match parse_fields(line) {
            Ok(EventKind::Resync { dropped }) if out.events.len() >= max_events => out.dropped = out.dropped.saturating_add(dropped),
            Ok(_) if out.events.len() >= max_events => out.dropped = out.dropped.saturating_add(1),
            Ok(kind) => out.events.push(Event { t_ms, kind }),
            Err(_) if out.malformed.len() >= max_malformed => out.malformed_dropped += 1,
            Err(why) => out.malformed.push(Malformed::new(line, why)),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `with_*` builders set plain fields as given and optional ones
    /// to Some, and leave the rest at their defaults.
    #[test]
    fn builders() {
        let j = Job::default().with_label("build").with_lease("L7").with_start(5);
        assert_eq!((j.label.as_str(), j.lease.as_deref(), j.start, j.unit.as_deref()), ("build", Some("L7"), Some(5), None));
        let a = AgentSession::default().with_id(3).with_kind("claude").with_state(AgentState::Working).with_details(AgentDetails::default().with_repo("/r"));
        assert_eq!((a.id, a.kind.as_str(), a.pid, a.details.and_then(|d| d.repo)), (3, "claude", None, Some("/r".to_string())));
        assert_eq!(j, Job { label: "build".into(), lease: Some("L7".into()), start: Some(5), ..Default::default() });
    }
    use crate::alerts::State;

    fn agent(details: bool) -> AgentSession {
        AgentSession {
            id: 3,
            kind: "claude".into(),
            state: AgentState::Working,
            pid: Some(4242),
            model: Some("opus".into()),
            start: Some(100),
            last: Some(160),
            details: details.then(|| AgentDetails {
                session: Some("abc-123".into()),
                cwd: Some("/src/x".into()),
                repo: Some("/src/x".into()),
                worktree: None,
                branch: Some("main".into()),
                title: Some("fix\tthe\nflake".into()),
            }),
        }
    }

    #[test]
    fn every_kind_round_trips() {
        let mut l = Listener::new(Proto::Tcp, "::".parse().unwrap(), 8080);
        l.pid = Some(7);
        l.uid = Some(501);
        l.name = "srv".into();
        l.args = Some("srv --port 8080".into());
        let mut quiet = l.clone();
        quiet.args = None;
        quiet.pid = None;
        let alert = Alert {
            state: State::Active,
            rule: "busy".into(),
            subject: "cpu".into(),
            since: 5,
            value: Some(95.0),
            op: ">".into(),
            msg: "cpu 95 > 90".into(),
            ..Alert::default()
        };
        let cleared = Alert { state: State::Cleared, until: Some(9), ..alert.clone() };
        let job = Job {
            lease: Some("L1".into()),
            label: "build".into(),
            unit: Some("u.scope".into()),
            agent: Some("wt1".into()),
            repo: Some("/r".into()),
            start: Some(10),
            end: None,
        };
        let bare = AgentSession { id: 9, kind: "codex".into(), state: AgentState::Other("paused".into()), ..AgentSession::default() };
        let kinds = vec![
            EventKind::AgentStarted(agent(true)),
            EventKind::AgentWorking(agent(false)),
            EventKind::AgentWaiting(AgentSession { state: AgentState::Idle, ..agent(false) }),
            EventKind::AgentEnded(AgentSession { state: AgentState::Gone, ..agent(true) }),
            EventKind::AgentEnded(bare),
            EventKind::JobStarted(job.clone()),
            EventKind::JobEnded(Job { end: Some(20), lease: None, agent: None, repo: None, start: None, ..job }),
            EventKind::ListenerOpened(l),
            EventKind::ListenerClosed(quiet),
            EventKind::AlertFired(alert),
            EventKind::AlertCleared(cleared),
            EventKind::Resync { dropped: 12 },
            EventKind::Unknown("disk.full".into()),
        ];
        let mut text = String::new();
        write_header(&mut text, 1234);
        for k in &kinds {
            write_line(&mut text, k);
        }
        assert_eq!(text.lines().count(), 1 + kinds.len(), "{text}");
        let got = parse(text.as_bytes()).unwrap();
        assert!(got.malformed.is_empty(), "{:?}", got.malformed);
        let want: Vec<Event> = kinds
            .into_iter()
            .map(|mut kind| {
                // a title's tab and newline come back as spaces
                if let EventKind::AgentStarted(a) | EventKind::AgentEnded(a) = &mut kind
                    && let Some(d) = &mut a.details
                {
                    d.title = Some("fix the flake".into());
                }
                Event { t_ms: 1234, kind }
            })
            .collect();
        assert_eq!((got.t_ms, got.events), (1234, want));
        // what is not known is not sent
        assert!(!text.contains("pid=0") && !text.contains("model=\t") && !text.contains("worktree="), "{text}");
    }

    #[test]
    fn unknown_names_and_malformed_lines_are_told_apart() {
        let got =
            parse(b"t=5\nev=disk.full\tx=1\nnoise\nev=job.started\tlease=L2\tlabel=b\tnew=1\nev=listener.opened\tproto=sctp\taddr=::\tport=1\nev=resync\n\n")
                .unwrap();
        assert_eq!(got.events.len(), 2, "{got:?}");
        assert_eq!(got.events[0].kind, EventKind::Unknown("disk.full".into()));
        assert!(matches!(&got.events[1].kind, EventKind::JobStarted(j) if j.lease.as_deref() == Some("L2") && j.end.is_none() && j.start.is_none()));
        let why: Vec<&str> = got.malformed.iter().map(|m| m.why).collect();
        assert_eq!(why, ["a field without =", "bad proto", "no dropped"]);
        assert_eq!(got.malformed[0].line, "noise");
        // the header is the frame's: without it, or not UTF-8, it is Corrupt
        assert_eq!(parse(b""), Err(Corrupt));
        assert_eq!(parse(b"ev=resync\tdropped=1\n"), Err(Corrupt));
        assert_eq!(parse(b"t=1\nev=resync\tdropped=\xff\n"), Err(Corrupt));
        assert_eq!(parse(b"t=1\n").unwrap().events, []);
        // a listener is known by its protocol, address and port; the
        // process is optional
        let l = parse(b"t=1\nev=listener.closed\tproto=udp\taddr=::1\tport=53\tname=\n").unwrap();
        assert!(matches!(&l.events[0].kind, EventKind::ListenerClosed(l) if l.port == 53 && l.pid.is_none() && l.uid.is_none()), "{l:?}");
        for (bad, why) in [
            ("ev=listener.opened\tport=53", "no proto"),
            ("ev=listener.opened\tproto=tcp\tport=53", "no addr"),
            ("ev=listener.opened\tproto=tcp\taddr=x\tport=53", "bad addr"),
            ("ev=listener.opened\tproto=tcp\taddr=::\tport=53\tpid=x", "bad pid"),
            ("kind=claude\tev=agent.started", "no ev"),
            ("ev=\tid=1", "no ev"),
            ("ev=agent.started\tkind=claude\tstate=working", "no id"),
            ("ev=agent.started\tid=x\tkind=claude\tstate=working", "bad id"),
            ("ev=agent.started\tid=1\tstate=working", "no kind"),
            ("ev=agent.started\tid=1\tkind=claude", "no state"),
            ("ev=agent.started\tid=1\tkind=claude\tstate=idle\tpid=-1", "bad pid"),
            ("ev=agent.started\tid=1\tkind=claude\tstate=idle\tlast=", "bad last"),
            ("ev=job.started\tlease=L1", "no label"),
            ("ev=job.ended\tlease=L1\tlabel=x\tend=later", "bad end"),
            ("ev=alert.fired\trule=x\tsince=1", "no alert state"),
            ("ev=alert.fired\tstate=active\trule=x", "no since"),
            ("ev=alert.fired\tstate=active\tsince=oops", "bad since"),
            ("ev=alert.cleared\tstate=cleared\tsince=1\tuntil=x", "bad until"),
            ("ev=alert.fired\tstate=active\tsince=1\tvalue=NaN", "bad value"),
            ("ev=alert.fired\tstate=active\tsince=1\tlimit=", "bad limit"),
            ("ev=resync\tdropped=-1", "bad dropped"),
        ] {
            assert_eq!(parse_line(bad).map_err(|m| m.why), Err(why), "{bad}");
        }
        // a job without a lease, known by its unit
        assert!(matches!(parse_line("ev=job.started\tlabel=x\tunit=u.scope"), Ok(EventKind::JobStarted(j)) if j.unit.as_deref() == Some("u.scope")));
        // without details, nothing of where the session runs
        let mut s = String::new();
        write_line(&mut s, &EventKind::AgentWaiting(agent(false)));
        assert!(!s.contains("session=") && !s.contains("cwd=") && !s.contains("details"), "{s}");
    }

    #[test]
    fn bounded_parse_counts_what_it_does_not_keep() {
        let mut text = String::from("t=1\n");
        for _ in 0..5 {
            text.push_str("x\nev=job.started\tlabel=a\n");
        }
        text.push_str("ev=resync\tdropped=7\n");
        let f = parse_bounded(text.as_bytes(), 2, 1).unwrap();
        assert_eq!((f.events.len(), f.dropped, f.malformed.len(), f.malformed_dropped), (2, 3 + 7, 1, 4));
        let all = parse(text.as_bytes()).unwrap();
        assert_eq!((all.events.len(), all.dropped, all.malformed.len()), (6, 0, 5));
        // a repeated key: the last counts, in the check as in the alert
        assert_eq!(parse_line("ev=alert.fired\tstate=active\tsince=1\tsince=oops").map_err(|m| m.why), Err("bad since"));
        assert!(parse_line("ev=alert.fired\tstate=active\tsince=oops\tsince=1").is_ok());
    }

    #[test]
    fn states_read_and_write() {
        for (name, st) in [("working", AgentState::Working), ("idle", AgentState::Idle), ("recent", AgentState::Recent), ("gone", AgentState::Gone)] {
            assert_eq!((AgentState::from_name(name).name(), AgentState::from_name(name)), (name, st));
        }
        assert_eq!(AgentState::from_name("paused"), AgentState::Other("paused".into()));
        assert!(AgentState::Idle.is_running() && !AgentState::Recent.is_running());
    }

    #[test]
    fn long_values_are_cut_on_a_character_boundary() {
        let mut s = String::new();
        let label = "é".repeat(MAX_VALUE);
        write_line(&mut s, &EventKind::JobStarted(Job { label, lease: Some("L1".into()), ..Job::default() }));
        let Ok(EventKind::JobStarted(j)) = parse_line(&s) else { panic!("{s}") };
        assert_eq!(j.label.len(), MAX_VALUE);
        assert!(Malformed::new(&"é".repeat(MAX_VALUE), "x").line.len() <= MAX_VALUE);
    }
}
