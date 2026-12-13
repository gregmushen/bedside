//! The coding-agents answer (`g` → `G`, JSON): the agent sessions running
//! on the host, token totals per agent kind (today, per period, per day,
//! per requested range), plan limits and the host's tokens per minute
//! (docs/PROTOCOL.md, "`G` object"). [`usage`](crate::usage) builds the
//! request.
//!
//! [`parse`] reads the answer into an [`Agents`]. Members it does not know
//! are ignored and a member of the wrong type reads as missing, so a newer
//! daemon's answer reads fine; what an older daemon does not send is
//! `None` (or empty). A payload that is not a JSON object is
//! [`Corrupt`]. [`write()`] writes one as a daemon does (for a test double
//! of a daemon).
//!
//! ```
//! use bedside_proto::agents::{self, Agents, Session, SessionState, Tokens, Usage};
//!
//! let s = Session::new("claude", SessionState::Working).with_model("model-a").with_cost(1.25).with_tokens(Tokens::default().with_output(800).with_total(900));
//! let a = Agents::default().with_t(1_800_000_000).with_live([s]).with_today([Usage::new("claude").with_sessions(1)]);
//! let mut text = String::new();
//! agents::write(&mut text, &a);
//! let got = agents::parse(text.as_bytes()).unwrap();
//! assert_eq!(got, a);
//! assert_eq!(got.working().count(), 1);
//! assert_eq!(got.live[0].tokens.total, 900);
//! ```
use crate::codec::Corrupt;
use crate::json::Value;
use crate::json::read as r;
use crate::json::write::Obj;

/// What a session is doing. Later versions may add states.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SessionState {
    /// its log was written in the last 30 s, its process tree is above 5 %
    /// CPU, or a turn (its own or a subagent's) is still open
    Working,
    /// a process, not working
    Idle,
    /// no process: a log written in the last 15 minutes
    Recent,
    /// a state this version does not know, by its name
    Other(String),
}

impl Default for SessionState {
    fn default() -> Self {
        SessionState::Other(String::new())
    }
}

impl SessionState {
    /// The state of its name on the wire.
    pub fn from_name(s: &str) -> SessionState {
        match s {
            "working" => SessionState::Working,
            "idle" => SessionState::Idle,
            "recent" => SessionState::Recent,
            o => SessionState::Other(o.to_string()),
        }
    }

    /// The name on the wire.
    pub fn name(&self) -> &str {
        match self {
            SessionState::Working => "working",
            SessionState::Idle => "idle",
            SessionState::Recent => "recent",
            SessionState::Other(s) => s,
        }
    }
}

/// Token counts: of a session, or summed in a [`Usage`] row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Tokens {
    /// fresh input (`in`)
    pub input: u64,
    /// output (`out`)
    pub output: u64,
    /// input read from the cache (`cache_r`)
    pub cache_read: u64,
    /// input written to the cache (`cache_w`)
    pub cache_write: u64,
    /// reasoning, where the agent logs it apart (`reason`; also counted in
    /// `output`)
    pub reasoning: u64,
    /// the first four summed (`tok`)
    pub total: u64,
}

/// A running (or recently written) agent session of `live`.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Session {
    /// the agent (`claude`, `codex`, ...)
    pub kind: String,
    /// the daemon's number for the session: the same while the daemon
    /// runs, in every view and in events; it says nothing of the session id
    pub id: u64,
    /// its process (None: no process found)
    pub pid: Option<u32>,
    /// working, idle or recent; sessions come working first
    pub state: SessionState,
    /// the model of its last response
    pub model: String,
    /// when it started and when its log was last written, Unix seconds
    pub start: i64,
    /// see [`Session::start`]
    pub last: i64,
    /// its subagents, and those with a turn open
    pub subagents: u32,
    /// see [`Session::subagents`]
    pub subs_active: u32,
    /// processes in its tree
    pub procs: u32,
    /// CPU of its process tree, % of a core (None until two readings, or
    /// without a process)
    pub cpu: Option<f64>,
    /// resident memory of its process tree, bytes
    pub rss: Option<u64>,
    /// tokens per minute lately
    pub tok_min: f64,
    /// the session's tokens
    pub tokens: Tokens,
    /// its cost, USD (None: a model without a price)
    pub cost: Option<f64>,
    /// the agent's session id: with details only (docs/PROTOCOL.md,
    /// `[api] agent_details`), as are the five below
    pub session: Option<String>,
    /// its working directory
    pub cwd: Option<String>,
    /// its repository (git root)
    pub repo: Option<String>,
    /// its worktree's name
    pub worktree: Option<String>,
    /// its branch
    pub branch: Option<String>,
    /// its title
    pub title: Option<String>,
    /// its tokens per minute, oldest first (empty: none lately)
    pub spark: Vec<u64>,
    /// the agent-coord jobs it runs (lease ids)
    pub jobs: Vec<String>,
    /// their CPU hours (None: no jobs)
    pub jobs_cpu_h: Option<f64>,
    /// their peak memory, bytes (None: no jobs)
    pub jobs_mem_peak: Option<u64>,
}

