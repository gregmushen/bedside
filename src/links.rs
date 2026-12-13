//! Links between agent sessions and agent-coord jobs: the one place where
//! agent tracking and job tracking meet. The link types are plain data; the
//! functions below are the only code that needs both trackers: a build
//! without one of them gets its stand-in (`crate::features`), never present,
//! so the links are empty. Also the plain data the trackers hand to alert
//! rules (`jobs.done`, `agents.waiting`), so neither tracker depends on the
//! alerts feature.

/// Lightweight summary of a live job for linking with live agent sessions.
#[derive(Clone, Debug, Default)]
pub struct JobLink {
    pub lease: String,
    pub label: String,
    pub agent: String,
    pub repo: String,
    pub pid: i32,
    pub cpu_h: f64,
    pub mem_peak: u64,
    /// when the job started (Unix seconds) and its unit, for the daemon's
    /// job events
    pub start: i64,
    pub unit: String,
}

/// Agent session matched to a live job lease (for `req::JOBS` JSON).
#[derive(Clone, Debug, Default)]
pub struct AgentLink {
    pub lease: String,
    pub kind: String,
    pub session: String,
}

/// A job that ended, for `jobs.done` alert rules
/// (`JobsTracker::take_ended`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JobEnd {
    pub lease: String,
    pub label: String,
    pub agent: String,
    pub start: i64,
    pub end: i64,
    /// it held the GPU lock or used the GPU (time or memory measured)
    pub gpu: bool,
}

/// A coding-agent session waiting for input, for `agents.waiting` alert
/// rules (`AgentsTracker::waiting`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentWaiting {
    pub kind: &'static str,
    pub session: String,
    /// waiting since (its log's last write)
    pub since: i64,
    /// where it runs: the repository (and worktree), or the directory
    pub place: String,
    pub title: String,
}

/// The daemon's number for a coding-agent session (`id` in the agents
/// answer and in events): the same for the session while the daemon runs,
/// in every view, and of no use for finding its session id (a hash under
/// a key drawn at start). A session without a log is known by its process.
/// Under 2^53, so that JSON numbers hold it exactly.
pub fn agent_session_id(kind: &str, session: &str, pid: i32) -> u64 {
    use std::hash::{BuildHasher, Hash, Hasher};
    static KEY: std::sync::OnceLock<std::collections::hash_map::RandomState> = std::sync::OnceLock::new();
    let mut h = KEY.get_or_init(std::collections::hash_map::RandomState::new).build_hasher();
    kind.hash(&mut h);
    if session.is_empty() {
        pid.hash(&mut h);
    } else {
        session.hash(&mut h);
    }
    (h.finish() >> 11).max(1)
}

/// A coding-agent session as the agents answer lists it, for the daemon's
/// events (`AgentsTracker::sessions`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentSnap {
    pub kind: &'static str,
    /// the session id (empty: a process without a log)
    pub session: String,
    pub pid: i32,
    /// `working`, `idle` or `recent`, as in the agents answer
    pub state: &'static str,
    pub model: String,
    pub start: i64,
    pub last: i64,
    pub cwd: String,
    pub repo: String,
    pub worktree: String,
    pub branch: String,
    pub title: String,
}

/// Agent sessions matched to the live jobs of `jobs`, for the jobs answer:
/// none without agent tracking.
pub fn agents_for_jobs(agents: Option<&mut crate::features::AgentsTracker>, jobs: &crate::features::JobsTracker, now: i64, details: bool) -> Vec<AgentLink> {
    match agents {
        Some(a) => a.match_jobs(now, &jobs.live_links(), details),
        None => Vec::new(),
    }
}

/// The live jobs to link onto agent sessions, for the agents answer: none
/// without job tracking.
pub fn jobs_for_agents(jobs: Option<&crate::features::JobsTracker>) -> Vec<JobLink> {
    jobs.map(|j| j.live_links()).unwrap_or_default()
}
