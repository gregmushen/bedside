//! The storage planner behind the TUI's storage page and `bedside storage`:
//! one total size per machine, split over the categories a budget trims
//! (docs/STORAGE.md, "One total per machine"). Everything here is a pure
//! function of [`Input`] (what the host's files and filesystem look like)
//! and a [`Choice`] (the total and any row the user set by hand).
//!
//! - **Notches.** The total moves along [`NOTCHES`] (50M to 50G, then no
//!   limit); a row's own budget along [`ROW_BUDGETS`], its retention along
//!   [`ret_notches`].
//! - **Recommendation** ([`recommend`]): the size the history needs at
//!   the default retention (`need`, from each category's growth per day),
//!   and what the data directory's filesystem can spare (`cap`: 2% of its
//!   size or 10% of its free space, whichever is less). The recommended
//!   notch is the smallest that holds `need` plus 10%, or the largest at
//!   most `cap` when that is smaller; never below the first notch.
//! - **Split** ([`plan`]): rows set by hand keep their budget; the rest
//!   share what is left. When it holds every category's steady size at its
//!   retention, they get no budget of their own (the total is the only
//!   limit). Otherwise each first gets a floor ([`FLOOR_DAYS`] of history),
//!   then the rest goes in [`KEEP_ORDER`]: 15m, jobs, 1m, raw. So a smaller
//!   total shortens raw history first, then 1m, then jobs, and 15m last: the
//!   1-second samples are the costliest per day and the 1-minute rollups
//!   still cover the times they lose, while the 15-minute rollups are
//!   the cheapest and the only record of the oldest times.
//! - **Effect**: each row's history is its budget over its growth per day,
//!   at most its retention; [`deletions`] says what the new settings would
//!   delete at once (time retention, then the budgets, by the daemon's own
//!   rule in [`crate::budget::plan`]).
//!
//! Growth not measured yet (a new install) is estimated from raw's
//! ([`ESTIMATE_RATIO`]) or, without that, from [`TYPICAL_RAW_PER_DAY`].
use crate::budget::{self, Budgets, Cat, DataFile, NAMES, Usage};
use crate::config::Storage;
use crate::proto::storage as wire;
use crate::sys;
use std::path::{Path, PathBuf};

pub const DAY: i64 = 86400;
const MB: u64 = 1 << 20;
const GB: u64 = 1 << 30;

/// The total's notches; index `NOTCHES.len()` is "no limit".
pub const NOTCHES: [u64; 10] = [50 * MB, 100 * MB, 250 * MB, 500 * MB, GB, 2 * GB, 5 * GB, 10 * GB, 20 * GB, 50 * GB];
/// The slider position of "no limit".
pub const NO_LIMIT: usize = NOTCHES.len();
/// A row's own budget; past the last is "off" (no budget of its own).
pub const ROW_BUDGETS: [u64; 15] = [MB, 2 * MB, 5 * MB, 10 * MB, 25 * MB, 50 * MB, 100 * MB, 250 * MB, 500 * MB, GB, 2 * GB, 5 * GB, 10 * GB, 20 * GB, 50 * GB];
/// Days of history each row keeps before the next row in [`KEEP_ORDER`]
/// gets more (raw, 1m, 15m, jobs).
pub const FLOOR_DAYS: [i64; 4] = [7, 90, 365, 30];
/// The order the space past the floors goes in: 15m, jobs, 1m, raw. A
/// total too small for everything cuts from the end: raw first.
pub const KEEP_ORDER: [usize; 4] = [2, 3, 1, 0];
/// Headroom over the need at default retention the recommendation keeps.
pub const HEADROOM: f64 = 1.1;
/// Raw growth per day assumed before any is measured: the Rust port's
/// DEV-NOTES (bedside-testlangs, testlangs/rust/docs) has 1.3 MB
/// (macOS, a sample every 2 s) to 3.1 MB (a Linux box with a GPU).
pub const TYPICAL_RAW_PER_DAY: f64 = 3.0 * MB as f64;
/// Growth per day of each category as a share of raw's, for those not
/// measured yet (1m ≈ 316 KB/day against raw's 3.1 MB in the port's DEV-NOTES; 15m
/// has a fifteenth of 1m's buckets). Jobs depend on the jobs run: none.
pub const ESTIMATE_RATIO: [f64; 4] = [1.0, 0.1, 0.007, 0.0];

/// Retention notches of a row, in days.
pub fn ret_notches(c: usize) -> &'static [i64] {
    match c {
        0 => &[1, 3, 7, 14, 30, 90, 180, 365],
        1 => &[7, 14, 30, 90, 180, 365, 730, 1825, 3650],
        2 => &[30, 90, 180, 365, 730, 1825, 3650],
        _ => &[7, 14, 30, 90, 180, 365, 730, 1825],
    }
}

/// The default retentions (seconds): raw, 1m, 15m, jobs.
pub fn default_retention() -> [i64; 4] {
    Storage::of(&crate::config::Config::default()).retention
}

/// The data directory's filesystem.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fs {
    pub mount: String,
    pub size: u64,
    pub free: u64,
}

