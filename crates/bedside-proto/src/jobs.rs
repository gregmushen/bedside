//! The jobs answer (`j` → `J`, JSON): the agent-coord jobs running on the
//! host and those that ended since the request's `since`, or, with
//! [`JOBS_GROUPS`](crate::JOBS_GROUPS), the finished ones summed by label
//! (docs/PROTOCOL.md, "`J` objects"; the fields of a job are those of
//! docs/FORMAT.md, "`YYYY-MM.jsonl`: summaries").
//!
//! [`parse`] reads the answer into a [`Jobs`]. Members it does not know
//! are ignored and a member of the wrong type reads as missing; a figure
//! the host cannot measure (sent as `null`) is `None`. A payload that is
//! not a JSON object is [`Corrupt`]. [`write()`] writes one as a daemon
//! does (for a test double of a daemon).
//!
//! ```
//! use bedside_proto::jobs::{self, Job, Jobs};
//!
//! let run = Job::new("L7").with_label("build").with_start(1_800_000_000).with_now([("cpu".to_string(), 3.5)]);
//! let done = Job::new("L6").with_label("test").with_start(1_799_990_000).with_end(1_799_999_000);
//! let j = Jobs::default().with_live([run]).with_done([done]);
//! let mut text = String::new();
//! jobs::write(&mut text, &j);
//! let got = jobs::parse(text.as_bytes()).unwrap();
//! assert_eq!(got, j);
//! assert_eq!(got.live[0].now("cpu"), Some(3.5));
//! assert!(got.agent_coord);
//! ```
use crate::codec::Corrupt;
use crate::json::Value;
use crate::json::read as r;
use crate::json::write::Obj;

/// A job: running (in `live`) or finished (in `done`, with its `end`).
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Job {
    /// its agent-coord lease id (`L123`; empty: none)
    pub lease: String,
    /// its unit: an agent-coord scope (`agent-coord-L7-1234.scope`), a
    /// macOS process tree (`pid-1234`), or empty
    pub unit: String,
    /// its label (`job N` where details are withheld)
    pub label: String,
    /// the agent-coord agent that asked for it (`as`; empty where details
    /// are withheld)
    pub requester: String,
    /// its repository (empty where details are withheld)
    pub repo: String,
    /// the agent-coord locks it holds (`gpu`, ...)
    pub locks: Vec<String>,
    /// when it started, Unix seconds
    pub start: i64,
    /// when it ended, Unix seconds (None: running)
    pub end: Option<i64>,
    /// seconds it ran (so far)
    pub wall: f64,
    /// the cores and bytes of memory agent-coord reserved for it
    pub res_cores: f64,
    /// see [`Job::res_cores`]
    pub res_mem: u64,
    /// CPU seconds, user and system, over its lifetime
    pub cpu_user_s: f64,
    /// see [`Job::cpu_user_s`]
    pub cpu_sys_s: f64,
    /// CPU seconds bedside saw
    pub cpu_seen_s: f64,
    /// cores used: average, 95th percentile and most
    pub cores_avg: f64,
    /// see [`Job::cores_avg`]
    pub cores_p95: f64,
    /// see [`Job::cores_avg`]
    pub cores_max: f64,
    /// memory, bytes: peak and average
    pub mem_peak: u64,
    /// see [`Job::mem_peak`]
    pub mem_avg: u64,
    /// disk bytes read and written
    pub io_r: u64,
    /// see [`Job::io_r`]
    pub io_w: u64,
    /// seconds stalled on CPU, memory and I/O (None: not measured, macOS)
    pub psi_cpu_s: Option<f64>,
    /// see [`Job::psi_cpu_s`]
    pub psi_mem_s: Option<f64>,
    /// see [`Job::psi_cpu_s`]
    pub psi_io_s: Option<f64>,
    /// peak VRAM, bytes (None: not measured)
    pub vram_peak: Option<u64>,
    /// mean GPU busy %, over the samples it had a GPU client (None: not
    /// measured)
    pub sm_avg: Option<f64>,
    /// seconds with GPU work (None: not measured)
    pub gpu_active_s: Option<f64>,
    /// energy, Wh: CPU share, GPU share and both
    pub e_cpu_wh: f64,
    /// see [`Job::e_cpu_wh`]
    pub e_gpu_wh: f64,
    /// see [`Job::e_cpu_wh`]
    pub e_wh: f64,
    /// the coding agent whose session runs it (running jobs)
    pub agent_kind: Option<String>,
    /// that session's id (where details are sent)
    pub agent_session: Option<String>,
    /// a running job's latest value of each of its series (`cpu` cores,
    /// `mem` MiB, `vram` MiB, `sm` %, `w` watts, `psi.*` %, ...); a series
    /// without a value is left out
    pub now: Vec<(String, f64)>,
    /// a running job's last 60 `cpu` readings, cores, oldest first (None:
    /// no reading)
    pub spark: Vec<Option<f64>>,
}

