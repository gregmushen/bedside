//! Events (`H`, text): what changed on the host, pushed on a subscription
//! that asked for them ([`crate::Subscribe`] with
//! [`crate::SUBSCRIBE_EVENTS`]; docs/PROTOCOL.md, "Events").
//!
//! The first line is `t=<unix milliseconds>`, when the daemon saw the
//! changes. Every other line is one event: tab-separated `key=value` fields
//! in any order, the first `ev=<name>`. Unknown names and keys are ignored,
//! so a newer daemon's frames read fine; values hold no tabs or newlines.
//!
//! | `ev` | fields |
//! |------|--------|
//! | `agent.started`, `agent.working`, `agent.waiting`, `agent.ended` | `id`, `kind`, `state`, `pid`, `model`, `start`, `last`; with details also `details=1`, `session`, `cwd`, `repo`, `worktree`, `branch`, `title` |
//! | `job.started`, `job.ended` | `lease`, `label`, `unit`, `agent`, `repo` (empty where `[api] agent_details` withholds them), `start`; `end` when ended |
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
//! job.lease = "L7".into();
//! job.label = "build".into();
//! job.start = 1_800_000_000;
//! events::write_line(&mut text, &EventKind::JobStarted(job.clone()));
//! let got = events::parse(text.as_bytes());
//! assert_eq!(got.len(), 1);
//! assert_eq!(got[0].t_ms, 1_800_000_000_250);
//! assert_eq!(got[0].kind, EventKind::JobStarted(job));
//! ```

use crate::alerts::{self, Alert};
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
}

impl Event {
    /// An event seen at `t_ms` (Unix milliseconds).
    pub fn new(t_ms: i64, kind: EventKind) -> Event {
        Event { t_ms, kind }
    }
}

impl EventKind {
    /// The name on the wire (`ev=`).
    pub fn name(&self) -> &'static str {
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
        }
    }
}

/// A coding-agent session, as an event tells of it. Later versions may
/// add fields: build one from [`AgentSession::default`] and set the fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct AgentSession {
    /// the daemon's number for the session, the same in all its events
    /// and in the agents answer's `id` while the daemon runs, in every
    /// view (sessions are told apart by it where the session id is
    /// withheld)
    pub id: u64,
    /// the agent: `claude`, `codex`, `copilot`, `opencode`, ...
    pub kind: String,
    /// as the `g` answer names it: `working`, `idle` (running, waiting for
    /// input), `recent` (no process); `gone` in an `agent.ended` of a
    /// session no longer listed
    pub state: String,
    /// the agent's process (0: none found)
    pub pid: u32,
    /// the model it uses (empty: not known)
    pub model: String,
    /// when the session started, Unix seconds (0: not known)
    pub start: i64,
    /// its log's last write, Unix seconds (0: not known)
    pub last: i64,
    /// where it runs; None where `[api] agent_details` withholds it
    pub details: Option<AgentDetails>,
}

/// Where a session runs: sent where `[api] agent_details` allows, as for
/// `g`. Later versions may add fields: build one from
/// [`AgentDetails::default`] and set the fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct AgentDetails {
    /// the session's id (empty: a process without a log)
    pub session: String,
    /// its working directory
    pub cwd: String,
    /// the git repository root
    pub repo: String,
    /// the worktree, when not the main one
    pub worktree: String,
    /// the git branch
    pub branch: String,
    /// the session's title
    pub title: String,
}

/// An agent-coord job, as an event tells of it. Later versions may add
/// fields: build one from [`Job::default`] and set the fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Job {
    /// the lease id (`L123`)
    pub lease: String,
    /// its label
    pub label: String,
    /// its unit (empty: none)
    pub unit: String,
    /// the agent-coord agent that runs it (empty: withheld, as by `[api]
    /// agent_details`)
    pub agent: String,
    /// its repository (empty: not known, or withheld as `agent`)
    pub repo: String,
    /// when it started, Unix seconds
    pub start: i64,
    /// when it ended, Unix seconds (`job.ended` only)
    pub end: Option<i64>,
}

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

/// Start an events frame's text: `t=<unix ms>`.
pub fn write_header(out: &mut String, t_ms: i64) {
    let _ = writeln!(out, "t={t_ms}");
}

