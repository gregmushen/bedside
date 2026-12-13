//! Typed forms of requests that [`Client::request`] can also send by hand:
//! coding agents ([`AgentsRequest`], [`Client::agents`]), history over a
//! range of [`SystemTime`]s ([`Client::history_range`]), processes
//! ([`Client::processes`]) and listening sockets with environment
//! variables ([`ListeningRequest`], [`Client::listening_with`]).
use crate::{Client, ConnError, Listening, Process, Processes, RFrame, ServerError, SortKey, Subscription};
use bedside_proto::{self as proto, resp};
use std::ops::Range;
use std::time::{Duration, SystemTime};

/// A coding-agents request (`g`; docs/PROTOCOL.md, "`G` object"), for
/// [`Client::agents`]. The default asks for the live agents and today's
/// totals, with details, no per-day rows and no periods.
///
/// ```
/// use bedside_client::AgentsRequest;
/// use std::time::{Duration, SystemTime};
///
/// let r = AgentsRequest::new().days_since(SystemTime::now() - Duration::from_secs(7 * 86400)).periods(Some(90)).without_details();
/// assert_eq!(r.flags(), bedside_client::proto::AGENTS_NO_DETAILS | bedside_client::proto::AGENTS_PERIODS);
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentsRequest {
    since: i64,
    flags: u8,
    days: u16,
    by: u8,
    ranges: Vec<(i64, i64)>,
}

impl AgentsRequest {
    /// Live agents and today's totals, with details.
    pub fn new() -> AgentsRequest {
        AgentsRequest::default()
    }

    /// Add per-day rows (`days`) from the day of `t` on.
    pub fn days_since(mut self, t: SystemTime) -> AgentsRequest {
        self.since = proto::unix_secs(t).max(1);
        self
    }

    /// Leave out session ids, paths, branches and titles
    /// ([`proto::AGENTS_NO_DETAILS`]). Without it a TCP client still gets
    /// them only where the daemon's `[api] agent_details` allows (by
    /// default: authenticated with a token over an encrypted session).
    pub fn without_details(mut self) -> AgentsRequest {
        self.flags |= proto::AGENTS_NO_DETAILS;
        self
    }

    /// Add `periods`: per-kind totals for today, yesterday, the last 7 and
    /// 30 days ([`proto::AGENTS_PERIODS`]), and with `Some(days)` the last
    /// that many days too (named `<days>d`).
    pub fn periods(mut self, days: Option<u16>) -> AgentsRequest {
        self.flags |= proto::AGENTS_PERIODS;
        self.days = days.unwrap_or(0);
        self
    }

    /// Add `ranges`: the usage summed over each `[from, to)` span of time
    /// (docs/PROTOCOL.md, "Usage ranges"), such as the days of a time zone
    /// the caller computes, per kind or, with `by_key`, per kind, model and
    /// repository; at most [`proto::usage::MAX_RANGES`] are sent.
    ///
    /// ```
    /// use bedside_client::AgentsRequest;
    /// use std::time::{Duration, UNIX_EPOCH};
    ///
    /// let day = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    /// let r = AgentsRequest::new().ranges([day..day + Duration::from_secs(86400)], false);
    /// assert_eq!(r.request().ranges.len(), 1);
    /// ```
    pub fn ranges(mut self, spans: impl IntoIterator<Item = Range<SystemTime>>, by_key: bool) -> AgentsRequest {
        self.by = if by_key { proto::usage::BY_KEY } else { proto::usage::BY_KIND };
        self.ranges = spans
            .into_iter()
            .map(|r| (proto::unix_secs(r.start), proto::unix_secs(r.end).max(proto::unix_secs(r.start))))
            .take(proto::usage::MAX_RANGES)
            .collect();
        self
    }

    /// Leave uncached input tokens out of the rates (tokens per minute and
    /// the graphs; [`proto::AGENTS_SKIP_INPUT`]).
    pub fn skip_input(mut self) -> AgentsRequest {
        self.flags |= proto::AGENTS_SKIP_INPUT;
        self
    }

    /// Leave cached input tokens out of the rates
    /// ([`proto::AGENTS_SKIP_CACHED`]).
    pub fn skip_cached(mut self) -> AgentsRequest {
        self.flags |= proto::AGENTS_SKIP_CACHED;
        self
    }

