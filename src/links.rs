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

/// The one group of a `j` answer with `JOBS_GROUPS` in the safe view
/// (`[api] agent_details` withheld): the finished jobs are not told apart
/// by label there.
pub const ALL_JOBS: &str = "all jobs";

/// Most jobs numbered one after another (`job_label`); past it a job's
/// number comes from a keyed hash, so that the map stays bounded.
const JOB_NAMES_MAX: usize = 100_000;

/// A job's label in the safe view (`[api] agent_details` withheld): "job
/// N", for the job's lease id (`key`; its unit for a job without one). The
/// same lease keeps its number while the daemon runs, in every answer,
/// event and alert; numbers go up in the order the daemon first shows the
/// jobs, so nothing of the real label (not its length, not a prefix) is in
/// it. Past `JOB_NAMES_MAX` jobs, a keyed hash (as for agent session ids)
/// numbers the rest from there on.
pub fn job_label(key: &str) -> String {
    use std::collections::HashMap;
    use std::hash::BuildHasher;
    use std::sync::{Mutex, OnceLock};
    static NAMES: OnceLock<Mutex<(HashMap<String, u64>, std::collections::hash_map::RandomState)>> = OnceLock::new();
    let m = NAMES.get_or_init(|| Mutex::new((HashMap::new(), std::collections::hash_map::RandomState::new())));
    let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
    let (names, key_state) = &mut *g;
    let n = match names.get(key) {
        Some(&n) => n,
        None if names.len() < JOB_NAMES_MAX => {
            let n = names.len() as u64 + 1;
            names.insert(key.to_string(), n);
            n
        }
        None => JOB_NAMES_MAX as u64 + 1 + key_state.hash_one(key) % (1 << 40),
    };
    format!("job {n}")
}

/// A job's unit in the safe view: an agent-coord scope
/// (`agent-coord-L7-2.scope`) or a macOS process tree (`pid-123`) names
/// nothing but the lease and a number, and stays; a service's own name
/// (`agent-coord run --unit NAME`, a launchd label) is withheld (empty).
pub fn job_unit_safe(unit: &str) -> &str {
    let scope = unit
        .strip_prefix("agent-coord-L")
        .and_then(|r| r.strip_suffix(".scope"))
        .is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit() || b == b'-'));
    let tree = unit.strip_prefix("pid-").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()));
    if scope || tree { unit } else { "" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_labels_are_numbered_and_stable() {
        let a = job_label("links-test-L1");
        let b = job_label("links-test-L2");
        assert_ne!(a, b);
        assert_eq!(job_label("links-test-L1"), a, "the same lease: the same name");
        for s in [&a, &b] {
            let n = s.strip_prefix("job ").unwrap();
            assert!(n.parse::<u64>().unwrap() > 0, "{s}");
        }
        assert_eq!(job_unit_safe("agent-coord-L7-9.scope"), "agent-coord-L7-9.scope");
        assert_eq!(job_unit_safe("pid-123"), "pid-123");
        for named in ["project-build.service", "org.example.build", "agent-coord-Lx.scope", "pid-", "agent-coord-L.scope", "pid-12a"] {
            assert_eq!(job_unit_safe(named), "", "{named}");
        }
    }
}