/// What the planner knows of a host.
#[derive(Clone, Debug)]
pub struct Input {
    pub now: i64,
    pub data_dir: String,
    /// the config file a change is written to ("" unknown)
    pub config: String,
    pub fs: Option<Fs>,
    /// raw, 1m, 15m, jobs, total: use, growth, and the settings in use
    pub usage: [Usage; 5],
    /// each category's files (None: not known, as over TCP)
    pub cats: Option<[Cat; 4]>,
    /// the budgets the config file marks as a planner's
    pub auto: [bool; 4],
}

impl Input {
    /// The settings in use.
    pub fn current(&self) -> Storage {
        Storage {
            retention: std::array::from_fn(|c| self.usage[c].retention),
            budgets: Budgets { cat: std::array::from_fn(|c| self.usage[c].budget), total: self.usage[4].budget },
        }
    }

    /// Measured here: the files under `data_dir`, its filesystem, and the
    /// settings `st` with the auto marks of the config file at `config`.
    pub fn gather(data_dir: &Path, config: &Path, st: &Storage, now: i64) -> Input {
        let mut tiers = crate::store::Tiers::default();
        for (t, r) in [&mut tiers.raw, &mut tiers.m1, &mut tiers.m15].into_iter().zip(st.retention) {
            t.retention = r;
        }
        let cats = budget::scan(data_dir, &tiers, st.retention[3], now);
        let usage = budget::usage_of(&cats, &st.budgets, now);
        let fs = sys::fs_space(data_dir).map(|(mount, size, free)| Fs { mount, size, free });
        let auto = sys::read_file(config, 1 << 20).map(|t| crate::config::budget_auto_marks(&String::from_utf8_lossy(&t))).unwrap_or_default();
        Input { now, data_dir: data_dir.to_string_lossy().into_owned(), config: config.to_string_lossy().into_owned(), fs, usage, cats: Some(cats), auto }
    }

    /// From what a daemon's info says (`store.*`): no files, no
    /// filesystem (a TCP client gets no more).
    pub fn from_usage(usage: [Usage; 5], now: i64) -> Input {
        // the marks are not known: a budget is the planner's (as a missing line is)
        Input { now, data_dir: String::new(), config: String::new(), fs: None, usage, cats: None, auto: [true; 4] }
    }

    /// The `V` answer for this input.
    pub fn to_facts(&self) -> wire::Facts {
        let mut f = wire::Facts::default();
        f.now = self.now;
        f.data_dir.clone_from(&self.data_dir);
        f.config.clone_from(&self.config);
        if let Some(fs) = &self.fs {
            f.mount.clone_from(&fs.mount);
            f.fs_size = Some(fs.size);
            f.fs_free = Some(fs.free);
        }
        let cat = |u: &Usage, total: bool| {
            let mut c = wire::Category::default();
            c.bytes = u.bytes;
            c.per_day = u.per_day.map(|d| d.round() as u64);
            c.retention = if total { 0 } else { u.retention };
            c.budget = u.budget;
            c.files = u.files as u64;
            c
        };
        f.categories = std::array::from_fn(|i| cat(&self.usage[i], false));
        f.total = cat(&self.usage[4], true);
        f.auto = self.auto;
        if let Some(cats) = &self.cats {
            for (i, c) in cats.iter().enumerate() {
                for x in &c.files {
                    let mut w = wire::File::default();
                    w.category = i;
                    w.start = x.start;
                    w.end = x.end;
                    w.size = x.size;
                    w.keep = x.keep;
                    f.files.push(w);
                }
            }
        }
        f
    }

    /// A `V` answer as an input.
    pub fn from_facts(f: &wire::Facts) -> Input {
        let u = |c: &wire::Category| Usage {
            files: c.files as usize,
            bytes: c.bytes,
            oldest: 0,
            per_day: c.per_day.map(|d| d as f64),
            retention: c.retention,
            budget: c.budget,
        };
        let mut usage: [Usage; 5] = std::array::from_fn(|i| u(f.categories.get(i).unwrap_or(&f.total)));
        let spans = [3600, DAY, 7 * DAY, DAY];
        let mut cats: [Cat; 4] =
            std::array::from_fn(|i| Cat { name: NAMES[i], dir: PathBuf::new(), span: spans[i], retention: usage[i].retention, files: Vec::new() });
        for x in &f.files {
            if let Some(c) = cats.get_mut(x.category) {
                c.files.push(DataFile { name: String::new(), start: x.start, end: x.end, size: x.size, keep: x.keep });
            }
        }
        for c in &mut cats {
            c.files.sort_by_key(|x| x.start);
        }
        for (i, c) in cats.iter().enumerate() {
            usage[i].oldest = c.files.first().map_or(0, |x| x.start);
        }
        let fs = f.fs_size.map(|size| Fs { mount: f.mount.clone(), size, free: f.fs_free.unwrap_or(0) });
        Input { now: f.now, data_dir: f.data_dir.clone(), config: f.config.clone(), fs, usage, cats: Some(cats), auto: f.auto }
    }

    /// Growth per day of each row, and whether it is an estimate.
    pub fn rates(&self) -> [(f64, bool); 4] {
        let raw = self.usage[0].per_day;
        std::array::from_fn(|c| match self.usage[c].per_day {
            Some(d) => (d, false),
            None => (raw.unwrap_or(TYPICAL_RAW_PER_DAY) * ESTIMATE_RATIO[c], ESTIMATE_RATIO[c] > 0.0),
        })
    }
}

