//! Agent usage in the zone a client shows (`--tz`).
//!
//! A daemon keeps agent usage in UTC 15-minute buckets (src/agents). A
//! client that shows local days computes their boundaries in its zone and
//! asks the daemon to sum the buckets between them (`proto::usage`), so the
//! days are right in any zone, DST changes included. `host` asks for the
//! daemon's own days instead (the machine's zone, as it was at each date).
use crate::json::Value;
use crate::proto::agents::{Agents, Period};
use crate::proto::usage::{self, AgentsRequest};
use crate::tz::Zone;
use std::sync::OnceLock;

/// Where a client counts local days.
#[derive(Clone, Debug)]
pub enum View {
    /// the daemon's: each host's own zone
    Host,
    /// this zone, for every host
    Zone(Zone),
}

impl View {
    /// `host`, or what `Zone::parse` takes (`local`, `UTC`, an IANA name
    /// such as `Asia/Kolkata`, an offset such as `+05:30`).
    pub fn parse(spec: &str) -> Result<View, String> {
        if spec.eq_ignore_ascii_case("host") {
            return Ok(View::Host);
        }
        Zone::parse(spec).map(View::Zone)
    }

    /// The zone, or None for `host`.
    pub fn zone(&self) -> Option<&Zone> {
        match self {
            View::Host => None,
            View::Zone(z) => Some(z),
        }
    }
}

static VIEW: OnceLock<View> = OnceLock::new();

/// The zone the TUI and the reports show (`--tz`, else the config's
/// `tz`); set once at start.
pub fn set_view(v: View) {
    let _ = VIEW.set(v);
}

/// The zone shown: this machine's (`local`) unless set.
pub fn view() -> View {
    VIEW.get().cloned().unwrap_or(View::Zone(Zone::Local))
}

/// The spans of the agents view's periods in `z` at `now`: today,
/// yesterday, the last 7 and 30 days (today included), and the last `days`
/// days when that is another one.
pub fn period_ranges(z: &Zone, now: i64, days: u16) -> Vec<(i64, i64)> {
    let today = z.day_start(now);
    let tomorrow = z.day_start_add(now, 1);
    let back = |n: i64| z.day_start_add(now, -n);
    let mut v = vec![(today, tomorrow), (back(1), today), (back(6), tomorrow), (back(29), tomorrow)];
    if days > 0 && days != 7 && days != 30 {
        v.push((back(days as i64 - 1), tomorrow));
    }
    v
}

/// The local days of `z` from the day of `since` to the day of `now`, as
/// `[start, end)` spans (the newest `usage::MAX_RANGES` of them).
pub fn day_ranges(z: &Zone, since: i64, now: i64) -> Vec<(i64, i64)> {
    let mut v = Vec::new();
    let mut d = z.day_start(since.min(now));
    while d <= now {
        let next = z.day_start_add(d, 1);
        if next <= d {
            break;
        }
        v.push((d, next));
        d = next;
    }
    if v.len() > usage::MAX_RANGES {
        v.drain(..v.len() - usage::MAX_RANGES);
    }
    v
}

/// The agents view's request: the live list and the periods, in `view`'s
/// zone (ranges the daemon sums), or with `host` the daemon's own periods.
/// `flags`: the `AGENTS_SKIP_*` and `AGENTS_NO_DETAILS` flags.
pub fn encode_periods(b: &mut Vec<u8>, flags: u8, days: u16, view: &View, now: i64) {
    match view.zone() {
        Some(z) => {
            let r = AgentsRequest::new(0, flags, 0).with_ranges(usage::BY_KIND, period_ranges(z, now, days));
            usage::request_frame(b, &r);
        }
        None => crate::proto::agents_frame(b, 0, flags | crate::proto::AGENTS_PERIODS, days),
    }
}

/// The name of a period span (in the order `period_ranges` gives them).
fn period_name(i: usize, from: i64, to: i64) -> String {
    match i {
        0 => "today".into(),
        1 => "yesterday".into(),
        // whole local days: 23- and 25-hour days round to one
        _ => format!("{}d", ((to - from) as f64 / 86400.0).round() as i64),
    }
}

/// An answer to `encode_periods` with `ranges`, rewritten with `today`,
/// `periods` and `oldest` in `view`'s zone in place of the daemon's, so
/// the views read one form. False: nothing to rewrite (no ranges, or
/// `host`); the answer stays as it is.
pub fn localize(a: &mut Agents, view: &View) -> bool {
    let Some(z) = view.zone() else { return false };
    if a.ranges.is_empty() {
        return false;
    }
    let ranges = std::mem::take(&mut a.ranges);
    a.today = ranges.first().map(|r| r.rows.clone()).unwrap_or_default();
    a.periods = ranges
        .into_iter()
        .enumerate()
        .map(|(i, r)| Period::default().with_name(period_name(i, r.from, r.to)).with_from(z.date(r.from)).with_kinds(r.rows))
        .collect();
    a.oldest = a.oldest_t.take().map(|t| z.date(t));
    true
}