impl Job {
    /// A job of lease `lease`; the rest from `Default`.
    pub fn new(lease: impl Into<String>) -> Job {
        Job { lease: lease.into(), ..Job::default() }
    }

    /// The latest value of series `name` (`now`).
    pub fn now(&self, name: &str) -> Option<f64> {
        self.now.iter().find(|(k, _)| k == name).map(|(_, v)| *v)
    }
}

/// The finished jobs of one label over the period asked (`groups`).
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct JobGroup {
    /// the label (`all jobs` where details are withheld)
    pub label: String,
    /// jobs
    pub jobs: u64,
    /// seconds they ran, summed
    pub wall_s: f64,
    /// core hours used and reserved
    pub used_core_h: f64,
    /// see [`JobGroup::used_core_h`]
    pub res_core_h: f64,
    /// the highest 95th percentile of cores of one job
    pub cores_p95_max: f64,
    /// the highest peaks of memory and VRAM, bytes
    pub mem_peak: u64,
    /// see [`JobGroup::mem_peak`]
    pub vram_peak: u64,
    /// GPU hours
    pub gpu_h: f64,
    /// energy, Wh: the GPU share and all of it
    pub e_gpu_wh: f64,
    /// see [`JobGroup::e_gpu_wh`]
    pub wh: f64,
    /// when the last of them ended, Unix seconds
    pub last: i64,
}

/// A parsed `J` answer.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Jobs {
    /// the running jobs
    pub live: Vec<Job>,
    /// the jobs that ended since the request's `since` (none in a groups
    /// answer)
    pub done: Vec<Job>,
    /// agent-coord's state file exists (false: agent-coord is not
    /// installed; a daemon that does not say counts as true)
    pub agent_coord: bool,
    /// with [`JOBS_GROUPS`](crate::JOBS_GROUPS): the finished jobs by
    /// label, the most energy first (None: not a groups answer)
    pub groups: Option<Vec<JobGroup>>,
    /// with groups: the start they count from, Unix seconds
    pub from: Option<i64>,
    /// with groups: labels left out (the least energy)
    pub groups_more: u64,
    /// with groups: the end of the oldest finished job kept, when the
    /// files keep less than asked
    pub oldest: Option<i64>,
}

impl Default for Jobs {
    fn default() -> Self {
        Jobs { live: Vec::new(), done: Vec::new(), agent_coord: true, groups: None, from: None, groups_more: 0, oldest: None }
    }
}

with_fields!(Job {
    with_lease => lease: String,
    with_unit => unit: String,
    with_label => label: String,
    with_requester => requester: String,
    with_repo => repo: String,
    with_locks => locks: Vec<String>,
    with_start => start = i64,
    with_wall => wall = f64,
    with_res_cores => res_cores = f64,
    with_res_mem => res_mem = u64,
    with_cpu_user_s => cpu_user_s = f64,
    with_cpu_sys_s => cpu_sys_s = f64,
    with_cpu_seen_s => cpu_seen_s = f64,
    with_cores_avg => cores_avg = f64,
    with_cores_p95 => cores_p95 = f64,
    with_cores_max => cores_max = f64,
    with_mem_peak => mem_peak = u64,
    with_mem_avg => mem_avg = u64,
    with_io_r => io_r = u64,
    with_io_w => io_w = u64,
    with_e_cpu_wh => e_cpu_wh = f64,
    with_e_gpu_wh => e_gpu_wh = f64,
    with_e_wh => e_wh = f64,
    with_now => now: Vec<(String, f64)>,
    with_spark => spark: Vec<Option<f64>>,
} opt {
    with_end => end = i64,
    with_psi_cpu_s => psi_cpu_s = f64,
    with_psi_mem_s => psi_mem_s = f64,
    with_psi_io_s => psi_io_s = f64,
    with_vram_peak => vram_peak = u64,
    with_sm_avg => sm_avg = f64,
    with_gpu_active_s => gpu_active_s = f64,
    with_agent_kind => agent_kind: String,
    with_agent_session => agent_session: String,
});
with_fields!(JobGroup {
    with_label => label: String,
    with_jobs => jobs = u64,
    with_wall_s => wall_s = f64,
    with_used_core_h => used_core_h = f64,
    with_res_core_h => res_core_h = f64,
    with_cores_p95_max => cores_p95_max = f64,
    with_mem_peak => mem_peak = u64,
    with_vram_peak => vram_peak = u64,
    with_gpu_h => gpu_h = f64,
    with_e_gpu_wh => e_gpu_wh = f64,
    with_wh => wh = f64,
    with_last => last = i64,
});
with_fields!(Jobs {
    with_live => live: Vec<Job>,
    with_done => done: Vec<Job>,
    with_agent_coord => agent_coord = bool,
    with_groups_more => groups_more = u64,
} opt {
    with_groups => groups: Vec<JobGroup>,
    with_from => from = i64,
    with_oldest => oldest = i64,
});