// ---------------------------------------------------------------- notches

/// The notch after (`dir > 0`) or before `cur` in `p`, `cur` when there is none.
fn step_in<T: Copy + PartialOrd>(p: &[T], cur: T, dir: i32) -> T {
    if dir > 0 { p.iter().copied().find(|&v| v > cur).unwrap_or(cur) } else { p.iter().rev().copied().find(|&v| v < cur).unwrap_or(cur) }
}

/// The total one notch up or down; None is "no limit", past the last notch.
pub fn step_total(cur: Option<u64>, dir: i32) -> Option<u64> {
    step_size(&NOTCHES, cur, dir)
}

/// A row's own budget one notch up or down; None ("off") is past the last.
pub fn step_row_budget(cur: Option<u64>, dir: i32) -> Option<u64> {
    step_size(&ROW_BUDGETS, cur, dir)
}

fn step_size(p: &[u64], cur: Option<u64>, dir: i32) -> Option<u64> {
    let last = *p.last().unwrap_or(&0);
    match (cur, dir > 0) {
        (None, true) => None,
        (None, false) => Some(last),
        (Some(v), true) if v >= last => None,
        (Some(v), up) => Some(step_in(p, v, if up { 1 } else { -1 })),
    }
}

/// A row's retention one notch up or down (seconds).
pub fn step_retention(c: usize, cur: i64, dir: i32) -> i64 {
    let days: Vec<i64> = ret_notches(c).iter().map(|d| d * DAY).collect();
    step_in(&days, cur, dir)
}

/// Where `v` bytes sit on the slider: 0 at the first notch, `NO_LIMIT`
/// for no limit, in between on a log scale between neighbouring notches.
pub fn slider_pos(v: Option<f64>) -> f64 {
    let Some(v) = v else { return NO_LIMIT as f64 };
    if !(v > NOTCHES[0] as f64) {
        return 0.0;
    }
    for i in 0..NOTCHES.len() - 1 {
        let (a, b) = (NOTCHES[i] as f64, NOTCHES[i + 1] as f64);
        if v <= b {
            return i as f64 + (v / a).ln() / (b / a).ln();
        }
    }
    // past the last notch: towards "no limit", never on it
    let last = NOTCHES[NO_LIMIT - 1] as f64;
    (NO_LIMIT - 1) as f64 + ((v / last).ln() / 2.5f64.ln()).min(0.8)
}

/// The notch `total` is on, if it is on one.
pub fn notch_of(total: Option<u64>) -> Option<usize> {
    match total {
        None => Some(NO_LIMIT),
        Some(t) => NOTCHES.iter().position(|&n| n == t),
    }
}

/// "50M", "1G", or "no limit".
pub fn size_label(v: Option<u64>) -> String {
    v.map_or("no limit".into(), budget::fmt_size)
}

// ---------------------------------------------------------------- recommendation

/// The recommended total and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Rec {
    /// index into [`NOTCHES`]
    pub notch: usize,
    /// bytes at the default retention, at the growth measured (or estimated)
    pub need: f64,
    /// some growth is estimated
    pub estimated: bool,
    /// what the filesystem can spare (None: not known)
    pub cap: Option<u64>,
    /// the notch is the cap's, below what `need` wants
    pub capped: bool,
}

impl Rec {
    pub fn bytes(&self) -> u64 {
        NOTCHES[self.notch]
    }
}

/// The recommendation (module comment).
pub fn recommend(input: &Input) -> Rec {
    let def = default_retention();
    let rates = input.rates();
    let need: f64 = (0..4).map(|c| rates[c].0 * def[c] as f64 / DAY as f64).sum();
    let estimated = rates.iter().any(|r| r.1);
    let want = NOTCHES.iter().position(|&n| n as f64 >= need * HEADROOM).unwrap_or(NO_LIMIT - 1);
    let cap = input.fs.as_ref().map(|fs| (fs.size / 50).min(fs.free / 10));
    let cap_notch = cap.map_or(NO_LIMIT - 1, |c| NOTCHES.iter().rposition(|&n| n <= c).unwrap_or(0));
    Rec { notch: want.min(cap_notch), need, estimated, cap, capped: cap_notch < want }
}

/// "data on / (1.8 TiB, 1.2 TiB free) → 500M; at default retention it
/// needs ~400.0 MiB".
pub fn rec_line(input: &Input, r: &Rec) -> String {
    let h = sys::human_bytes;
    let to = budget::fmt_size(r.bytes());
    let need = format!("~{}{}", h(r.need), if r.estimated { ", estimated until growth is measured" } else { "" });
    match &input.fs {
        Some(fs) if r.capped => {
            format!(
                "data on {} ({}, {} free) → {to}, what it can spare (2% of it, 10% of free); default retention needs {need}",
                fs.mount,
                h(fs.size as f64),
                h(fs.free as f64)
            )
        }
        Some(fs) => format!("data on {} ({}, {} free) → {to}; at default retention it needs {need}", fs.mount, h(fs.size as f64), h(fs.free as f64)),
        None => format!("{to}: at default retention it needs {need} (the disk is read on that host itself)"),
    }
}