    /// Leave output tokens out of the rates ([`proto::AGENTS_SKIP_OUTPUT`]).
    pub fn skip_output(mut self) -> AgentsRequest {
        self.flags |= proto::AGENTS_SKIP_OUTPUT;
        self
    }

    /// The `g` flags it sends.
    pub fn flags(&self) -> u8 {
        self.flags
    }

    /// The request as the frame carries it ([`proto::usage::AgentsRequest`]).
    pub fn request(&self) -> proto::usage::AgentsRequest {
        let days = if self.flags & proto::AGENTS_PERIODS != 0 { self.days } else { 0 };
        proto::usage::AgentsRequest::new(self.since, self.flags, days).with_ranges(self.by, self.ranges.clone())
    }

    /// The request frame.
    pub fn frame(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(19 + 16 * self.ranges.len());
        proto::usage::request_frame(&mut b, &self.request());
        b
    }
}

/// A listening-sockets request (`t`; docs/PROTOCOL.md, "Listening
/// sockets"), for [`Client::listening_with`]: the default is the plain
/// request of [`Client::listening_report`]; [`ListeningRequest::env`] adds
/// environment variables of each listener's process.
///
/// ```
/// use bedside_client::ListeningRequest;
///
/// let r = ListeningRequest::new().env(["HERDR_WORKSPACE_ID", "HC_TERMINAL_ID"]);
/// assert_eq!(r.env_names(), ["HERDR_WORKSPACE_ID", "HC_TERMINAL_ID"]);
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListeningRequest {
    env: Vec<String>,
}

impl ListeningRequest {
    /// The plain request: no environment variables.
    pub fn new() -> ListeningRequest {
        ListeningRequest::default()
    }

    /// Ask for these environment variables of each listener's process too
    /// ([`proto::listening::Listener::env`], in this order; at most
    /// [`proto::listening::MAX_ENV_NAMES`] names of at most
    /// [`proto::listening::MAX_ENV_NAME`] bytes, printable ASCII without
    /// `=`). Local clients only, under the same rule as command lines: a
    /// TCP client gets [`proto::listening::EnvStatus::Withheld`]. Adds to
    /// names given before; a repeat is asked once.
    pub fn env<I, S>(mut self, names: I) -> ListeningRequest
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        for n in names {
            let n = n.into();
            if !self.env.contains(&n) {
                self.env.push(n);
            }
        }
        self
    }

    /// The environment variable names asked for.
    pub fn env_names(&self) -> &[String] {
        &self.env
    }

    /// The request frame; Err for a name the protocol cannot carry, or
    /// more than [`proto::listening::MAX_ENV_NAMES`] (an
    /// [`std::io::ErrorKind::InvalidInput`] [`ConnError::Io`]).
    pub fn frame(&self) -> Result<Vec<u8>, ConnError> {
        let invalid = |m: String| ConnError::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, m));
        if let Some(bad) = self.env.iter().find(|n| !proto::listening::valid_env_name(n)) {
            return Err(invalid(format!("not an environment variable name the protocol carries: {bad:?}")));
        }
        if self.env.len() > proto::listening::MAX_ENV_NAMES {
            return Err(invalid(format!("{} environment variables asked for; at most {}", self.env.len(), proto::listening::MAX_ENV_NAMES)));
        }
        let mut b = Vec::with_capacity(8 + self.env.iter().map(|n| n.len() + 2).sum::<usize>());
        proto::listening::request_frame(&mut b, &self.env);
        Ok(b)
    }
}

/// A `y` request frame.
/// A `Y` payload, or Corrupt.
fn decode_changes(p: &[u8]) -> Result<proto::changes::Changes, ConnError> {
    proto::changes::parse(p).map_err(|_| ConnError::corrupt("changes answer"))
}

fn changes_frame(cursor: &proto::changes::Cursor) -> Vec<u8> {
    let mut b = Vec::with_capacity(5 + proto::changes::CURSOR_LEN);
    proto::changes::request_frame(&mut b, cursor);
    b
}

/// A `N` payload, or Corrupt.
fn decode_sensors(p: &[u8]) -> Result<proto::sensors::Sensors, ConnError> {
    proto::sensors::parse(p).map_err(|_| ConnError::corrupt("sensors answer"))
}