impl Session {
    /// A session of agent `kind` in `state`; the rest from `Default`.
    pub fn new(kind: impl Into<String>, state: SessionState) -> Session {
        Session { kind: kind.into(), state, ..Session::default() }
    }
}

/// Usage summed over a span: a row of `today`, of a period, of `days` or
/// of a range. Per kind; `days` rows and the rows of a range by key
/// ([`usage::BY_KEY`](crate::usage::BY_KEY)) are per kind, model and
/// repository too.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Usage {
    /// the agent
    pub kind: String,
    /// the local day (`YYYY-MM-DD`; `days` rows)
    pub day: Option<String>,
    /// the model (`days` rows, ranges by key)
    pub model: Option<String>,
    /// the repository (`days` rows and ranges by key, with details; empty:
    /// none)
    pub repo: Option<String>,
    /// the tokens
    pub tokens: Tokens,
    /// cost, USD (None: no token of it has a price)
    pub cost: Option<f64>,
    /// requests to the model (None: an older daemon)
    pub reqs: Option<u64>,
    /// sessions (each counted once per local day of the daemon's machine)
    pub sessions: u64,
    /// minutes with activity (None: an older daemon)
    pub active_min: Option<f64>,
    /// models among these tokens that have no price (today's and the
    /// periods' rows of newer daemons)
    pub unpriced: Vec<String>,
    /// includes an older version's per-day total of a day whose logs were
    /// gone (that whole day sits at the start of its local day)
    pub approx: bool,
}

impl Usage {
    /// A row of agent `kind`; the rest from `Default`.
    pub fn new(kind: impl Into<String>) -> Usage {
        Usage { kind: kind.into(), ..Usage::default() }
    }
}

/// Totals per kind over a named period (`periods`, with
/// [`AGENTS_PERIODS`](crate::AGENTS_PERIODS)).
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Period {
    /// `today`, `yesterday`, `7d`, `30d` or `<days>d`
    pub name: String,
    /// its first local day (`YYYY-MM-DD`)
    pub from: String,
    /// its rows, one per kind
    pub kinds: Vec<Usage>,
}

/// The sums of one requested range (`ranges`).
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct RangeUsage {
    /// the range, Unix seconds: the buckets that start in `[from, to)`
    pub from: i64,
    /// see [`RangeUsage::from`]
    pub to: i64,
    /// per kind, or per kind, model and repository, as asked
    pub rows: Vec<Usage>,
}

/// A plan-limit reading, where the agent's log records it.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Limit {
    /// the agent
    pub kind: String,
    /// the limit (`5h`, `week`)
    pub name: String,
    /// used, %
    pub used_pct: f64,
    /// when it resets, Unix seconds
    pub resets_at: i64,
    /// when it was read, Unix seconds
    pub ts: i64,
}

/// How the daemon looks at the agents' logs.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Scan {
    /// `inotify`, `fsevents` or `poll`
    pub mode: String,
    /// log directories known
    pub dirs: u64,
    /// of them, those whose changes the system reports
    pub watched: u64,
    /// logs known
    pub logs: u64,
    /// stats, opens and directory reads of logs since the daemon started
    pub fs_ops: u64,
    /// passes over the logs since the daemon started
    pub passes: u64,
}

