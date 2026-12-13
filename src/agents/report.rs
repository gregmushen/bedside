//! `bedside agents`: token totals, cost and sessions per kind, repository,
//! model or day (`--by`), and `--live`: the running sessions.
use crate::config::Config;
use crate::json::{self, Value};
use crate::proto::agents::Usage;
use crate::report::{Source, parse_since_in, write_out};
use crate::sys;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io;

use crate::textfmt::{age, count, money, repo_label, short_model};

#[derive(Default)]
struct Row {
    tok: [f64; 5],
    cost: Option<f64>,
    sessions: f64,
    active_min: f64,
    reqs: f64,
    /// part of it is an older version's per-day total (`approx`)
    approx: bool,
}

fn add(r: &mut Row, o: &Usage) {
    let t = &o.tokens;
    for (i, n) in [t.input, t.output, t.cache_read, t.cache_write, t.reasoning].into_iter().enumerate() {
        r.tok[i] += n as f64;
    }
    if let Some(c) = o.cost {
        r.cost = Some(r.cost.unwrap_or(0.0) + c);
    }
    r.sessions += o.sessions as f64;
    r.active_min += o.active_min.unwrap_or(0.0);
    r.reqs += o.reqs.unwrap_or(0) as f64;
    r.approx |= o.approx;
}

fn row_line(o: &mut String, key: &str, r: &Row) {
    let total = r.tok[0] + r.tok[1] + r.tok[2] + r.tok[3];
    let _ = writeln!(
        o,
        "{:<28} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>9} {:>8} {:>8} {:>8}",
        if r.approx { format!("{} ≈", crate::sys::ucut(key, 26)) } else { crate::sys::ucut(key, 28).to_string() },
        count(total),
        count(r.tok[0]),
        count(r.tok[1]),
        count(r.tok[2]),
        count(r.tok[3]),
        count(r.tok[4]),
        money(r.cost),
        format!("{:.0}", r.sessions),
        format!("{:.1}", r.active_min / 60.0),
        count(r.reqs)
    );
}