/// Parse a `J` payload: a JSON object, else [`Corrupt`].
pub fn parse(payload: &[u8]) -> Result<Jobs, Corrupt> {
    Ok(from_value(&r::object(payload)?))
}

/// A [`Jobs`] from a `J` answer already parsed as JSON.
pub fn from_value(v: &Value) -> Jobs {
    let groups = v.get("groups").and_then(Value::as_arr).map(|_| r::objects(v, "groups", group));
    Jobs {
        live: r::objects(v, "live", job),
        done: r::objects(v, "done", job),
        agent_coord: v.get("agent_coord").and_then(Value::as_bool).unwrap_or(true),
        from: if groups.is_some() { r::opt_i64(v, "from") } else { None },
        groups,
        groups_more: r::u(v, "groups_more"),
        oldest: r::opt_i64(v, "oldest"),
    }
}

/// One job object (a `live` or `done` element, or a line of a month's
/// summaries file).
pub fn job(o: &Value) -> Job {
    Job {
        lease: r::text(o, "lease"),
        unit: r::text(o, "unit"),
        label: r::text(o, "label"),
        requester: r::text(o, "as"),
        repo: r::text(o, "repo"),
        locks: o.str_of("locks").split(',').filter(|s| !s.is_empty()).map(str::to_string).collect(),
        start: r::i(o, "start"),
        end: r::opt_i64(o, "end"),
        wall: r::f(o, "wall"),
        res_cores: r::f(o, "res_cores"),
        res_mem: r::u(o, "res_mem"),
        cpu_user_s: r::f(o, "cpu_user_s"),
        cpu_sys_s: r::f(o, "cpu_sys_s"),
        cpu_seen_s: r::f(o, "cpu_seen_s"),
        cores_avg: r::f(o, "cores_avg"),
        cores_p95: r::f(o, "cores_p95"),
        cores_max: r::f(o, "cores_max"),
        mem_peak: r::u(o, "mem_peak"),
        mem_avg: r::u(o, "mem_avg"),
        io_r: r::u(o, "io_r"),
        io_w: r::u(o, "io_w"),
        psi_cpu_s: r::num(o, "psi_cpu_s"),
        psi_mem_s: r::num(o, "psi_mem_s"),
        psi_io_s: r::num(o, "psi_io_s"),
        vram_peak: r::opt_u64(o, "vram_peak"),
        sm_avg: r::num(o, "sm_avg"),
        gpu_active_s: r::num(o, "gpu_active_s"),
        e_cpu_wh: r::f(o, "e_cpu_wh"),
        e_gpu_wh: r::f(o, "e_gpu_wh"),
        e_wh: r::f(o, "e_wh"),
        agent_kind: r::opt_text(o, "agent_kind"),
        agent_session: r::opt_text(o, "agent_session"),
        now: match o.get("now") {
            Some(Value::Obj(kv)) => kv.iter().filter_map(|(k, v)| v.as_f64().filter(|x| x.is_finite()).map(|x| (k.clone(), x))).collect(),
            _ => Vec::new(),
        },
        spark: r::arr(o, "spark").iter().map(|x| x.as_f64().filter(|x| x.is_finite())).collect(),
    }
}