/// A parsed `G` answer.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Agents {
    /// the daemon's time when it answered
    pub t: i64,
    /// whether repository paths, worktrees, branches, working
    /// directories, session ids and titles are included
    pub details: bool,
    /// read from the agents' files without a daemon (bedside's own
    /// `bedside agents`; a daemon does not send it)
    pub offline: bool,
    /// the agents with logs on the host
    pub kinds: Vec<String>,
    /// the sessions, working first (at most 64)
    pub live: Vec<Session>,
    /// the models of `live` sessions whose cost is None because they have
    /// no price
    pub unpriced: Vec<String>,
    /// today's totals per kind
    pub today: Vec<Usage>,
    /// totals per kind per period ([`AGENTS_PERIODS`](crate::AGENTS_PERIODS))
    pub periods: Vec<Period>,
    /// with periods: the first local day kept (`YYYY-MM-DD`)
    pub oldest: Option<String>,
    /// per-day rows since the request's `since`
    pub days: Vec<Usage>,
    /// the sums of the request's ranges, in order
    pub ranges: Vec<RangeUsage>,
    /// with ranges: the first bucket kept, Unix seconds
    pub oldest_t: Option<i64>,
    /// plan limits
    pub limits: Vec<Limit>,
    /// the host's tokens per minute over the last hour, oldest first
    pub spark: Vec<u64>,
    /// how the logs are looked at
    pub scan: Option<Scan>,
    /// why the daemon saves none of its agent totals (it counts from
    /// scratch in memory)
    pub unsaved: Option<String>,
    /// the daemon is reading every log again from its start (converting
    /// an older store): totals are still growing
    pub rebuilding: bool,
}

impl Agents {
    /// The sessions working now.
    pub fn working(&self) -> impl Iterator<Item = &Session> {
        self.live.iter().filter(|s| s.state == SessionState::Working)
    }
}

with_fields!(Tokens {
    with_input => input = u64,
    with_output => output = u64,
    with_cache_read => cache_read = u64,
    with_cache_write => cache_write = u64,
    with_reasoning => reasoning = u64,
    with_total => total = u64,
});
with_fields!(Session {
    with_kind => kind: String,
    with_id => id = u64,
    with_state => state = SessionState,
    with_model => model: String,
    with_start => start = i64,
    with_last => last = i64,
    with_subagents => subagents = u32,
    with_subs_active => subs_active = u32,
    with_procs => procs = u32,
    with_tok_min => tok_min = f64,
    with_tokens => tokens = Tokens,
    with_spark => spark: Vec<u64>,
    with_jobs => jobs: Vec<String>,
} opt {
    with_pid => pid = u32,
    with_cpu => cpu = f64,
    with_rss => rss = u64,
    with_cost => cost = f64,
    with_session => session: String,
    with_cwd => cwd: String,
    with_repo => repo: String,
    with_worktree => worktree: String,
    with_branch => branch: String,
    with_title => title: String,
    with_jobs_cpu_h => jobs_cpu_h = f64,
    with_jobs_mem_peak => jobs_mem_peak = u64,
});
with_fields!(Usage {
    with_kind => kind: String,
    with_tokens => tokens = Tokens,
    with_sessions => sessions = u64,
    with_unpriced => unpriced: Vec<String>,
    with_approx => approx = bool,
} opt {
    with_day => day: String,
    with_model => model: String,
    with_repo => repo: String,
    with_cost => cost = f64,
    with_reqs => reqs = u64,
    with_active_min => active_min = f64,
});
with_fields!(Period { with_name => name: String, with_from => from: String, with_kinds => kinds: Vec<Usage> });
with_fields!(RangeUsage { with_from => from = i64, with_to => to = i64, with_rows => rows: Vec<Usage> });
with_fields!(Limit {
    with_kind => kind: String,
    with_name => name: String,
    with_used_pct => used_pct = f64,
    with_resets_at => resets_at = i64,
    with_ts => ts = i64,
});
with_fields!(Scan {
    with_mode => mode: String,
    with_dirs => dirs = u64,
    with_watched => watched = u64,
    with_logs => logs = u64,
    with_fs_ops => fs_ops = u64,
    with_passes => passes = u64,
});
with_fields!(Agents {
    with_t => t = i64,
    with_details => details = bool,
    with_offline => offline = bool,
    with_kinds => kinds: Vec<String>,
    with_live => live: Vec<Session>,
    with_unpriced => unpriced: Vec<String>,
    with_today => today: Vec<Usage>,
    with_periods => periods: Vec<Period>,
    with_days => days: Vec<Usage>,
    with_ranges => ranges: Vec<RangeUsage>,
    with_limits => limits: Vec<Limit>,
    with_spark => spark: Vec<u64>,
    with_rebuilding => rebuilding = bool,
} opt {
    with_oldest => oldest: String,
    with_oldest_t => oldest_t = i64,
    with_scan => scan = Scan,
    with_unsaved => unsaved: String,
});