// ---------------------------------------------------------------- plan

/// What the user chose: the total, each row's retention, and the rows set
/// by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub total: Option<u64>,
    /// seconds: raw, 1m, 15m, jobs
    pub retention: [i64; 4],
    /// a row's own budget when set by hand (Some(None): none of its own);
    /// None: the planner's
    pub pinned: [Option<Option<u64>>; 4],
}

impl Choice {
    /// The settings in use: budgets the config marks `# auto`, and rows
    /// without a budget line, are the planner's; others (`"off"` too)
    /// were set by hand.
    pub fn current(input: &Input) -> Choice {
        let st = input.current();
        Choice { total: st.budgets.total, retention: st.retention, pinned: std::array::from_fn(|c| (!input.auto[c]).then_some(st.budgets.cat[c])) }
    }

    /// The settings in use exactly, every row's budget as it is (what a
    /// read-only page shows).
    pub fn literal(input: &Input) -> Choice {
        let st = input.current();
        Choice { total: st.budgets.total, retention: st.retention, pinned: st.budgets.cat.map(Some) }
    }

    /// Every row the planner's, at `total`, retention as in use.
    pub fn auto(input: &Input, total: Option<u64>) -> Choice {
        Choice { total, retention: input.current().retention, pinned: [None; 4] }
    }
}

/// One row of a plan.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Row {
    /// bytes per day
    pub rate: f64,
    pub estimated: bool,
    /// steady size at the row's retention
    pub need: f64,
    /// its own budget (None: none)
    pub budget: Option<u64>,
    /// chosen by the planner
    pub auto: bool,
    /// days of history it keeps: its budget over its growth, at most its retention
    pub days: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub total: Option<u64>,
    pub rows: [Row; 4],
    /// the size it settles at
    pub steady: f64,
    /// what the rows set by hand take is more than the total
    pub over: bool,
}

/// The settings in use as a plan, unchanged: every row's budget as it is
/// now (not replanned for today's growth), marked the planner's or not
/// as the config file says. What a change is compared against.
pub fn plan_now(input: &Input) -> Plan {
    let mut p = plan(input, &Choice::literal(input));
    for (r, a) in p.rows.iter_mut().zip(input.auto) {
        r.auto = a;
    }
    p
}

/// Whether `choice` writes anything: its settings or ownership differ from
/// those in use.
pub fn changes(input: &Input, choice: &Choice) -> bool {
    let (st, auto) = plan(input, choice).storage(choice);
    st != input.current() || auto != input.auto
}

impl Plan {
    /// The settings to write, and which budgets are the planner's.
    pub fn storage(&self, choice: &Choice) -> (Storage, [bool; 4]) {
        let st = Storage { retention: choice.retention, budgets: Budgets { cat: std::array::from_fn(|c| self.rows[c].budget), total: self.total } };
        (st, std::array::from_fn(|c| self.rows[c].auto))
    }
}

/// Bytes a planned budget is rounded down to: whole MiB, or KiB under 10 MiB.
fn round_budget(b: f64) -> u64 {
    let b = b.max(0.0) as u64;
    let unit = if b >= 10 * MB { MB } else { 1024 };
    (b / unit * unit).max(1024)
}

/// The split (module comment).
pub fn plan(input: &Input, choice: &Choice) -> Plan {
    let rates = input.rates();
    let mut rows: [Row; 4] = std::array::from_fn(|c| {
        let (rate, estimated) = rates[c];
        Row { rate, estimated, need: rate * choice.retention[c] as f64 / DAY as f64, budget: None, auto: choice.pinned[c].is_none(), days: 0.0 }
    });
    let mut over = false;
    // what the rows set by hand take from the total
    let mut avail = choice.total.map(|t| t as f64);
    for (c, r) in rows.iter_mut().enumerate() {
        if let Some(b) = choice.pinned[c] {
            r.budget = b;
            if let Some(a) = avail.as_mut() {
                *a -= b.map_or(r.need, |b| r.need.min(b as f64));
            }
        }
    }
    if let Some(a) = avail {
        let auto: Vec<usize> = (0..4).filter(|&c| rows[c].auto).collect();
        let want: f64 = auto.iter().map(|&c| rows[c].need).sum();
        if a < 0.0 {
            over = true;
        }
        if want > a {
            let a = a.max(0.0);
            let floor: [f64; 4] = std::array::from_fn(|c| rows[c].rate * (FLOOR_DAYS[c] * DAY).min(choice.retention[c]) as f64 / DAY as f64);
            let floors: f64 = auto.iter().map(|&c| floor[c]).sum();
            let mut give = [0.0f64; 4];
            if floors >= a {
                for &c in &auto {
                    give[c] = if floors > 0.0 { floor[c] * a / floors } else { 0.0 };
                }
            } else {
                let mut left = a - floors;
                for &c in &auto {
                    give[c] = floor[c];
                }
                for c in KEEP_ORDER.into_iter().filter(|c| rows[*c].auto) {
                    let more = (rows[c].need - floor[c]).max(0.0).min(left);
                    give[c] += more;
                    left -= more;
                }
            }
            for &c in &auto {
                // a row that gets all it needs is limited by the total alone
                if give[c] < rows[c].need {
                    rows[c].budget = Some(round_budget(give[c]));
                }
            }
        }
    }
    let mut steady = 0.0;
    for (c, r) in rows.iter_mut().enumerate() {
        let ret_days = choice.retention[c] as f64 / DAY as f64;
        r.days = match r.budget {
            Some(b) if r.rate > 0.0 => (b as f64 / r.rate).min(ret_days),
            _ => ret_days,
        };
        steady += r.budget.map_or(r.need, |b| r.need.min(b as f64));
    }
    if let Some(t) = choice.total {
        if steady > t as f64 * 1.001 {
            over = true;
        }
        steady = steady.min(t as f64);
    }
    Plan { total: choice.total, rows, steady, over }
}