fn sensors_frame() -> Vec<u8> {
    let mut b = Vec::with_capacity(5);
    proto::empty_frame(&mut b, proto::req::SENSORS);
    b
}

/// The JSON text of a `G` answer.
fn agents_text(p: Vec<u8>) -> Result<String, ConnError> {
    String::from_utf8(p).map_err(|_| ConnError::corrupt("agents answer"))
}

/// A history request over SystemTimes as the protocol has it: whole
/// seconds, the start rounded down, the end up, the step up (at least 1 s);
/// a step over `u32::MAX` seconds is [`ServerError::BadRange`].
fn secs_of(range: &Range<SystemTime>, step: Duration) -> Result<(i64, i64, u32), ConnError> {
    // an empty or reversed range stays one when rounded outwards
    if range.end <= range.start {
        return Err(ServerError::BadRange.into());
    }
    let start = proto::unix_secs(range.start);
    let mut end = proto::unix_secs(range.end);
    if proto::system_time(end) < range.end {
        end = end.saturating_add(1);
    }
    let step = step.as_secs().saturating_add(u64::from(step.subsec_nanos() > 0));
    let step = u32::try_from(step.max(1)).map_err(|_| ServerError::BadRange)?;
    Ok((start, end, step))
}

/// A `P` payload as [`Processes`].
fn decode_procs(p: &[u8]) -> Result<Processes, ConnError> {
    proto::procs::parse(p).map_err(|_| ConnError::corrupt("processes"))
}

/// A `p` request frame.
fn procs_frame(key: SortKey, n: u16) -> Vec<u8> {
    let mut b = Vec::with_capacity(8);
    proto::procs::request_frame(&mut b, key, n);
    b
}

/// A `p` request frame for `pids`; more than
/// [`proto::procs::MAX_PIDS`] is refused before anything is sent.
fn procs_pids_frame(pids: &[u32]) -> Result<Vec<u8>, ConnError> {
    // sized by what can be sent: a longer list is refused below
    let n = pids.len().min(proto::procs::MAX_PIDS);
    let mut b = Vec::with_capacity(12 + 4 * n);
    let n = n as u16;
    proto::procs::request_pids_frame(&mut b, SortKey::Cpu, n, pids).ok_or_else(|| {
        let m = format!("{} pids asked for; at most {}", pids.len(), proto::procs::MAX_PIDS);
        ConnError::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, m))
    })?;
    Ok(b)
}

/// The answer to an empty pid list, which is not sent.
fn no_pids() -> Processes {
    let mut p = Processes::default();
    p.by_pid = true;
    p
}