/// Parse a `G` payload: a JSON object, else [`Corrupt`].
pub fn parse(payload: &[u8]) -> Result<Agents, Corrupt> {
    Ok(from_value(&r::object(payload)?))
}

/// An [`Agents`] from a `G` answer already parsed as JSON (an object; any
/// other value reads as an empty answer).
pub fn from_value(v: &Value) -> Agents {
    Agents {
        t: r::i(v, "t"),
        details: r::flag(v, "details"),
        offline: r::flag(v, "offline"),
        kinds: r::texts(v, "kinds"),
        live: r::objects(v, "live", session),
        unpriced: r::texts(v, "unpriced"),
        today: r::objects(v, "today", usage),
        periods: r::objects(v, "periods", |p| Period { name: r::text(p, "name"), from: r::text(p, "from"), kinds: r::objects(p, "kinds", usage) }),
        oldest: r::opt_text(v, "oldest"),
        days: r::objects(v, "days", usage),
        ranges: r::objects(v, "ranges", |g| RangeUsage { from: r::i(g, "from"), to: r::i(g, "to"), rows: r::objects(g, "rows", usage) }),
        oldest_t: r::opt_i64(v, "oldest_t"),
        limits: r::objects(v, "limits", |l| Limit {
            kind: r::text(l, "kind"),
            name: r::text(l, "name"),
            used_pct: r::f(l, "used_pct"),
            resets_at: r::i(l, "resets_at"),
            ts: r::i(l, "ts"),
        }),
        spark: r::arr(v, "spark").iter().map(|x| x.as_f64().filter(|x| x.is_finite()).map_or(0, r::to_u64)).collect(),
        scan: v.get("scan").filter(|s| matches!(s, Value::Obj(_))).map(|s| Scan {
            mode: r::text(s, "mode"),
            dirs: r::u(s, "dirs"),
            watched: r::u(s, "watched"),
            logs: r::u(s, "logs"),
            fs_ops: r::u(s, "fs_ops"),
            passes: r::u(s, "passes"),
        }),
        unsaved: r::opt_text(v, "unsaved"),
        rebuilding: r::flag(v, "rebuilding"),
    }
}

fn tokens(o: &Value) -> Tokens {
    Tokens {
        input: r::u(o, "in"),
        output: r::u(o, "out"),
        cache_read: r::u(o, "cache_r"),
        cache_write: r::u(o, "cache_w"),
        reasoning: r::u(o, "reason"),
        total: r::u(o, "tok"),
    }
}

fn session(o: &Value) -> Session {
    let small = |k: &str| u32::try_from(r::u(o, k)).unwrap_or(u32::MAX);
    Session {
        kind: r::text(o, "kind"),
        id: r::u(o, "id"),
        pid: r::opt_u64(o, "pid").filter(|&p| p > 0).and_then(|p| u32::try_from(p).ok()),
        state: SessionState::from_name(o.str_of("state")),
        model: r::text(o, "model"),
        start: r::i(o, "start"),
        last: r::i(o, "last"),
        subagents: small("subagents"),
        subs_active: small("subs_active"),
        procs: small("procs"),
        cpu: r::num(o, "cpu"),
        rss: r::opt_u64(o, "rss"),
        tok_min: r::f(o, "tok_min"),
        tokens: tokens(o),
        cost: r::num(o, "cost"),
        session: r::opt_text(o, "session"),
        cwd: r::opt_text(o, "cwd"),
        repo: r::opt_text(o, "repo"),
        worktree: r::opt_text(o, "worktree"),
        branch: r::opt_text(o, "branch"),
        title: r::opt_text(o, "title"),
        spark: r::arr(o, "spark").iter().map(|x| x.as_f64().filter(|x| x.is_finite()).map_or(0, r::to_u64)).collect(),
        jobs: r::texts(o, "jobs"),
        jobs_cpu_h: r::num(o, "jobs_cpu_h"),
        jobs_mem_peak: r::opt_u64(o, "jobs_mem_peak"),
    }
}