/// Append `e` as one line.
pub fn write_line(out: &mut String, e: &EventKind) {
    out.push_str("ev=");
    out.push_str(e.name());
    match e {
        EventKind::AgentStarted(a) | EventKind::AgentWorking(a) | EventKind::AgentWaiting(a) | EventKind::AgentEnded(a) => {
            let _ = write!(out, "\tid={}", a.id);
            field(out, "kind", &a.kind);
            field(out, "state", &a.state);
            let _ = write!(out, "\tpid={}", a.pid);
            field(out, "model", &a.model);
            let _ = write!(out, "\tstart={}\tlast={}", a.start, a.last);
            if let Some(d) = &a.details {
                out.push_str("\tdetails=1");
                for (k, v) in
                    [("session", &d.session), ("cwd", &d.cwd), ("repo", &d.repo), ("worktree", &d.worktree), ("branch", &d.branch), ("title", &d.title)]
                {
                    field(out, k, v);
                }
            }
            out.push('\n');
        }
        EventKind::JobStarted(j) | EventKind::JobEnded(j) => {
            for (k, v) in [("lease", &j.lease), ("label", &j.label), ("unit", &j.unit), ("agent", &j.agent), ("repo", &j.repo)] {
                field(out, k, v);
            }
            let _ = write!(out, "\tstart={}", j.start);
            if let Some(e) = j.end {
                let _ = write!(out, "\tend={e}");
            }
            out.push('\n');
        }
        EventKind::ListenerOpened(l) | EventKind::ListenerClosed(l) => {
            let _ = write!(out, "\tproto={}\taddr={}\tport={}", l.proto.name(), l.addr, l.port);
            for (k, v) in [("pid", l.pid), ("ppid", l.ppid), ("uid", l.uid)] {
                if let Some(v) = v {
                    let _ = write!(out, "\t{k}={v}");
                }
            }
            field(out, "name", &l.name);
            if let Some(a) = &l.args {
                field(out, "args", a);
            }
            out.push('\n');
        }
        EventKind::AlertFired(a) | EventKind::AlertCleared(a) => {
            out.push('\t');
            alerts::write_line(out, a);
        }
        EventKind::Resync { dropped } => {
            let _ = writeln!(out, "\tdropped={dropped}");
        }
    }
}

/// The value of `key` among a line's fields.
fn get<'a>(fields: &[(&str, &'a str)], key: &str) -> Option<&'a str> {
    fields.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// Parse one event line; None for a line that is not an event this crate
/// knows (no `ev`, an unknown name, or fields it needs missing). A
/// listener event needs `proto`, `addr` and `port`, which a daemon always
/// sends (a socket is known by them, from the kernel's tables, also when
/// its process cannot be read); `pid`, `ppid` and `uid` are each left out
/// when not known. One without them is not an event of a daemon.
pub fn parse_line(line: &str) -> Option<EventKind> {
    let line = line.trim_end_matches(['\r', '\n']);
    let fields: Vec<(&str, &str)> = line.split('\t').filter_map(|f| f.split_once('=')).collect();
    let s = |k: &str| get(&fields, k).unwrap_or("").to_string();
    let int = |k: &str| get(&fields, k).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let name = get(&fields, "ev")?;
    let agent = || AgentSession {
        id: get(&fields, "id").and_then(|v| v.parse().ok()).unwrap_or(0),
        kind: s("kind"),
        state: s("state"),
        pid: get(&fields, "pid").and_then(|v| v.parse().ok()).unwrap_or(0),
        model: s("model"),
        start: int("start"),
        last: int("last"),
        details: (get(&fields, "details") == Some("1")).then(|| AgentDetails {
            session: s("session"),
            cwd: s("cwd"),
            repo: s("repo"),
            worktree: s("worktree"),
            branch: s("branch"),
            title: s("title"),
        }),
    };
    let job = || Job {
        lease: s("lease"),
        label: s("label"),
        unit: s("unit"),
        agent: s("agent"),
        repo: s("repo"),
        start: int("start"),
        end: get(&fields, "end").and_then(|v| v.parse().ok()),
    };
    let listener = || -> Option<Listener> {
        let proto = Proto::from_name(get(&fields, "proto")?)?;
        let addr = get(&fields, "addr")?.parse().ok()?;
        let port = get(&fields, "port")?.parse().ok()?;
        let mut l = Listener::new(proto, addr, port);
        let num = |k: &str| get(&fields, k).and_then(|v| v.parse::<u32>().ok());
        l.pid = num("pid");
        l.ppid = num("ppid");
        l.uid = num("uid");
        l.name = s("name");
        l.args = get(&fields, "args").map(str::to_string);
        Some(l)
    };
    Some(match name {
        "agent.started" => EventKind::AgentStarted(agent()),
        "agent.working" => EventKind::AgentWorking(agent()),
        "agent.waiting" => EventKind::AgentWaiting(agent()),
        "agent.ended" => EventKind::AgentEnded(agent()),
        "job.started" => EventKind::JobStarted(job()),
        "job.ended" => EventKind::JobEnded(job()),
        "listener.opened" => EventKind::ListenerOpened(listener()?),
        "listener.closed" => EventKind::ListenerClosed(listener()?),
        "alert.fired" => EventKind::AlertFired(alerts::parse_line(line)?),
        "alert.cleared" => EventKind::AlertCleared(alerts::parse_line(line)?),
        "resync" => EventKind::Resync { dropped: get(&fields, "dropped").and_then(|v| v.parse().ok()).unwrap_or(0) },
        _ => return None,
    })
}