impl Client {
    /// The processes whose pid is in `pids` (`p` with a pid list;
    /// docs/PROTOCOL.md, "Processes"), by CPU: the same rows as
    /// [`Client::processes`], with the same rule for command lines. A pid
    /// that has exited, or whose counters the daemon cannot read, has no
    /// row. At most [`proto::procs::MAX_PIDS`] pids: more is an
    /// [`ConnError::Io`] of kind `InvalidInput`, before anything is sent; none asks
    /// nothing and returns none. As for [`Client::processes`], the first
    /// answer after a pause has no rates.
    ///
    /// ```no_run
    /// # fn main() -> Result<(), bedside_client::ConnError> {
    /// let mut c = bedside_client::Client::open("/run/user/1000/bedside.sock", None)?;
    /// for p in c.processes_by_pid(&[1, 4242])? {
    ///     println!("{} {} {:?} {:?}", p.pid, p.name, p.cpu, p.mem);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn processes_by_pid(&mut self, pids: &[u32]) -> Result<Vec<Process>, ConnError> {
        Ok(self.processes_by_pid_report(pids)?.processes)
    }

    /// [`Client::processes_by_pid`] with the answer's header.
    pub fn processes_by_pid_report(&mut self, pids: &[u32]) -> Result<Processes, ConnError> {
        if pids.is_empty() {
            return Ok(no_pids());
        }
        decode_procs(&self.request(&procs_pids_frame(pids)?, resp::PROCS)?)
    }

    /// The host's top `n` processes by `key` (`p`; docs/PROTOCOL.md,
    /// "Processes"): at most [`proto::procs::MAX_ROWS`]. Command lines
    /// come where the daemon's `[api] proc_args` allows: by default to
    /// local clients and to TCP clients authenticated over an encrypted
    /// session. The daemon reads processes only while asked: the first
    /// answer after a pause has no rates ([`Processes::window`] is zero);
    /// [`Client::processes_report`] says so. A daemon that serves no
    /// processes answers [`ServerError::UnknownRequest`];
    /// [`crate::Info::serves_procs`] tells beforehand.
    pub fn processes(&mut self, key: SortKey, n: u16) -> Result<Vec<Process>, ConnError> {
        Ok(self.processes_report(key, n)?.processes)
    }

    /// [`Client::processes`] with the answer's header: the key used, the
    /// keys the host supports, how many processes there are and how long
    /// the rates are averaged over.
    pub fn processes_report(&mut self, key: SortKey, n: u16) -> Result<Processes, ConnError> {
        decode_procs(&self.request(&procs_frame(key, n), resp::PROCS)?)
    }

    /// [`Client::listening_report`] for a [`ListeningRequest`]: with
    /// environment variables of each listener's process.
    pub fn listening_with(&mut self, req: &ListeningRequest) -> Result<Listening, ConnError> {
        let t = self.timeout();
        self.listening_with_timeout(req, t)
    }

    /// [`Client::listening_with`] waiting `timeout` for this answer (None:
    /// no limit) instead of the client's timeout.
    pub fn listening_with_timeout(&mut self, req: &ListeningRequest, timeout: Option<Duration>) -> Result<Listening, ConnError> {
        crate::decode_listening(&self.request_with_timeout(&req.frame()?, resp::LISTENING, timeout)?)
    }

    /// The host's sensor readings (`n` → `N`; docs/PROTOCOL.md,
    /// "Sensors"): every temperature, fan, voltage, current and power
    /// reading it exposes, with its group, name, unit and, where the host
    /// gives one, its upper bound ([`proto::sensors::Reading::max`]).
    /// [`proto::sensors::Sensors::sort_by_group`] orders them for display.
    /// Daemons whose info has `sensors=1` ([`crate::Info::serves_sensors`])
    /// answer it; the info names no sensors, as they are read when asked.
    ///
    /// ```no_run
    /// # fn main() -> Result<(), bedside_client::ConnError> {
    /// use bedside_client::proto::sensors::Unit;
    /// let mut c = bedside_client::Client::open("/run/user/1000/bedside.sock", None)?;
    /// for r in c.sensors()?.readings.iter().filter(|r| r.unit == Unit::Celsius) {
    ///     println!("{} {}: {:?} °C (max {:?})", r.group.name(), r.label, r.number(), r.max);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn sensors(&mut self) -> Result<proto::sensors::Sensors, ConnError> {
        decode_sensors(&self.request(&sensors_frame(), resp::SENSORS)?)
    }

    /// The host's coding agents (`g`): the `G` answer's JSON text
    /// (docs/PROTOCOL.md, "`G` object"). A daemon with agent tracking off
    /// answers [`ServerError::NoAgents`]; [`crate::Info::serves_agents`]
    /// tells beforehand.
    pub fn agents(&mut self, req: &AgentsRequest) -> Result<String, ConnError> {
        agents_text(self.request(&req.frame(), resp::AGENTS)?)
    }

    /// [`Client::history`] over a range of [`SystemTime`]s, in buckets of
    /// `step`: whole seconds, as the protocol has them (the start rounded
    /// down, the end and the step up). Buckets start at `range.start`;
    /// for buckets on whole multiples of the step, widen the range with
    /// [`proto::align`] first.
    pub fn history_range(&mut self, range: Range<SystemTime>, step: Duration, names: &[impl AsRef<str>]) -> Result<RFrame, ConnError> {
        let (s, e, st) = secs_of(&range, step)?;
        self.history(s, e, st, names)
    }

    /// What changed on the daemon since the sync that handed out `cursor`
    /// (`y` → `Y`; docs/PROTOCOL.md, "Changes"): per store, the time from
    /// which what it holds may differ from what the client fetched then,
    /// the oldest time it keeps, and the cursor for next time. Daemons
    /// whose info lists it ([`Info::serves_changes`](crate::Info::serves_changes))
    /// answer it; another answers `E` `Corrupt`
    /// ([`ServerError::Corrupt`]). An answer that does not read
    /// ([`proto::changes::parse`]) is [`ConnError::Corrupt`].
    ///
    /// The first time (or after losing the cursor) send
    /// [`Cursor::NONE`](proto::changes::Cursor::NONE), which is also
    /// `Cursor::default()`: a client that keeps an `Option<Cursor>` sends
    /// `stored.unwrap_or_default()`.
    ///
    /// The reconnect flow:
    ///
    /// 1. Keep the cursor of the last complete sync, per daemon (as its
    ///    text, [`Cursor::to_hex`](proto::changes::Cursor::to_hex)).
    /// 2. On reconnecting, ask `changes` with it.
    /// 3. Fetch only what is listed: a history query per tier the client
    ///    keeps, from
    ///    [`Changes::history_start`](proto::changes::Changes::history_start)
    ///    to [`Changes::t`](proto::changes::Changes::t); agent usage from
    ///    `agents`' [`Span::start`](proto::changes::Span::start); finished
    ///    jobs from `jobs`' start. A store that is None is not tracked by
    ///    the daemon; a start that is None has nothing to fetch.
    /// 4. Replace what the client holds from each start on with the
    ///    answers, and keep what is older. With
    ///    [`Changes::full`](proto::changes::Changes::full) the cursor was
    ///    not this daemon's (none, another daemon's, or its change journal
    ///    was lost): the starts are the oldest times kept, so this
    ///    re-fetches everything the daemon has, and the client drops what
    ///    it held of this daemon from those starts on.
    /// 5. Store the new [`Changes::cursor`](proto::changes::Changes::cursor)
    ///    only once every fetch arrived: a sync cut short is done again
    ///    from the old cursor.
    ///
    /// ```no_run
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// use bedside_client::{Client, Cursor};
    ///
    /// // the cursor kept from the last sync with this daemon, if any
    /// let stored: Option<String> = std::fs::read_to_string("nas.cursor").ok();
    /// let cursor: Option<Cursor> = stored.and_then(|s| s.parse().ok());
    ///
    /// let mut c = Client::open("/run/user/1000/bedside.sock", None)?;
    /// if !c.info()?.serves_changes() {
    ///     // an older daemon: no `y`, so fetch everything it keeps and
    ///     // keep no cursor
    ///     return Ok(());
    /// }
    /// let ch = c.changes(&cursor.unwrap_or_default())?;
    /// if ch.full {
    ///     // not our cursor (or none): every start is the oldest time kept,
    ///     // so what follows re-fetches all the daemon keeps
    /// }
    /// // the 1m tier, from where it may have changed, in whole minutes
    /// if let Some(from) = ch.history_start(1) {
    ///     let h = c.history(from - from.rem_euclid(60), ch.t + 60, 60, &["cpu", "mem.used"])?;
    ///     println!("replace from {from} on with {} buckets", h.nb);
    /// }
    /// if let Some(from) = ch.jobs.and_then(|j| j.start()) {
    ///     println!("fetch the jobs that ended since {from}");
    /// }
    /// // every fetch arrived: keep the new cursor for next time
    /// std::fs::write("nas.cursor", ch.cursor.to_hex())?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn changes(&mut self, cursor: &proto::changes::Cursor) -> Result<proto::changes::Changes, ConnError> {
        let p = self.request_with_timeout(&changes_frame(cursor), resp::CHANGES, self.timeout())?;
        decode_changes(&p)
    }
}