fn usage(o: &Value) -> Usage {
    Usage {
        kind: r::text(o, "kind"),
        day: r::opt_text(o, "day"),
        model: r::opt_text(o, "model"),
        repo: r::opt_text(o, "repo"),
        tokens: tokens(o),
        cost: r::num(o, "cost"),
        reqs: r::opt_u64(o, "reqs"),
        sessions: r::u(o, "sessions"),
        active_min: r::num(o, "active_min"),
        unpriced: r::texts(o, "unpriced"),
        approx: r::flag(o, "approx"),
    }
}

/// Write `a` as a `G` answer's JSON, the members as a daemon writes them
/// (an empty `unsaved`-like optional member is left out).
pub fn write(out: &mut String, a: &Agents) {
    let mut o = Obj::new(out);
    o.int("t", a.t).flag("details", a.details);
    if a.offline {
        o.flag("offline", true);
    }
    o.texts("kinds", &a.kinds).list("live", &a.live, write_session).texts("unpriced", &a.unpriced).list("today", &a.today, write_usage);
    if !a.periods.is_empty() {
        o.list("periods", &a.periods, |out, p| {
            Obj::new(out).text("name", &p.name).text("from", &p.from).list("kinds", &p.kinds, write_usage).end();
        });
    }
    o.opt_text("oldest", a.oldest.as_deref());
    o.list("limits", &a.limits, |out, l| {
        Obj::new(out).text("kind", &l.kind).text("name", &l.name).num("used_pct", l.used_pct).int("resets_at", l.resets_at).int("ts", l.ts).end();
    });
    o.list("spark", &a.spark, |out, x| out.push_str(&x.to_string()));
    o.list("days", &a.days, write_usage);
    if !a.ranges.is_empty() {
        o.list("ranges", &a.ranges, |out, g| {
            Obj::new(out).int("from", g.from).int("to", g.to).list("rows", &g.rows, write_usage).end();
        });
    }
    if let Some(t) = a.oldest_t {
        o.int("oldest_t", t);
    }
    if a.rebuilding {
        o.flag("rebuilding", true);
    }
    if let Some(s) = &a.scan {
        let w = o.key("scan");
        Obj::new(w)
            .text("mode", &s.mode)
            .int("dirs", s.dirs)
            .int("watched", s.watched)
            .int("logs", s.logs)
            .int("fs_ops", s.fs_ops)
            .int("passes", s.passes)
            .end();
    }
    o.opt_text("unsaved", a.unsaved.as_deref());
    o.end();
}

fn write_tokens(o: &mut Obj<'_>, t: &Tokens) {
    o.int("in", t.input).int("out", t.output).int("cache_r", t.cache_read).int("cache_w", t.cache_write).int("reason", t.reasoning).int("tok", t.total);
}

fn write_session(out: &mut String, s: &Session) {
    let mut o = Obj::new(out);
    o.text("kind", &s.kind).int("id", s.id).int("pid", s.pid.unwrap_or(0)).text("state", s.state.name()).text("model", &s.model);
    for (k, v) in [("session", &s.session), ("cwd", &s.cwd), ("repo", &s.repo), ("worktree", &s.worktree), ("branch", &s.branch), ("title", &s.title)] {
        o.opt_text(k, v.as_deref());
    }
    o.int("start", s.start).int("last", s.last).int("subagents", s.subagents).int("subs_active", s.subs_active).int("procs", s.procs);
    o.num_or_null("cpu", s.cpu).num_or_null("rss", s.rss.map(|m| m as f64)).num("tok_min", s.tok_min);
    write_tokens(&mut o, &s.tokens);
    o.num_or_null("cost", s.cost);
    if !s.spark.is_empty() {
        o.list("spark", &s.spark, |out, x| out.push_str(&x.to_string()));
    }
    if !s.jobs.is_empty() {
        o.texts("jobs", &s.jobs);
    }
    o.opt_num("jobs_cpu_h", s.jobs_cpu_h).opt_num("jobs_mem_peak", s.jobs_mem_peak.map(|m| m as f64));
    o.end();
}