fn group(o: &Value) -> JobGroup {
    JobGroup {
        label: r::text(o, "label"),
        jobs: r::u(o, "jobs"),
        wall_s: r::f(o, "wall_s"),
        used_core_h: r::f(o, "used_core_h"),
        res_core_h: r::f(o, "res_core_h"),
        cores_p95_max: r::f(o, "cores_p95_max"),
        mem_peak: r::u(o, "mem_peak"),
        vram_peak: r::u(o, "vram_peak"),
        gpu_h: r::f(o, "gpu_h"),
        e_gpu_wh: r::f(o, "e_gpu_wh"),
        wh: r::f(o, "wh"),
        last: r::i(o, "last"),
    }
}

/// Write `j` as a `J` answer's JSON, as a daemon writes it.
pub fn write(out: &mut String, j: &Jobs) {
    let mut o = Obj::new(out);
    o.list("live", &j.live, write_job);
    match &j.groups {
        Some(g) => {
            o.int("from", j.from.unwrap_or(0));
            o.list("groups", g, |out, g| {
                Obj::new(out)
                    .text("label", &g.label)
                    .int("jobs", g.jobs)
                    .num("wall_s", g.wall_s)
                    .num("used_core_h", g.used_core_h)
                    .num("res_core_h", g.res_core_h)
                    .num("cores_p95_max", g.cores_p95_max)
                    .int("mem_peak", g.mem_peak)
                    .int("vram_peak", g.vram_peak)
                    .num("gpu_h", g.gpu_h)
                    .num("e_gpu_wh", g.e_gpu_wh)
                    .num("wh", g.wh)
                    .int("last", g.last)
                    .end();
            });
            o.int("groups_more", j.groups_more);
            if let Some(t) = j.oldest {
                o.int("oldest", t);
            }
        }
        None => {
            o.list("done", &j.done, write_job);
        }
    }
    o.flag("agent_coord", j.agent_coord);
    o.end();
}