// ---------------------------------------------------------------- deletions

/// What a category loses at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Deleted {
    pub files: usize,
    pub bytes: u64,
    /// the end of the newest file deleted: everything older goes
    pub before: i64,
}

/// What `st` deletes at once on top of what the settings in use would:
/// files past the new retention, then whole files by the budget rule
/// (crate::budget::plan). None without the files.
pub fn deletions(input: &Input, st: &Storage) -> Option<[Deleted; 4]> {
    let now_del = run_deletions(input, &input.current())?;
    let mut out = [Deleted::default(); 4];
    // by file, not by count: a different file can go instead of one
    for (c, f) in run_deletions(input, st)?.into_iter().filter(|g| !now_del.contains(g)) {
        out[c].files += 1;
        out[c].bytes += f.size;
        out[c].before = out[c].before.max(f.end);
    }
    Some(out)
}

/// The files `st` deletes: (category, file).
fn run_deletions(input: &Input, st: &Storage) -> Option<Vec<(usize, DataFile)>> {
    let cats = input.cats.as_ref()?;
    let now = input.now;
    let mut out = Vec::new();
    let gone = |out: &mut Vec<(usize, DataFile)>, c: usize, f: &DataFile| out.push((c, f.clone()));
    let mut left: [Cat; 4] = cats.clone();
    for (c, cat) in left.iter_mut().enumerate() {
        cat.retention = st.retention[c];
        let cutoff = now.saturating_sub(st.retention[c]);
        // the tiers drop a chunk whose end is at or before the cutoff,
        // jobs a file whose end is before it (store::apply_retention, jobs)
        let (old, keep): (Vec<DataFile>, Vec<DataFile>) = cat.files.drain(..).partition(|f| if c < 3 { f.end <= cutoff } else { f.end < cutoff });
        for f in &old {
            gone(&mut out, c, f);
        }
        cat.files = keep;
    }
    let mut del = Vec::new();
    budget::plan(&left, &st.budgets, now, |c, f| del.push((c, f)));
    for (c, f) in del {
        gone(&mut out, c, &left[c].files[f]);
    }
    Some(out)
}

/// "deletes 4.2 MiB older than 12 d" (empty when nothing).
pub fn deleted_line(d: &Deleted, now: i64) -> String {
    if d.files == 0 {
        return String::new();
    }
    let age = now.saturating_sub(d.before).max(0);
    let when = if age >= DAY { format!("{} d", age / DAY) } else { format!("{} h", (age / 3600).max(1)) };
    format!("deletes {} older than {when}", sys::human_bytes(d.bytes as f64))
}

/// "12 d", "1.5 y", "6 h" for a history length in days.
pub fn fmt_days(d: f64) -> String {
    if d >= 730.0 {
        format!("{:.1} y", d / 365.0).replace(".0 ", " ")
    } else if d >= 1.0 {
        format!("{} d", d.floor() as i64)
    } else {
        format!("{} h", (d * 24.0).floor().max(0.0) as i64)
    }
}

/// "30 d", "2 y", "90 m" for a retention in seconds.
pub fn fmt_ret(secs: i64) -> String {
    if secs % DAY != 0 {
        return format!("{} m", secs / 60);
    }
    let d = secs / DAY;
    if d >= 365 && d % 365 == 0 { format!("{} y", d / 365) } else { format!("{d} d") }
}

/// The `u` request for writing `st` with `auto` marks: every key, so the
/// file ends up as planned whatever it held.
pub fn settings(st: &Storage, auto: [bool; 4]) -> wire::Settings {
    let mut s = wire::Settings::default();
    s.retention = st.retention.map(Some);
    s.budget = st.budgets.cat.map(Some);
    s.total = Some(st.budgets.total);
    s.auto = auto;
    s
}