fn write_usage(out: &mut String, u: &Usage) {
    let mut o = Obj::new(out);
    o.opt_text("day", u.day.as_deref()).text("kind", &u.kind).opt_text("model", u.model.as_deref()).opt_text("repo", u.repo.as_deref());
    write_tokens(&mut o, &u.tokens);
    o.num_or_null("cost", u.cost);
    if let Some(n) = u.reqs {
        o.int("reqs", n);
    }
    o.int("sessions", u.sessions).opt_num("active_min", u.active_min);
    if !u.unpriced.is_empty() {
        o.texts("unpriced", &u.unpriced);
    }
    if u.approx {
        o.flag("approx", true);
    }
    o.end();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shape of a daemon's answer (made-up values), with members this
    /// version does not know.
    const ANSWER: &str = r#"{"t":1800000000,"details":true,"kinds":["claude","codex"],
      "live":[{"kind":"claude","id":3,"pid":4242,"state":"working","model":"model-a","session":"s-1","cwd":"/w/proj/sub","repo":"/w/proj","worktree":"wt-a","branch":"feat","title":"A title",
               "start":1799990000,"last":1799999990,"subagents":2,"subs_active":1,"procs":5,"cpu":12.5,"rss":314572800,"tok_min":4500,
               "in":10,"out":20,"cache_r":3000,"cache_w":40,"reason":5,"tok":3070,"cost":1.25,"spark":[0,100,4500],"jobs":["L42"],"jobs_cpu_h":0.5,"jobs_mem_peak":1073741824,"future":{"x":1}},
              {"kind":"codex","id":4,"pid":0,"state":"napping","model":"model-b","start":0,"last":1799999000,"subagents":0,"subs_active":0,"procs":0,"cpu":null,"rss":null,"tok_min":0,"in":1,"out":2,"cache_r":3,"cache_w":4,"reason":0,"tok":10,"cost":null},
              "not an object"],
      "unpriced":["model-b"],
      "today":[{"kind":"claude","in":1,"out":2,"cache_r":3,"cache_w":4,"reason":0,"tok":10,"cost":0.5,"reqs":7,"sessions":1,"active_min":12},
               {"kind":"codex","in":1,"out":2,"cache_r":3,"cache_w":4,"reason":0,"tok":10,"cost":null,"sessions":1,"unpriced":["model-b"]}],
      "periods":[{"name":"today","from":"2027-01-15","kinds":[]},{"name":"7d","from":"2027-01-09","kinds":[{"kind":"claude","tok":99,"sessions":4}]}],
      "oldest":"2026-12-01",
      "limits":[{"kind":"codex","name":"5h","used_pct":91.0,"resets_at":1800003600,"ts":1799999000}],
      "spark":[0,5,10.4,null],
      "days":[{"day":"2027-01-15","kind":"claude","model":"model-a","repo":"/w/proj","in":1,"out":2,"cache_r":3,"cache_w":4,"reason":0,"tok":10,"cost":0.5,"reqs":1,"sessions":1,"active_min":3,"approx":true}],
      "ranges":[{"from":1799971200,"to":1800057600,"rows":[{"kind":"claude","tok":10,"sessions":1}]}],"oldest_t":1790000100,
      "rebuilding":true,"scan":{"mode":"fsevents","dirs":4,"watched":3,"logs":120,"fs_ops":5000,"passes":77},"unsaved":"newer format","new_member":[1,2]}"#;

    #[test]
    fn reads_every_member_and_skips_what_it_does_not_know() {
        let a = parse(ANSWER.as_bytes()).unwrap();
        assert_eq!((a.t, a.details, a.offline, a.kinds.len()), (1_800_000_000, true, false, 2));
        assert_eq!(a.live.len(), 2, "the element that is not an object is skipped");
        let s = &a.live[0];
        assert_eq!((s.kind.as_str(), s.id, s.pid, &s.state, s.model.as_str()), ("claude", 3, Some(4242), &SessionState::Working, "model-a"));
        assert_eq!((s.session.as_deref(), s.cwd.as_deref(), s.repo.as_deref()), (Some("s-1"), Some("/w/proj/sub"), Some("/w/proj")));
        assert_eq!((s.worktree.as_deref(), s.branch.as_deref(), s.title.as_deref()), (Some("wt-a"), Some("feat"), Some("A title")));
        assert_eq!((s.start, s.last, s.subagents, s.subs_active, s.procs), (1_799_990_000, 1_799_999_990, 2, 1, 5));
        assert_eq!((s.cpu, s.rss, s.tok_min, s.cost), (Some(12.5), Some(314_572_800), 4500.0, Some(1.25)));
        assert_eq!(s.tokens, Tokens { input: 10, output: 20, cache_read: 3000, cache_write: 40, reasoning: 5, total: 3070 });
        assert_eq!(
            (s.spark.as_slice(), s.jobs.as_slice(), s.jobs_cpu_h, s.jobs_mem_peak),
            (&[0, 100, 4500][..], &["L42".to_string()][..], Some(0.5), Some(1 << 30))
        );
        let b = &a.live[1];
        assert_eq!((b.pid, &b.state, b.cpu, b.rss, b.cost, b.session.as_deref()), (None, &SessionState::Other("napping".into()), None, None, None, None));
        assert_eq!(b.state.name(), "napping");
        assert_eq!(a.working().count(), 1);
        assert_eq!(a.unpriced, ["model-b"]);
        assert_eq!((a.today[0].reqs, a.today[0].active_min, a.today[0].cost), (Some(7), Some(12.0), Some(0.5)));
        assert_eq!((a.today[1].reqs, a.today[1].active_min, a.today[1].cost, a.today[1].unpriced.as_slice()), (None, None, None, &["model-b".to_string()][..]));
        assert_eq!((a.periods.len(), a.periods[1].name.as_str(), a.periods[1].from.as_str(), a.periods[1].kinds[0].tokens.total), (2, "7d", "2027-01-09", 99));
        assert_eq!(a.oldest.as_deref(), Some("2026-12-01"));
        assert_eq!(a.limits, [Limit::default().with_kind("codex").with_name("5h").with_used_pct(91.0).with_resets_at(1_800_003_600).with_ts(1_799_999_000)]);
        assert_eq!(a.spark, [0, 5, 10, 0], "a fraction rounds, null is 0");
        let d = &a.days[0];
        assert_eq!((d.day.as_deref(), d.model.as_deref(), d.repo.as_deref(), d.approx), (Some("2027-01-15"), Some("model-a"), Some("/w/proj"), true));
        assert_eq!((a.ranges[0].from, a.ranges[0].to, a.ranges[0].rows.len(), a.oldest_t), (1_799_971_200, 1_800_057_600, 1, Some(1_790_000_100)));
        assert!(a.rebuilding);
        assert_eq!(a.scan, Some(Scan { mode: "fsevents".into(), dirs: 4, watched: 3, logs: 120, fs_ops: 5000, passes: 77 }));
        assert_eq!(a.unsaved.as_deref(), Some("newer format"));
    }

    #[test]
    fn writes_what_it_reads() {
        let a = parse(ANSWER.as_bytes()).unwrap();
        let mut text = String::new();
        write(&mut text, &a);
        assert_eq!(parse(text.as_bytes()).unwrap(), a, "{text}");
        // an empty answer, and an older daemon's: what it lacks is empty
        let mut text = String::new();
        write(&mut text, &Agents::default());
        assert_eq!(parse(text.as_bytes()).unwrap(), Agents::default());
        let old = parse(br#"{"t":5,"live":[],"today":[{"kind":"pi","tok":3}]}"#).unwrap();
        assert_eq!((old.t, old.today[0].tokens.total, old.today[0].reqs, old.scan.is_none(), old.periods.len()), (5, 3, None, true, 0));
    }

    #[test]
    fn what_is_not_an_object_is_corrupt_and_wrong_types_read_as_missing() {
        for bad in [&b"not json"[..], b"[1]", b"\"x\"", b"\xff", b"", b"{\"t\":1"] {
            assert_eq!(parse(bad), Err(Corrupt), "{bad:?}");
        }
        let a =
            parse(br#"{"t":"soon","details":1,"live":[{"kind":7,"pid":-3,"cpu":"x","in":-5,"subagents":1e12}],"today":{"kind":"claude"},"scan":[]}"#).unwrap();
        assert_eq!((a.t, a.details, a.today.len(), a.scan.is_none()), (0, false, 0, true));
        let s = &a.live[0];
        assert_eq!((s.kind.as_str(), s.pid, s.cpu, s.tokens.input, s.subagents), ("", None, None, 0, u32::MAX));
    }
}