impl Subscription {
    /// The host's sensor readings, as [`Client::sensors`], on the
    /// subscribed connection.
    pub fn sensors(&mut self) -> Result<proto::sensors::Sensors, ConnError> {
        decode_sensors(&self.request(&sensors_frame(), resp::SENSORS)?)
    }

    /// The processes of `pids`, as [`Client::processes_by_pid`], on the
    /// subscribed connection.
    pub fn processes_by_pid(&mut self, pids: &[u32]) -> Result<Vec<Process>, ConnError> {
        Ok(self.processes_by_pid_report(pids)?.processes)
    }

    /// [`Client::processes_by_pid_report`] on the subscribed connection.
    pub fn processes_by_pid_report(&mut self, pids: &[u32]) -> Result<Processes, ConnError> {
        if pids.is_empty() {
            return Ok(no_pids());
        }
        decode_procs(&self.request(&procs_pids_frame(pids)?, resp::PROCS)?)
    }

    /// The top processes, as [`Client::processes`], on the subscribed
    /// connection.
    pub fn processes(&mut self, key: SortKey, n: u16) -> Result<Vec<Process>, ConnError> {
        Ok(self.processes_report(key, n)?.processes)
    }

    /// [`Client::processes_report`] on the subscribed connection.
    pub fn processes_report(&mut self, key: SortKey, n: u16) -> Result<Processes, ConnError> {
        decode_procs(&self.request(&procs_frame(key, n), resp::PROCS)?)
    }