/// Apply a `u` request to the settings `old`: what changes, and the auto
/// marks (as they were for budgets not set).
pub fn apply_settings(old: &Storage, old_auto: [bool; 4], s: &wire::Settings) -> (Storage, [bool; 4]) {
    let mut st = *old;
    let mut auto = old_auto;
    for (c, a) in auto.iter_mut().enumerate() {
        if let Some(r) = s.retention[c] {
            st.retention[c] = r;
        }
        if let Some(b) = s.budget[c] {
            st.budgets.cat[c] = b;
            *a = s.auto[c];
        }
    }
    if let Some(t) = s.total {
        st.budgets.total = t;
    }
    (st, auto)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_796_601_600;

    fn usage(per_day: [Option<f64>; 4], ret_days: [i64; 4]) -> [Usage; 5] {
        let mut u: [Usage; 5] = Default::default();
        for c in 0..4 {
            u[c] = Usage { files: 0, bytes: 0, oldest: 0, per_day: per_day[c], retention: ret_days[c] * DAY, budget: None };
        }
        u
    }

    /// gpu-box-like growth: raw 3 MiB, 1m 300 KiB, 15m 20 KiB, jobs 40 KiB a day
    fn host(fs: Option<(u64, u64)>) -> Input {
        let mut i =
            Input::from_usage(usage([Some(3.0 * MB as f64), Some(300.0 * 1024.0), Some(20.0 * 1024.0), Some(40.0 * 1024.0)], [30, 730, 3650, 180]), NOW);
        i.fs = fs.map(|(size, free)| Fs { mount: "/".into(), size, free });
        i
    }

    #[test]
    fn notches_step_and_stop() {
        assert_eq!(step_total(Some(GB), 1), Some(2 * GB));
        assert_eq!(step_total(Some(GB), -1), Some(500 * MB));
        assert_eq!(step_total(Some(50 * MB), -1), Some(50 * MB), "the first notch is the least");
        assert_eq!(step_total(Some(50 * GB), 1), None, "then no limit");
        assert_eq!(step_total(None, 1), None);
        assert_eq!(step_total(None, -1), Some(50 * GB));
        assert_eq!(step_total(Some(3 * GB), 1), Some(5 * GB), "off a notch: the next one");
        assert_eq!(step_total(Some(3 * GB), -1), Some(2 * GB));
        assert_eq!(step_total(Some(80 * GB), -1), Some(50 * GB));
        assert_eq!(step_row_budget(None, -1), Some(50 * GB));
        assert_eq!(step_row_budget(Some(MB), -1), Some(MB));
        assert_eq!(step_retention(0, 30 * DAY, 1), 90 * DAY);
        assert_eq!(step_retention(0, 60 * DAY, -1), 30 * DAY, "a retention off the notches steps onto them");
        assert_eq!(step_retention(2, 3650 * DAY, 1), 3650 * DAY);
        assert_eq!(slider_pos(Some(50.0 * MB as f64)), 0.0);
        assert_eq!(slider_pos(Some(GB as f64)), 4.0);
        assert!((slider_pos(Some(700.0 * MB as f64)) - 3.47).abs() < 0.01);
        assert_eq!(slider_pos(Some(1.0)), 0.0);
        assert_eq!(slider_pos(None), 10.0);
        assert!(slider_pos(Some(1e15)) < 10.0);
        assert_eq!((notch_of(Some(GB)), notch_of(None), notch_of(Some(3 * GB))), (Some(4), Some(10), None));
        assert_eq!((size_label(Some(250 * MB)), size_label(None)), ("250M".to_string(), "no limit".to_string()));
        assert_eq!((fmt_days(12.7), fmt_days(0.5), fmt_days(3650.0), fmt_days(1095.0)), ("12 d".into(), "12 h".into(), "10 y".into(), "3 y".into()));
        assert_eq!((fmt_ret(30 * DAY), fmt_ret(730 * DAY), fmt_ret(5400), fmt_ret(400 * DAY)), ("30 d".into(), "2 y".into(), "90 m".into(), "400 d".into()));
    }

    /// need at default retention: 90 + 214 + 71 + 7 ≈ 382 MiB; 10% over it
    /// is 420 MiB, so 500M, unless the disk is small or full.
    #[test]
    fn the_recommendation_follows_need_and_disk() {
        let r = recommend(&host(Some((2 << 40, 1 << 40))));
        assert!((r.need / MB as f64 - 382.3).abs() < 0.5, "{}", r.need / MB as f64);
        assert_eq!((r.bytes(), r.capped, r.estimated), (500 * MB, false, false));
        assert_eq!(rec_line(&host(Some((2 << 40, 1 << 40))), &r), "data on / (2.0 TiB, 1.0 TiB free) → 500M; at default retention it needs ~382.2 MiB");
        // a 16 GiB card: 2% is 327 MiB
        let small = host(Some((16 * GB, 12 * GB)));
        let r = recommend(&small);
        assert_eq!((r.bytes(), r.capped), (250 * MB, true));
        assert!(rec_line(&small, &r).contains("→ 250M, what it can spare"), "{}", rec_line(&small, &r));
        // nearly full: 10% of 1 GiB free
        assert_eq!(recommend(&host(Some((2 << 40, GB)))).bytes(), 100 * MB);
        // hopeless: never below the first notch
        assert_eq!(recommend(&host(Some((GB, 0)))).bytes(), 50 * MB);
        // no filesystem known (TCP): the need alone
        let r = recommend(&host(None));
        assert_eq!((r.bytes(), r.cap), (500 * MB, None));
        assert!(rec_line(&host(None), &r).starts_with("500M: at default retention it needs ~382.2 MiB"));
        // a new install: nothing measured, typical growth
        let fresh = Input::from_usage(usage([None; 4], [30, 730, 3650, 180]), NOW);
        let r = recommend(&fresh);
        assert!(r.estimated && r.bytes() == 500 * MB, "{r:?}");
        assert!(rec_line(&fresh, &r).contains("estimated until growth is measured"));
        // only raw measured: the others scale from it
        let half = Input::from_usage(usage([Some(MB as f64), None, None, None], [30, 730, 3650, 180]), NOW);
        assert_eq!(half.rates()[1], (0.1 * MB as f64, true));
        assert_eq!(half.rates()[3], (0.0, false));
    }

    #[test]
    fn a_total_that_holds_everything_sets_no_row_budgets() {
        let i = host(None);
        let p = plan(&i, &Choice::auto(&i, Some(GB)));
        assert!(p.rows.iter().all(|r| r.budget.is_none() && r.auto));
        assert_eq!(p.rows.map(|r| r.days.round() as i64), [30, 730, 3650, 180]);
        assert!(!p.over && (p.steady / MB as f64 - 382.3).abs() < 0.5);
        let p = plan(&i, &Choice::auto(&i, None));
        assert!(p.rows.iter().all(|r| r.budget.is_none()) && p.total.is_none());
    }

    /// 250M of 382M: the floors (raw 7 d = 21M, 1m 90 d = 26M, 15m 1 y =
    /// 7M, jobs 30 d = 1M), then 15m, jobs and 1m in full (71 + 7 + 214):
    /// over, so 1m gets what is left after raw's floor and raw keeps 7 d.
    #[test]
    fn a_smaller_total_cuts_raw_first_then_1m() {
        let i = host(None);
        let p = plan(&i, &Choice::auto(&i, Some(400 * MB)));
        assert!(p.rows.iter().all(|r| r.budget.is_none()), "400M holds 382M");
        let p = plan(&i, &Choice::auto(&i, Some(350 * MB)));
        assert_eq!(p.rows.map(|r| r.budget.is_some()), [true, false, false, false], "raw loses first");
        assert!((p.rows[0].days - 19.0).abs() < 1.0, "{}", p.rows[0].days);
        let p = plan(&i, &Choice::auto(&i, Some(250 * MB)));
        assert_eq!(p.rows.map(|r| r.budget.is_some()), [true, true, false, false]);
        assert_eq!(p.rows[0].days.round(), 7.0, "raw at its floor");
        assert!(p.rows[1].days > 90.0 && p.rows[1].days < 730.0, "{}", p.rows[1].days);
        assert!(!p.over && p.steady <= 250.0 * MB as f64);
        // far too small: every floor shrinks alike, nothing is over
        let p = plan(&i, &Choice::auto(&i, Some(25 * MB)));
        assert!(p.rows.iter().all(|r| r.budget.is_some()));
        let sum: u64 = p.rows.iter().map(|r| r.budget.unwrap()).sum();
        assert!(sum <= 25 * MB, "{sum}");
        assert!((p.rows[0].days - p.rows[1].days / 90.0 * 7.0).abs() < 0.5);
        // the settings to write: the planner's budgets are marked
        let (st, auto) = p.storage(&Choice::auto(&i, Some(25 * MB)));
        assert_eq!((st.budgets.total, auto), (Some(25 * MB), [true; 4]));
        assert!(st.budgets.cat.iter().all(|b| b.unwrap() % 1024 == 0));
    }

    #[test]
    fn rows_set_by_hand_stay_and_the_rest_rebalance() {
        let i = host(None);
        let mut ch = Choice::auto(&i, Some(250 * MB));
        ch.pinned[0] = Some(Some(100 * MB));
        let p = plan(&i, &ch);
        assert_eq!((p.rows[0].budget, p.rows[0].auto), (Some(100 * MB), false));
        assert_eq!(p.rows[0].days.round(), 30.0, "100M holds raw's 30 d (90M)");
        assert!(p.rows[1].budget.is_some() && p.rows[1].days < 500.0, "1m pays for it");
        // pinned rows over the total
        ch.pinned[1] = Some(Some(500 * MB));
        let p = plan(&i, &ch);
        assert!(p.over);
        // a longer retention needs more: 1m at 5 y
        let mut ch = Choice::auto(&i, Some(GB));
        ch.retention[1] = 1825 * DAY;
        let p = plan(&i, &ch);
        assert!(p.rows.iter().all(|r| r.budget.is_none()) && (p.rows[1].need / MB as f64 - 534.0).abs() < 1.0);
        // the current settings: a hand-set budget is pinned, a marked one is not
        let mut j = host(None);
        j.usage[0].budget = Some(64 * MB);
        j.usage[1].budget = Some(32 * MB);
        j.usage[4].budget = Some(GB);
        j.auto[0] = false;
        let c = Choice::current(&j);
        assert_eq!((c.total, c.pinned), (Some(GB), [Some(Some(64 * MB)), None, None, None]));
    }

    fn file(start: i64, end: i64, size: u64) -> DataFile {
        DataFile { name: String::new(), start, end, size, keep: false }
    }

    #[test]
    fn deletions_count_retention_then_budgets() {
        let mut i = host(None);
        assert!(deletions(&i, &i.current()).is_none(), "no files: no preview");
        let hour = NOW - NOW % 3600;
        // raw: 20 days of hourly files of 1 MiB, the newest kept
        let mut raw: Vec<DataFile> = (0..480).map(|h| file(hour - (480 - h) * 3600, hour - (479 - h) * 3600, MB)).collect();
        raw.last_mut().unwrap().keep = true;
        let cat = |name, span, retention, files| Cat { name, dir: PathBuf::new(), span, retention, files };
        i.cats = Some([
            cat("raw", 3600, 30 * DAY, raw),
            cat("1m", DAY, 730 * DAY, vec![]),
            cat("15m", 7 * DAY, 3650 * DAY, vec![]),
            cat("jobs", DAY, 180 * DAY, vec![file(NOW - 100 * DAY, NOW - 99 * DAY, 10)]),
        ]);
        let mut st = i.current();
        assert_eq!(deletions(&i, &st), Some([Deleted::default(); 4]), "nothing changes: nothing goes");
        // raw kept 7 days: 13 days of files go by retention
        st.retention[0] = 7 * DAY;
        let d = deletions(&i, &st).unwrap();
        assert_eq!((d[0].files, d[0].bytes), (13 * 24, 13 * 24 * MB));
        assert_eq!(deleted_line(&d[0], NOW), "deletes 312.0 MiB older than 7 d");
        // and a 100 MiB budget: the newest 100 hours stay
        st.budgets.cat[0] = Some(100 * MB);
        let d = deletions(&i, &st).unwrap();
        assert_eq!(d[0].files, 380);
        assert_eq!(deleted_line(&d[0], NOW), "deletes 380.0 MiB older than 4 d");
        // jobs at 30 days: its old day goes
        st.retention[3] = 30 * DAY;
        assert_eq!(deletions(&i, &st).unwrap()[3].files, 1);
        assert_eq!(deleted_line(&Deleted::default(), NOW), "");
        // a different file going counts even when as many go: jobs' month
        // file (oldest start) by a budget instead of a day file by retention
        let mut month = file(NOW - 60 * DAY, NOW - 30 * DAY, 10);
        month.name = "month".into();
        let mut day = file(NOW - 50 * DAY, NOW - 49 * DAY, 10);
        day.name = "day".into();
        let mut newest = file(NOW - DAY, NOW, 1);
        newest.keep = true;
        let mut cats = i.cats.clone().unwrap();
        cats[3] = cat("jobs", DAY, 45 * DAY, vec![month, day, newest]);
        i.cats = Some(cats);
        i.usage[3].retention = 45 * DAY;
        let mut st = i.current();
        st.retention[3] = 365 * DAY;
        st.budgets.cat[3] = Some(15);
        let d = deletions(&i, &st).unwrap();
        assert_eq!((d[3].files, d[3].bytes, d[3].before), (1, 10, NOW - 30 * DAY));
    }

    #[test]
    fn facts_carry_the_input_both_ways() {
        let dir = crate::store::TmpDir::new("plan-facts");
        let hour = NOW - NOW % 3600;
        let raw = dir.0.join("raw");
        sys::mkdirp(&raw).unwrap();
        for h in 0..30 {
            std::fs::write(raw.join(crate::store::chunk_name(hour - (30 - h) * 3600)), vec![0u8; 1000]).unwrap();
        }
        let cfg = dir.0.join("config.toml");
        std::fs::write(&cfg, "[budget]\nraw = \"5M\"   # auto\ntotal = \"1G\"\n").unwrap();
        let mut st = Storage::of(&crate::config::Config::default());
        st.budgets.cat[0] = Some(5 * MB);
        st.budgets.total = Some(GB);
        let i = Input::gather(&dir.0, &cfg, &st, NOW);
        // raw is marked, the others have no line: all the planner's
        assert_eq!(i.auto, [true; 4]);
        assert_eq!((i.usage[0].files, i.usage[0].bytes, i.usage[0].per_day), (30, 30_000, Some(24_000.0)));
        assert!(i.fs.as_ref().is_some_and(|f| f.size > 0 && !f.mount.is_empty()), "{:?}", i.fs);
        let mut text = String::new();
        wire::write(&mut text, &i.to_facts());
        let back = Input::from_facts(&wire::parse(text.as_bytes()));
        assert_eq!((back.usage, back.auto, back.fs.clone(), back.now), (i.usage, i.auto, i.fs.clone(), NOW));
        let files = |x: &Input| {
            x.cats.as_ref().unwrap().iter().map(|c| c.files.iter().map(|f| (f.start, f.end, f.size, f.keep)).collect::<Vec<_>>()).collect::<Vec<_>>()
        };
        assert_eq!(files(&back), files(&i));
        assert_eq!(back.current(), st);
        // settings: every key, and applied onto other settings
        let s = settings(&st, [true, false, false, false]);
        let (got, auto) = apply_settings(&Storage::of(&crate::config::Config::default()), [false, true, false, false], &s);
        assert_eq!((got, auto), (st, [true, false, false, false]));
        let mut only = wire::Settings::default();
        only.retention[2] = Some(DAY);
        let (got, auto) = apply_settings(&st, [false, true, false, false], &only);
        assert_eq!((got.retention[2], got.budgets, auto), (DAY, st.budgets, [false, true, false, false]));
    }
}