/// Parse a `H` payload: its events in order, each with the frame's time.
/// Lines that are not events this crate knows are skipped; bytes that are
/// not UTF-8 are replaced.
pub fn parse(payload: &[u8]) -> Vec<Event> {
    let text = String::from_utf8_lossy(payload);
    let mut t_ms = 0;
    let mut out = Vec::new();
    for line in text.lines() {
        if let Some(t) = line.strip_prefix("t=") {
            t_ms = t.trim().parse().unwrap_or(0);
        } else if let Some(kind) = parse_line(line) {
            out.push(Event { t_ms, kind });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::State;

    fn agent(details: bool) -> AgentSession {
        AgentSession {
            id: 3,
            kind: "claude".into(),
            state: "working".into(),
            pid: 4242,
            model: "opus".into(),
            start: 100,
            last: 160,
            details: details.then(|| AgentDetails {
                session: "abc-123".into(),
                cwd: "/src/x".into(),
                repo: "/src/x".into(),
                worktree: "".into(),
                branch: "main".into(),
                title: "fix\tthe\nflake".into(),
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
        let job = Job { lease: "L1".into(), label: "build".into(), unit: "u.scope".into(), agent: "wt1".into(), repo: "/r".into(), start: 10, end: None };
        let kinds = vec![
            EventKind::AgentStarted(agent(true)),
            EventKind::AgentWorking(agent(false)),
            EventKind::AgentWaiting(agent(false)),
            EventKind::AgentEnded(agent(true)),
            EventKind::JobStarted(job.clone()),
            EventKind::JobEnded(Job { end: Some(20), ..job }),
            EventKind::ListenerOpened(l),
            EventKind::ListenerClosed(quiet),
            EventKind::AlertFired(alert),
            EventKind::AlertCleared(cleared),
            EventKind::Resync { dropped: 12 },
        ];
        let mut text = String::new();
        write_header(&mut text, 1234);
        for k in &kinds {
            write_line(&mut text, k);
        }
        assert_eq!(text.lines().count(), 1 + kinds.len(), "{text}");
        let got = parse(text.as_bytes());
        let want: Vec<Event> = kinds
            .into_iter()
            .map(|mut kind| {
                // a title's tab and newline come back as spaces
                if let EventKind::AgentStarted(a) | EventKind::AgentEnded(a) = &mut kind
                    && let Some(d) = &mut a.details
                {
                    d.title = "fix the flake".into();
                }
                Event { t_ms: 1234, kind }
            })
            .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn unknown_names_keys_and_junk_are_skipped() {
        let got = parse(b"t=5\nev=disk.full\tx=1\nnoise\nev=job.started\tlease=L2\tnew=1\nev=listener.opened\tproto=sctp\taddr=::\tport=1\nev=resync\n");
        assert_eq!(got.len(), 2);
        assert!(matches!(&got[0].kind, EventKind::JobStarted(j) if j.lease == "L2" && j.end.is_none()));
        assert_eq!(got[1].kind, EventKind::Resync { dropped: 0 });
        assert!(parse(b"").is_empty());
        // a listener is known by its protocol, address and port; the
        // process is optional
        let l = parse(b"t=1\nev=listener.closed\tproto=udp\taddr=::1\tport=53\tname=\n");
        assert!(matches!(&l[0].kind, EventKind::ListenerClosed(l) if l.port == 53 && l.pid.is_none() && l.uid.is_none()), "{l:?}");
        for bad in ["ev=listener.opened\tport=53", "ev=listener.opened\tproto=tcp\tport=53", "ev=listener.opened\tproto=tcp\taddr=x\tport=53"] {
            assert_eq!(parse_line(bad), None, "{bad}");
        }
        // without details, nothing of where the session runs
        let mut s = String::new();
        write_line(&mut s, &EventKind::AgentWaiting(agent(false)));
        assert!(!s.contains("session=") && !s.contains("cwd=") && !s.contains("details"), "{s}");
    }

    #[test]
    fn long_values_are_cut_on_a_character_boundary() {
        let mut s = String::new();
        let label = "é".repeat(MAX_VALUE);
        write_line(&mut s, &EventKind::JobStarted(Job { label, ..Job::default() }));
        let Some(EventKind::JobStarted(j)) = parse_line(&s) else { panic!("{s}") };
        assert_eq!(j.label.len(), MAX_VALUE);
    }
}