fn write_job(out: &mut String, j: &Job) {
    let mut o = Obj::new(out);
    o.int("v", 1).text("lease", &j.lease).text("unit", &j.unit).text("label", &j.label).text("as", &j.requester).text("repo", &j.repo);
    o.text("locks", &j.locks.join(","));
    o.int("start", j.start).num("wall", j.wall).num("res_cores", j.res_cores).int("res_mem", j.res_mem);
    o.num("cpu_user_s", j.cpu_user_s).num("cpu_sys_s", j.cpu_sys_s).num("cpu_seen_s", j.cpu_seen_s);
    o.num("cores_avg", j.cores_avg).num("cores_p95", j.cores_p95).num("cores_max", j.cores_max);
    o.int("mem_peak", j.mem_peak).int("mem_avg", j.mem_avg).int("io_r", j.io_r).int("io_w", j.io_w);
    o.num_or_null("psi_cpu_s", j.psi_cpu_s).num_or_null("psi_mem_s", j.psi_mem_s).num_or_null("psi_io_s", j.psi_io_s);
    o.num_or_null("vram_peak", j.vram_peak.map(|v| v as f64)).num_or_null("sm_avg", j.sm_avg).num_or_null("gpu_active_s", j.gpu_active_s);
    o.num("e_cpu_wh", j.e_cpu_wh).num("e_gpu_wh", j.e_gpu_wh).num("e_wh", j.e_wh);
    match j.end {
        Some(end) => {
            o.int("end", end);
        }
        None => {
            o.opt_text("agent_kind", j.agent_kind.as_deref()).opt_text("agent_session", j.agent_session.as_deref());
            let w = o.key("now");
            let mut now = Obj::new(w);
            for (k, v) in &j.now {
                now.num(k, *v);
            }
            now.end();
            o.nums("spark", j.spark.iter().copied());
        }
    }
    o.end();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shapes a daemon sends (made-up values), with members this
    /// version does not know.
    const LIVE: &str = r#"{"live":[{"v":1,"lease":"L42","unit":"agent-coord-L42-1234.scope","label":"build all","as":"agent-x","repo":"/w/proj","locks":"gpu,nas",
        "start":1800000000,"wall":120,"res_cores":4.00,"res_mem":8589934592,"cpu_user_s":300.5,"cpu_sys_s":20.1,"cpu_seen_s":320.6,"cores_avg":2.67,"cores_p95":3.90,"cores_max":4.10,
        "mem_peak":2147483648,"mem_avg":1073741824,"io_r":1000,"io_w":2000,"psi_cpu_s":1.5,"psi_mem_s":0.0,"psi_io_s":0.2,"vram_peak":0,"sm_avg":0.0,"gpu_active_s":0,
        "e_cpu_wh":1.234,"e_gpu_wh":0.000,"e_wh":1.234,"agent_kind":"claude","agent_session":"s-1","now":{"cpu":3.5,"mem":2048,"psi.cpu":1.25,"bad":"x"},"spark":[null,2.50,3.50],"future":1}],
      "done":[{"v":1,"lease":"L41","unit":"pid-99","label":"test","as":"","repo":"","locks":"","start":1799990000,"wall":600,"res_cores":1.00,"res_mem":0,"cpu_user_s":1,"cpu_sys_s":1,"cpu_seen_s":2,
        "cores_avg":0.1,"cores_p95":0.2,"cores_max":0.3,"mem_peak":1,"mem_avg":1,"io_r":0,"io_w":0,"psi_cpu_s":null,"psi_mem_s":null,"psi_io_s":null,"vram_peak":null,"sm_avg":null,"gpu_active_s":null,
        "e_cpu_wh":0.5,"e_gpu_wh":0,"e_wh":0.5,"end":1799990600},7],"agent_coord":false}"#;

    const GROUPS: &str = r#"{"live":[],"from":1799395200,"groups":[{"label":"build","jobs":12,"wall_s":3600,"used_core_h":4.500,"res_core_h":8.000,"cores_p95_max":3.90,
        "mem_peak":2147483648,"vram_peak":0,"gpu_h":0.000,"e_gpu_wh":0.000,"wh":45.250,"last":1799999000}],"groups_more":3,"oldest":1799400000,"agent_coord":true}"#;

    #[test]
    fn reads_live_done_and_groups() {
        let j = parse(LIVE.as_bytes()).unwrap();
        assert!(!j.agent_coord && j.groups.is_none() && j.from.is_none());
        assert_eq!((j.live.len(), j.done.len()), (1, 1), "the element that is not an object is skipped");
        let l = &j.live[0];
        assert_eq!(
            (l.lease.as_str(), l.label.as_str(), l.requester.as_str(), l.repo.as_str(), l.locks.as_slice()),
            ("L42", "build all", "agent-x", "/w/proj", &["gpu".to_string(), "nas".to_string()][..])
        );
        assert_eq!((l.start, l.end, l.wall, l.res_cores, l.res_mem), (1_800_000_000, None, 120.0, 4.0, 8 << 30));
        assert_eq!((l.cores_p95, l.mem_peak, l.psi_cpu_s, l.vram_peak, l.e_wh), (3.9, 2 << 30, Some(1.5), Some(0), 1.234));
        assert_eq!((l.agent_kind.as_deref(), l.agent_session.as_deref()), (Some("claude"), Some("s-1")));
        assert_eq!((l.now("cpu"), l.now("psi.cpu"), l.now("bad"), l.now("w")), (Some(3.5), Some(1.25), None, None));
        assert_eq!(l.spark, [None, Some(2.5), Some(3.5)]);
        let d = &j.done[0];
        assert_eq!((d.end, d.psi_cpu_s, d.vram_peak, d.sm_avg, d.gpu_active_s, d.locks.len()), (Some(1_799_990_600), None, None, None, None, 0));
        assert!(d.now.is_empty() && d.spark.is_empty());
        let g = parse(GROUPS.as_bytes()).unwrap();
        assert_eq!((g.from, g.groups_more, g.oldest, g.done.len()), (Some(1_799_395_200), 3, Some(1_799_400_000), 0));
        let b = &g.groups.as_ref().unwrap()[0];
        assert_eq!((b.label.as_str(), b.jobs, b.wall_s, b.used_core_h, b.wh, b.last), ("build", 12, 3600.0, 4.5, 45.25, 1_799_999_000));
        // an older daemon: no agent_coord is true
        let old = parse(br#"{"live":[],"done":[]}"#).unwrap();
        assert_eq!(old, Jobs::default());
    }

    #[test]
    fn writes_what_it_reads() {
        for text in [LIVE, GROUPS] {
            let j = parse(text.as_bytes()).unwrap();
            let mut out = String::new();
            write(&mut out, &j);
            assert_eq!(parse(out.as_bytes()).unwrap(), j, "{out}");
        }
        for bad in [&b"not json"[..], b"[]", b"\xff", b""] {
            assert_eq!(parse(bad), Err(Corrupt), "{bad:?}");
        }
    }
}
