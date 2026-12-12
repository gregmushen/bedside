//! Agent usage in the zone a client shows (`--tz`).
//!
//! A daemon keeps agent usage in UTC 15-minute buckets (src/agents). A
//! client that shows local days computes their boundaries in its zone and
//! asks the daemon to sum the buckets between them (`proto::usage`), so the
//! days are right in any zone, DST changes included. `host` asks for the
//! daemon's own days instead (the machine's zone, as it was at each date),
//! and is what an older daemon, which cannot sum ranges, answers anyway.
use crate::json::Value;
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
/// zone where the daemon sums ranges (`ranges_ok`: its info's
/// `agent_ranges=1`), else the daemon's own periods. `flags`: the
/// `AGENTS_SKIP_*` and `AGENTS_NO_DETAILS` flags.
pub fn encode_periods(b: &mut Vec<u8>, flags: u8, days: u16, ranges_ok: bool, view: &View, now: i64) {
    match view.zone() {
        Some(z) if ranges_ok => {
            let r = AgentsRequest { flags: flags | usage::RANGES, by: usage::BY_KIND, ranges: period_ranges(z, now, days), ..Default::default() };
            usage::encode(b, &r);
        }
        _ => crate::proto::encode_agents_days(b, 0, flags | crate::proto::AGENTS_PERIODS, days),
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
/// the views read one form. None: nothing to rewrite (no ranges, `host`,
/// not JSON); the answer is used as it is.
pub fn localize(payload: &[u8], view: &View) -> Option<Vec<u8>> {
    let z = view.zone()?;
    let Ok(Value::Obj(kv)) = crate::json::parse(std::str::from_utf8(payload).ok()?) else { return None };
    let ranges = kv.iter().find(|(k, _)| k == "ranges").and_then(|(_, v)| v.as_arr())?;
    let rows = |r: &Value| r.get("rows").cloned().unwrap_or(Value::Arr(Vec::new()));
    let span = |r: &Value| (r.num_of("from").unwrap_or(0.0) as i64, r.num_of("to").unwrap_or(0.0) as i64);
    let periods: Vec<Value> = ranges
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (from, to) = span(r);
            Value::Obj(vec![("name".into(), Value::Str(period_name(i, from, to))), ("from".into(), Value::Str(z.date(from))), ("kinds".into(), rows(r))])
        })
        .collect();
    let today = ranges.first().map(rows);
    let oldest = kv.iter().find(|(k, _)| k == "oldest_t").and_then(|(_, v)| v.as_f64()).map(|t| Value::Str(z.date(t as i64)));
    let mut out: Vec<(String, Value)> =
        kv.iter().filter(|(k, _)| !matches!(k.as_str(), "today" | "periods" | "oldest" | "ranges" | "oldest_t")).cloned().collect();
    if let Some(t) = today {
        out.push(("today".into(), t));
    }
    out.push(("periods".into(), Value::Arr(periods)));
    if let Some(o) = oldest {
        out.push(("oldest".into(), o));
    }
    let mut s = String::with_capacity(payload.len());
    Value::Obj(out).write(&mut s);
    Some(s.into_bytes())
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
        encode_periods(&mut b, crate::proto::AGENTS_NO_DETAILS, 0, true, &View::Zone(Zone::Utc), 1_800_000_000);
        let q = usage::decode(&b[5..]).unwrap();
        assert_eq!((q.flags & usage::RANGES != 0, q.ranges.len(), q.by), (true, 4, usage::BY_KIND));
        assert_eq!(q.ranges[0], (1_799_971_200, 1_800_057_600));
        // an older daemon, or the host's zone: the daemon's periods
        for (ok, view) in [(false, View::Zone(Zone::Utc)), (true, View::Host)] {
            b.clear();
            encode_periods(&mut b, 0, 9, ok, &view, 1_800_000_000);
            let q = usage::decode(&b[5..]).unwrap();
            assert_eq!((q.flags, q.days), (crate::proto::AGENTS_PERIODS, 9));
        }
    }

    #[test]
    fn ranges_become_periods_and_days() {
        let ans = br#"{"t":5,"live":[],"today":[{"kind":"x","tok":1}],"periods":[],"oldest":"1999-01-01","ranges":[
            {"from":86400,"to":172800,"rows":[{"kind":"claude","tok":3}]},
            {"from":0,"to":86400,"rows":[]},
            {"from":-432000,"to":172800,"rows":[{"kind":"claude","tok":5}]}],"oldest_t":0,"spark":[1,2]}"#;
        let out = localize(ans, &View::Zone(Zone::Utc)).unwrap();
        let v = crate::json::parse(std::str::from_utf8(&out).unwrap()).unwrap();
        assert_eq!(v.get("today").and_then(Value::as_arr).unwrap()[0].num_of("tok"), Some(3.0));
        let ps = v.get("periods").and_then(Value::as_arr).unwrap();
        let names: Vec<(&str, &str)> = ps.iter().map(|p| (p.str_of("name"), p.str_of("from"))).collect();
        assert_eq!(names, [("today", "1970-01-02"), ("yesterday", "1970-01-01"), ("7d", "1969-12-27")]);
        assert_eq!(v.str_of("oldest"), "1970-01-01");
        assert!(v.get("ranges").is_none() && v.get("spark").is_some());
        assert!(localize(ans, &View::Host).is_none());
        assert!(localize(br#"{"t":1,"periods":[]}"#, &View::Zone(Zone::Utc)).is_none(), "an older daemon's answer stays");
        let rows = day_rows(&crate::json::parse(std::str::from_utf8(ans).unwrap()).unwrap(), &Zone::Utc);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].str_of("day"), rows[0].str_of("kind")), ("1970-01-02", "claude"));
    }
}