/// The rows of an answer's `ranges` (by kind, model and repository, one
/// range per local day of `z`) as per-day rows: each with its `day`.
pub fn day_rows(v: &Value, z: &Zone) -> Vec<Value> {
    let mut out = Vec::new();
    for r in v.get("ranges").and_then(Value::as_arr).unwrap_or(&[]) {
        let day = z.date(r.num_of("from").unwrap_or(0.0) as i64);
        for row in r.get("rows").and_then(Value::as_arr).unwrap_or(&[]) {
            if let Value::Obj(kv) = row {
                let mut kv = kv.clone();
                kv.insert(0, ("day".into(), Value::Str(day.clone())));
                out.push(Value::Obj(kv));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_parse() {
        assert!(matches!(View::parse("host"), Ok(View::Host)));
        assert!(matches!(View::parse("local"), Ok(View::Zone(Zone::Local))));
        assert!(matches!(View::parse("UTC"), Ok(View::Zone(Zone::Utc))));
        assert!(View::parse("../etc/passwd").is_err());
    }

    /// Periods are whole local days of the zone, today included; a DST
    /// change inside one does not move its first day.
    #[test]
    fn periods_and_days_in_a_zone() {
        let Ok(z) = Zone::parse("America/Los_Angeles") else { return };
        // 2026-03-10 15:00 PDT, two days after the change
        let now = z.utc_of(2026, 3, 10, 15, 0, 0);
        let p = period_ranges(&z, now, 90);
        assert_eq!(p.len(), 5);
        assert_eq!(p[0], (z.utc_of(2026, 3, 10, 0, 0, 0), z.utc_of(2026, 3, 11, 0, 0, 0)));
        assert_eq!(p[1].0, z.utc_of(2026, 3, 9, 0, 0, 0));
        assert_eq!(z.date(p[2].0), "2026-03-04");
        assert_eq!(period_name(2, p[2].0, p[2].1), "7d");
        assert_eq!(period_name(3, p[3].0, p[3].1), "30d");
        assert_eq!(period_name(4, p[4].0, p[4].1), "90d");
        assert_eq!(period_ranges(&z, now, 30).len(), 4, "30 is a usual one");
        let d = day_ranges(&z, z.utc_of(2026, 3, 7, 12, 0, 0), now);
        assert_eq!(d.len(), 4);
        assert_eq!(d[1].1 - d[1].0, 23 * 3600, "2026-03-08 is 23 hours long");
        assert!(d.windows(2).all(|w| w[0].1 == w[1].0));
    }

    #[test]
    fn requests_by_view_and_daemon() {
        let mut b = Vec::new();
        encode_periods(&mut b, crate::proto::AGENTS_NO_DETAILS, 0, &View::Zone(Zone::Utc), 1_800_000_000);
        let q = usage::decode(&b[5..]).unwrap();
        assert_eq!((q.flags, q.ranges.len(), q.by), (crate::proto::AGENTS_NO_DETAILS, 4, usage::BY_KIND));
        assert_eq!(q.ranges[0], (1_799_971_200, 1_800_057_600));
        // the host's zone: the daemon's periods
        b.clear();
        encode_periods(&mut b, 0, 9, &View::Host, 1_800_000_000);
        let q = usage::decode(&b[5..]).unwrap();
        assert_eq!((q.flags, q.days, q.ranges.len()), (crate::proto::AGENTS_PERIODS, 9, 0));
    }

    #[test]
    fn ranges_become_periods_and_days() {
        let ans = br#"{"t":5,"live":[],"today":[{"kind":"x","tok":1}],"periods":[],"oldest":"1999-01-01","ranges":[
            {"from":86400,"to":172800,"rows":[{"kind":"claude","tok":3}]},
            {"from":0,"to":86400,"rows":[]},
            {"from":-432000,"to":172800,"rows":[{"kind":"claude","tok":5}]}],"oldest_t":0,"spark":[1,2]}"#;
        let mut a = crate::proto::agents::parse(ans).unwrap();
        assert!(localize(&mut a, &View::Zone(Zone::Utc)));
        assert_eq!(a.today[0].tokens.total, 3);
        let names: Vec<(&str, &str)> = a.periods.iter().map(|p| (p.name.as_str(), p.from.as_str())).collect();
        assert_eq!(names, [("today", "1970-01-02"), ("yesterday", "1970-01-01"), ("7d", "1969-12-27")]);
        assert_eq!(a.oldest.as_deref(), Some("1970-01-01"));
        assert!(a.ranges.is_empty() && a.oldest_t.is_none() && a.spark == [1, 2]);
        let mut a = crate::proto::agents::parse(ans).unwrap();
        assert!(!localize(&mut a, &View::Host));
        let mut a = crate::proto::agents::parse(br#"{"t":1,"periods":[]}"#).unwrap();
        assert!(!localize(&mut a, &View::Zone(Zone::Utc)), "an answer without ranges stays");
        let rows = day_rows(&crate::json::parse(std::str::from_utf8(ans).unwrap()).unwrap(), &Zone::Utc);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].str_of("day"), rows[0].str_of("kind")), ("1970-01-02", "claude"));
    }
}