    /// [`Client::listening_with`] on the subscribed connection.
    pub fn listening_with(&mut self, req: &ListeningRequest) -> Result<Listening, ConnError> {
        let t = self.timeout();
        self.listening_with_timeout(req, t)
    }

    /// [`Client::listening_with_timeout`] on the subscribed connection.
    pub fn listening_with_timeout(&mut self, req: &ListeningRequest, timeout: Option<Duration>) -> Result<Listening, ConnError> {
        crate::decode_listening(&self.request_with_timeout(&req.frame()?, resp::LISTENING, timeout)?)
    }

    /// The coding agents, as [`Client::agents`], on the subscribed
    /// connection ([`Subscription::request`]).
    pub fn agents(&mut self, req: &AgentsRequest) -> Result<String, ConnError> {
        agents_text(self.request(&req.frame(), resp::AGENTS)?)
    }

    /// History over a range of [`SystemTime`]s, as
    /// [`Client::history_range`], on the subscribed connection.
    pub fn history_range(&mut self, range: Range<SystemTime>, step: Duration, names: &[impl AsRef<str>]) -> Result<RFrame, ConnError> {
        let (s, e, st) = secs_of(&range, step)?;
        self.history(s, e, st, names)
    }

    /// What changed since `cursor`, as [`Client::changes`], on the
    /// subscribed connection.
    pub fn changes(&mut self, cursor: &proto::changes::Cursor) -> Result<proto::changes::Changes, ConnError> {
        decode_changes(&self.request(&changes_frame(cursor), resp::CHANGES)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    #[test]
    fn agents_frames() {
        let mut b = Vec::new();
        proto::usage::request_frame(&mut b, &proto::usage::AgentsRequest::default());
        assert_eq!(AgentsRequest::new().frame(), b);
        let t = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let r = AgentsRequest::new().days_since(t).without_details().periods(Some(90)).skip_cached();
        let q = proto::usage::AgentsRequest::new(1_800_000_000, proto::AGENTS_NO_DETAILS | proto::AGENTS_PERIODS | proto::AGENTS_SKIP_CACHED, 90);
        assert_eq!(r.request(), q);
        assert_eq!(proto::usage::decode(&r.frame()[5..]).unwrap(), q);
        let r = AgentsRequest::new().skip_input().skip_output();
        assert_eq!(r.flags(), proto::AGENTS_SKIP_INPUT | proto::AGENTS_SKIP_OUTPUT);
        // ranges: the whole request as the daemon decodes it
        let r = AgentsRequest::new().periods(None).ranges([t..t + Duration::from_secs(900), t..t], true);
        let f = r.frame();
        let got = proto::usage::decode(&f[5..]).unwrap();
        assert_eq!(
            (got.flags, got.by, got.ranges),
            (proto::AGENTS_PERIODS, proto::usage::BY_KEY, vec![(1_800_000_000, 1_800_000_900), (1_800_000_000, 1_800_000_000)])
        );
    }

    /// The typed process and listening requests: the frames they send and
    /// the answers they read, on a client and a subscription.
    #[test]
    fn processes_and_listening_with_env() {
        use crate::testing::FakeDaemon;
        let (mut c, mut d) = FakeDaemon::pair().unwrap();
        d.frame(resp::PROCS, b"sort=mem\nkeys=cpu,mem\nprocs=2\nwindow=2.00\ninterval=2\n\n42\tme\t1.0\t4096\t-\t-\t-\t-\t-\tsh\tsh -l\t1\tS\t1\t0.50\t-\t-\t-\t-\t-\t-\t-\t1797000000000\t42\t42\n").unwrap();
        d.frame(resp::LISTENING, b"t=5\nenv=sent\n\ntcp\t127.0.0.1\t80\t42\t1\t501\tsh\t-\tA=x%20y\n").unwrap();
        d.frame(resp::LISTENING, b"t=6\n\n").unwrap();
        let p = c.processes_report(SortKey::Mem, 10).unwrap();
        assert_eq!((p.sort, p.procs, p.window), (SortKey::Mem, 2, Duration::from_secs(2)));
        let r = &p.processes[0];
        assert_eq!((r.pid, r.mem, r.args.as_deref(), r.in_foreground()), (42, Some(4096), Some("sh -l"), Some(true)));
        assert_eq!(r.start, Some(std::time::UNIX_EPOCH + Duration::from_secs(1_797_000_000)));
        let l = c.listening_with(&ListeningRequest::new().env(["A", "B", "A"])).unwrap();
        assert_eq!((l.env, l.listeners[0].env.clone()), (proto::listening::EnvStatus::Sent, Some(vec![("A".to_string(), "x y".to_string())])));
        let l = c.listening_report_with_timeout(Some(Duration::from_secs(1))).unwrap();
        assert_eq!((l.time, l.env), (6, proto::listening::EnvStatus::NotAsked));
        let (ty, body) = d.request().unwrap();
        assert_eq!((ty, body.as_slice()), (proto::req::PROCS, &[1u8, 10, 0, 0, 0][..]));
        let (ty, body) = d.request().unwrap();
        assert_eq!((ty, proto::listening::decode_request(&body).unwrap()), (proto::req::LISTENING, vec!["A".to_string(), "B".to_string()]));
        assert_eq!(d.request().unwrap(), (proto::req::LISTENING, vec![0, 0]));
        // names the protocol cannot carry fail before anything is sent
        let e = c.listening_with(&ListeningRequest::new().env(["A=B"])).unwrap_err();
        assert!(matches!(&e, ConnError::Io(io) if io.kind() == std::io::ErrorKind::InvalidInput), "{e:?}");
        let many: Vec<String> = (0..=proto::listening::MAX_ENV_NAMES).map(|i| format!("V{i}")).collect();
        assert!(ListeningRequest::new().env(many).frame().is_err());
        // on a subscription
        d.directory(&[("cpu", 10)]).unwrap();
        let mut s = c.subscribe().unwrap();
        assert_eq!(d.request().unwrap().0, proto::req::SUBSCRIBE);
        d.frame(resp::PROCS, format!("sort=cpu\n\n{}\n", row(1)).as_bytes()).unwrap();
        d.frame(resp::LISTENING, b"t=7\nenv=withheld\n\n").unwrap();
        assert_eq!(s.processes(SortKey::Cpu, 1).unwrap()[0].pid, 1);
        assert_eq!(s.listening_with(&ListeningRequest::new().env(["A"])).unwrap().env, proto::listening::EnvStatus::Withheld);
    }

    /// A `P` row of every column: pid `pid`, 4096 bytes of memory.
    fn row(pid: u32) -> String {
        format!("{pid}\tme\t1.0\t4096\t-\t-\t-\t-\t-\tsh\t\t1\tS\t1\t0.50\t-\t-\t-\t-\t-\t-\t-\t1797000000000\t{pid}\t-")
    }

    /// processes_by_pid sends the list and reads the answer, and sends
    /// nothing for no pids or too many.
    #[test]
    fn processes_by_pid() {
        use crate::testing::FakeDaemon;
        let (mut c, mut d) = FakeDaemon::pair().unwrap();
        d.frame(resp::PROCS, format!("sort=cpu\npids=2\n\n{}\n", row(42)).as_bytes()).unwrap();
        let p = c.processes_by_pid(&[42, 43]).unwrap();
        assert_eq!((p.len(), p[0].pid, p[0].mem), (1, 42, Some(4096)));
        let mut want = Vec::new();
        proto::procs::request_pids_frame(&mut want, SortKey::Cpu, 2, &[42, 43]).unwrap();
        assert_eq!(d.request().unwrap(), (proto::req::PROCS, want[5..].to_vec()));
        assert!(c.processes_by_pid(&[]).unwrap().is_empty());
        let many: Vec<u32> = (0..=proto::procs::MAX_PIDS as u32).collect();
        let e = c.processes_by_pid(&many).unwrap_err();
        assert!(matches!(&e, ConnError::Io(io) if io.kind() == std::io::ErrorKind::InvalidInput), "{e:?}");
        // on a subscription
        d.directory(&[("cpu", 10)]).unwrap();
        let mut s = c.subscribe().unwrap();
        assert_eq!(d.request().unwrap().0, proto::req::SUBSCRIBE);
        d.frame(resp::PROCS, format!("sort=cpu\npids=1\n\n{}\n", row(1)).as_bytes()).unwrap();
        assert_eq!(s.processes_by_pid(&[1]).unwrap()[0].pid, 1);
        assert!(s.processes_by_pid_report(&[]).unwrap().by_pid);
    }

    /// changes sends the cursor and reads the answer, on a client and a
    /// subscription.
    #[test]
    fn changes_requests() {
        use crate::testing::FakeDaemon;
        use proto::changes::{Changes, Cursor};
        let (mut c, mut d) = FakeDaemon::pair().unwrap();
        let mut ans = Changes::default();
        ans.t = 1_800_000_000;
        ans.cursor = proto::changes::Cursor::from_bytes([1; proto::changes::CURSOR_LEN]);
        ans.history_from = Some(1_799_990_000);
        ans.history_oldest = [Some(1_799_000_000), None, None];
        let mut text = String::new();
        proto::changes::write(&mut text, &ans);
        d.frame(resp::CHANGES, text.as_bytes()).unwrap();
        assert_eq!(c.changes(&Cursor::NONE).unwrap(), ans);
        assert_eq!(d.request().unwrap(), (proto::req::CHANGES, vec![0; proto::changes::CURSOR_LEN]));
        d.directory(&[("cpu", 10)]).unwrap();
        let mut s = c.subscribe().unwrap();
        assert_eq!(d.request().unwrap().0, proto::req::SUBSCRIBE);
        d.frame(resp::CHANGES, text.as_bytes()).unwrap();
        assert_eq!(s.changes(&ans.cursor).unwrap().cursor, ans.cursor);
        assert_eq!(d.request().unwrap(), (proto::req::CHANGES, ans.cursor.as_bytes().to_vec()));
    }

    /// sensors asks `n` and reads the typed answer, on a client and a
    /// subscription; an answer that is not text is Corrupt.
    #[test]
    fn sensors_requests() {
        use crate::testing::FakeDaemon;
        use proto::sensors::{Group, Reading, Sensors, Unit, Value};
        let (mut c, mut d) = FakeDaemon::pair().unwrap();
        let mut s = Sensors::default();
        s.t = Some(1_800_000_000);
        let mut fan = Reading::new(Group::Fans, "F0Ac", Unit::Rpm, Value::Number(1200.0));
        fan.max = Some(5000.0);
        s.readings = vec![fan, Reading::new(Group::Battery, "State", Unit::None, Value::Text("charging".into()))];
        d.sensors(&s).unwrap();
        assert_eq!(c.sensors().unwrap(), s);
        assert_eq!(d.request().unwrap(), (proto::req::SENSORS, vec![]));
        d.frame(resp::SENSORS, b"\xff").unwrap();
        assert!(matches!(c.sensors(), Err(ConnError::Corrupt { what: "sensors answer" })));
        d.directory(&[("cpu", 10)]).unwrap();
        let Ok(mut sub) = c.subscribe() else { panic!("subscribed") };
        d.sensors(&s).unwrap();
        assert_eq!(sub.sensors().unwrap().readings[0].fraction(), Some(0.24));
    }

    #[test]
    fn ranges_in_whole_seconds() {
        let t = |ms: u64| UNIX_EPOCH + Duration::from_millis(ms);
        assert_eq!(secs_of(&(t(1_000_500)..t(1_060_000)), Duration::from_millis(1500)).unwrap(), (1000, 1060, 2));
        assert_eq!(secs_of(&(t(1_000_000)..t(1_060_001)), Duration::ZERO).unwrap(), (1000, 1061, 1));
        let bad = |r: Range<SystemTime>, st| matches!(secs_of(&r, st), Err(ConnError::Server(ServerError::BadRange)));
        assert!(bad(t(0)..t(1), Duration::from_secs(1 << 33)));
        assert!(bad(t(0)..t(1000), Duration::MAX));
        assert!(bad(t(1_000_900)..t(1_000_100), Duration::from_secs(1)), "reversed within a second");
        assert!(bad(t(1_000_500)..t(1_000_500), Duration::from_secs(1)), "empty");
    }
}