pub fn run(cfg: &Config, host: Option<&str>, since: Option<&str>, by: Option<&str>, live: bool, as_json: bool, privacy: u8) -> io::Result<()> {
    let mut src = Source::open(cfg, host)?;
    let zone = src.zone();
    let since_t = parse_since_in(since, "7d", &zone)?;
    let flags = if privacy >= 1 { crate::proto::AGENTS_NO_DETAILS } else { 0 };
    // the days of the zone shown (`--tz`), summed by the daemon from its
    // UTC buckets; `host`: the daemon's own days
    let view = crate::agentzone::view();
    let ranged = !live && view.zone().is_some();
    let mut text = if ranged {
        use crate::proto::usage;
        let req = usage::AgentsRequest::new(0, flags, 0).with_ranges(usage::BY_KEY, crate::agentzone::day_ranges(&zone, since_t, sys::now()));
        src.agents_request(&req)?
    } else {
        src.agents_json(if live { 0 } else { since_t }, flags)?
    };
    if ranged {
        // the per-day rows of the zone, in the `days` the rest reads
        let mut v = json::parse(&text).map_err(|_| io::Error::from(crate::codec::Corrupt))?;
        let rows = crate::agentzone::day_rows(&v, &zone);
        if let Value::Obj(kv) = &mut v {
            kv.retain(|(k, _)| k != "days" && k != "ranges");
            kv.push(("days".into(), Value::Arr(rows)));
            kv.push(("tz".into(), Value::Str(zone.label())));
        }
        text.clear();
        v.write(&mut text);
    }
    if live && text.contains("\"cpu\":null") && text.contains("\"pid\":") {
        // CPU % needs two readings of the process trees: ask again
        std::thread::sleep(std::time::Duration::from_millis(1100));
        text = src.agents_json(0, flags)?;
    }
    if as_json {
        return write_out(&(text + "\n"));
    }
    let v = crate::proto::agents::parse(text.as_bytes()).map_err(io::Error::from)?;
    let now = if v.t != 0 { v.t } else { sys::now() };
    let details = v.details && privacy == 0;
    let mut o = String::new();
    if live {
        let _ = writeln!(o, "{}  ·  live agent sessions\n", if privacy >= 1 { "host" } else { src.label.as_str() });
        let rows = &v.live;
        if rows.is_empty() {
            o.push_str("no agent sessions in the last 15 minutes\n");
            return write_out(&o);
        }
        let _ = writeln!(
            o,
            "{:<8} {:<8} {:<28} {:<16} {:>6} {:>6} {:>7} {:>8} {:>8} {:>8} {:>7}",
            "kind", "state", "repo", "model", "age", "cpu%", "rss", "tok/min", "tokens", "cost", "pid"
        );
        for r in rows {
            let repo = if details { repo_label(r.repo.as_deref().unwrap_or(""), r.worktree.as_deref().unwrap_or("")) } else { "-".into() };
            let start = r.start;
            let _ = writeln!(
                o,
                "{:<8} {:<8} {:<28} {:<16} {:>6} {:>6} {:>7} {:>8} {:>8} {:>8} {:>7}",
                r.kind,
                r.state.name(),
                sys::ucut(&repo, 28),
                sys::ucut(short_model(&r.model), 16),
                if start > 0 { age(now - start).to_string() } else { "-".into() },
                r.cpu.map_or("-".into(), |c| format!("{:.0}", c)),
                r.rss.map_or("-".into(), |m| crate::textfmt::human(m as f64, "").to_string()),
                count(r.tok_min),
                count(r.tokens.total as f64),
                money(r.cost),
                r.pid.map_or("-".into(), |p| p.to_string())
            );
        }
        return write_out(&o);
    }
    let by = by.unwrap_or("kind");
    if !matches!(by, "kind" | "repo" | "model" | "day") {
        crate::elog!("--by takes kind, repo, model or day");
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "BadArgs"));
    }
    let offline = v.offline;
    let shown = match &view {
        crate::agentzone::View::Zone(crate::tz::Zone::Local) => String::new(),
        _ => format!(" ({})", zone.label()),
    };
    let _ = writeln!(
        o,
        "{}  ·  agents since {}{shown}{}\n",
        if privacy >= 1 { "host" } else { src.label.as_str() },
        crate::report::fmt_in(&zone, since_t),
        if offline { " (agents' files, no daemon)" } else { "" }
    );
    if v.rebuilding {
        o.push_str("(the daemon is converting an older version's totals and reading the agents' logs again: these totals still grow)\n\n");
    }
    let mut groups: BTreeMap<String, Row> = BTreeMap::new();
    let mut total = Row::default();
    for d in &v.days {
        let key = match by {
            "repo" => {
                if details {
                    repo_label(d.repo.as_deref().unwrap_or(""), "")
                } else {
                    "(hidden)".into()
                }
            }
            "model" => d.model.clone().unwrap_or_default(),
            "day" => d.day.clone().unwrap_or_default(),
            _ => d.kind.clone(),
        };
        add(groups.entry(key).or_default(), d);
        add(&mut total, d);
    }
    if groups.is_empty() {
        o.push_str("no agent usage recorded in this period\n");
    } else {
        let _ = writeln!(
            o,
            "{:<28} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>9} {:>8} {:>8} {:>8}",
            by, "tokens", "in", "out", "cache_r", "cache_w", "reason", "cost*", "sessions", "active h", "requests"
        );
        let mut list: Vec<(&String, &Row)> = groups.iter().collect();
        if by != "day" {
            list.sort_by(|a, b| {
                let t = |r: &Row| r.tok.iter().take(4).sum::<f64>();
                t(b.1).total_cmp(&t(a.1))
            });
        }
        for (k, r) in list {
            row_line(&mut o, if k.is_empty() { "(unknown)" } else { k }, r);
        }
        if groups.len() > 1 {
            row_line(&mut o, "total", &total);
        }
        if total.approx {
            o.push_str("\n≈ includes an older version's per-day totals of days whose logs are gone (whole days, at their start)");
        }
        o.push_str("\n* cost: as the agent logged it (Pi, Grok Build; Copilot AI credits at copilot_usd_per_credit), else estimated from list prices (bedside prices); models without a price: -\n");
    }
    let lims = &v.limits;
    if !lims.is_empty() {
        o.push_str("\nplan limits: ");
        for (i, l) in lims.iter().enumerate() {
            if i > 0 {
                o.push_str(" · ");
            }
            let _ = write!(o, "{} {} {:.0}%", l.kind, l.name, l.used_pct);
            let r = l.resets_at;
            if r > now {
                let _ = write!(o, " (resets {})", sys::fmt_local(r));
            }
        }
        o.push('\n');
    }
    if !v.live.is_empty() {
        let working = v.working().count();
        let _ = writeln!(o, "\nlive: {} sessions, {working} working (bedside agents --live)", v.live.len());
    }
    write_out(&o)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn number_and_label_formats() {
        assert_eq!(count(999.0), "999");
        assert_eq!(count(1234.0), "1.2k");
        assert_eq!(count(5_600_000.0), "5.6M");
        assert_eq!(count(123_456_789.0), "123M");
        assert_eq!(money(Some(1.234)), "$1.23");
        assert_eq!(money(None), "-");
        assert_eq!(age(125).to_string(), "2m");
        assert_eq!(age(7300).to_string(), "2h01m");
        assert_eq!(repo_label("/a/b/bedside", "wt-1"), "bedside (wt-1)");
        assert_eq!(repo_label("", ""), "-");
        assert_eq!(short_model("claude-opus-5-5"), "opus-5-5");
    }
}
