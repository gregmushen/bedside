//! The machine's time zones over time (`<data>/tz`), so "the machine's
//! local day" stays right for past dates on a laptop that travels.
//!
//! The daemon notes the machine's zone (its IANA name, `tz::
//! machine_zone_name`) about once a minute and appends a line when the
//! name differs from the last one noted: `since name offset` (Unix
//! seconds, the IANA name as a JSON string, the UTC offset then). A time
//! before the first line is in the first zone; the zone of the last line
//! is the machine's own (`Zone::Local`), and an earlier one is read from
//! the tz database by name (or, without one, is its offset). The daemon's
//! own per-day rows of agent usage (the `g` answer's `days`, `today`,
//! `periods`) and the alerts' cost today use it.
use crate::tz::{self, Zone};
use std::fmt::Write as _;
use std::path::Path;

pub const FILE: &str = "tz";
const MAGIC: &str = "bedside-tz 1";
/// Lines kept (a year of daily flights is far fewer).
const MAX_ENTRIES: usize = 1000;

#[derive(Clone, Debug)]
struct Entry {
    since: i64,
    name: String,
    offset: i32,
    /// its rules, read once (`Zone::of_host`): an earlier zone's days are
    /// asked for often
    zone: Zone,
}

impl PartialEq for Entry {
    fn eq(&self, o: &Entry) -> bool {
        (self.since, &self.name, self.offset) == (o.since, &o.name, o.offset)
    }
}

impl Entry {
    fn new(since: i64, name: String, offset: i32) -> Entry {
        let zone = Zone::of_host(Some(&name), Some(offset)).unwrap_or(Zone::Local);
        Entry { since, name, offset, zone }
    }
}

/// The zones the machine was in, oldest first.
#[derive(Clone, Debug, Default)]
pub struct ZoneLog {
    entries: Vec<Entry>,
}

impl ZoneLog {
    /// The log in `data_dir` (empty when there is none, or it is not one).
    pub fn load(data_dir: &Path) -> ZoneLog {
        std::fs::read(data_dir.join(FILE)).map(|b| ZoneLog::parse(&String::from_utf8_lossy(&b))).unwrap_or_default()
    }

    /// Unknown or broken lines are skipped; lines out of order are sorted.
    pub fn parse(text: &str) -> ZoneLog {
        let mut lines = text.lines();
        if lines.next() != Some(MAGIC) {
            return ZoneLog::default();
        }
        let mut entries: Vec<Entry> = lines
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                let [since, name, offset] = f[..] else { return None };
                let name = crate::json::parse(name).ok()?.as_str()?.to_string();
                Some(Entry::new(since.parse().ok()?, name, offset.parse().ok().filter(|o: &i32| o.unsigned_abs() <= 26 * 3600)?))
            })
            .collect();
        entries.sort_by_key(|e| e.since);
        ZoneLog { entries }
    }

    fn text(&self) -> String {
        let mut s = format!("{MAGIC}\n");
        for e in &self.entries {
            let _ = write!(s, "{}\t", e.since);
            crate::json::write_str(&mut s, &e.name);
            let _ = writeln!(s, "\t{}", e.offset);
        }
        s
    }

    /// Note the machine's zone at `now`: `name` (None: unknown, nothing is
    /// noted) with its current `offset`. A name other than the last one
    /// noted is added and the file in `data_dir` rewritten (when `data_dir`
    /// is given). Returns whether the zone changed since the last note (not
    /// on the first one).
    pub fn note(&mut self, data_dir: Option<&Path>, now: i64, name: Option<&str>, offset: i32) -> bool {
        let Some(name) = name.filter(|n| !n.is_empty()) else { return false };
        if self.entries.last().is_some_and(|e| e.name == name) {
            return false;
        }
        let changed = !self.entries.is_empty();
        self.entries.push(Entry::new(now, name.to_string(), offset));
        if self.entries.len() > MAX_ENTRIES {
            self.entries.drain(..self.entries.len() - MAX_ENTRIES);
        }
        if let Some(dir) = data_dir
            && let Err(e) = crate::sys::mkdirp(dir).and_then(|_| crate::sys::write_atomic(dir, FILE, self.text().as_bytes()))
        {
            crate::elog!("time zone log {}: {e}", dir.join(FILE).display());
        }
        changed
    }

    /// The line in effect at `t` (before the first line, the first).
    fn index_at(&self, t: i64) -> usize {
        self.entries.partition_point(|e| e.since <= t).saturating_sub(1)
    }

    /// The zone the machine was in at `t`.
    pub fn zone_at(&self, t: i64) -> Zone {
        let i = self.index_at(t);
        match self.entries.get(i) {
            // the last line is the zone the machine is in
            Some(e) if i + 1 < self.entries.len() => e.zone.clone(),
            _ => Zone::Local,
        }
    }

    /// The first instant of the machine's local day at `t`. A change of
    /// zone ends a day: the day it changed in starts at the change (so the
    /// days never overlap, whichever way the clock moved).
    pub fn day_start(&self, t: i64) -> i64 {
        let s = self.zone_at(t).day_start(t);
        match self.index_at(t) {
            i if i > 0 => s.max(self.entries[i].since),
            _ => s,
        }
    }

    /// The first instant of the day after the one that starts at `d` (a
    /// day start): the zone's next midnight, or the next change of zone
    /// if that comes first.
    fn next_day_start(&self, d: i64) -> i64 {
        let midnight = self.zone_at(d).day_start_add(d, 1);
        let i = self.index_at(d);
        match self.entries.get(i + 1) {
            Some(e) if e.since > d && e.since < midnight => e.since,
            _ => midnight,
        }
    }

    /// The first instant of the machine's local day `n` days after (or,
    /// negative, before) the day of `t`.
    pub fn day_start_add(&self, t: i64, n: i64) -> i64 {
        if self.entries.len() <= 1 {
            return Zone::Local.day_start_add(t, n);
        }
        let mut d = self.day_start(t);
        for _ in 0..n.unsigned_abs().min(100_000) {
            d = if n < 0 { self.day_start(d - 1) } else { self.next_day_start(d) };
        }
        d
    }

    /// "YYYY-MM-DD" of the machine's local day at `t`.
    pub fn date(&self, t: i64) -> String {
        self.zone_at(t).date(t)
    }
}

/// This machine's zone name and current offset, for the info (`tz`,
/// `tz_offset`) and the log.
pub fn machine_zone(now: i64) -> (Option<String>, i32) {
    (tz::machine_zone_name(), Zone::Local.offset_at(now))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_changes_and_reads_back() {
        let dir = crate::store::TmpDir::new("zonelog");
        let mut z = ZoneLog::load(&dir.0);
        assert!(!z.note(Some(&dir.0), 1000, Some("Europe/Paris"), 3600), "the first note is no change");
        assert!(!z.note(Some(&dir.0), 2000, Some("Europe/Paris"), 7200), "the same zone: nothing new");
        assert!(!z.note(Some(&dir.0), 2500, None, 0), "an unknown zone notes nothing");
        assert!(z.note(Some(&dir.0), 3000, Some("Asia/Kolkata"), 19800));
        let back = ZoneLog::load(&dir.0);
        assert_eq!(back.entries, z.entries);
        assert_eq!(back.entries.len(), 2);
        // the last zone is this machine's own; times before the first line
        // are in the first zone
        assert!(matches!(back.zone_at(5000), Zone::Local));
        assert!(!matches!(back.zone_at(10), Zone::Local));
        assert!(!matches!(back.zone_at(2999), Zone::Local));
        assert_eq!(ZoneLog::parse("other\n1\t\"x\"\t0\n").entries.len(), 0);
        assert_eq!(ZoneLog::parse("bedside-tz 1\nbad\n5\t\"UTC\"\t0\n1\t\"x\"\t99999999\n").entries.len(), 1);
    }

    /// Days in an older zone end at that zone's midnight.
    #[test]
    fn days_follow_the_zone_of_their_time() {
        let mut z = ZoneLog::default();
        // 2026-06-01 00:00 UTC: in Kolkata until then, then here
        let switch = crate::timeutil::days_from_civil(2026, 6, 1) * 86400;
        z.note(None, 0, Some("Asia/Kolkata"), 19800);
        z.note(None, switch, Some("Local/Here"), 0);
        let Ok(kol) = Zone::parse("Asia/Kolkata") else { return };
        let t = switch - 30 * 86400 + 3600;
        assert_eq!(z.day_start(t), kol.day_start(t));
        assert_eq!(z.date(t), kol.date(t));
        let now = switch + 10 * 86400;
        assert_eq!(z.day_start(now), Zone::Local.day_start(now));
        // stepping back over the change
        let back = z.day_start_add(now, -20);
        assert_eq!(back, kol.day_start(back), "{back}");
    }

    /// A change of zone ends a day: today always holds now, and days step
    /// forward and back over the change in order, whichever way the clock
    /// moved.
    #[test]
    fn a_change_of_zone_ends_the_day() {
        let (Ok(kol), Ok(la)) = (Zone::parse("Asia/Kolkata"), Zone::parse("America/Los_Angeles")) else { return };
        let switch = crate::timeutil::days_from_civil(2026, 6, 1) * 86400;
        for (a, b) in [("Asia/Kolkata", "America/Los_Angeles"), ("America/Los_Angeles", "Asia/Kolkata")] {
            let mut z = ZoneLog::default();
            z.note(None, 0, Some(a), 0);
            z.note(None, switch, Some(b), 0);
            z.note(None, switch + 100 * 86400, Some("Europe/Paris"), 0);
            for t in (switch - 3 * 86400..switch + 3 * 86400).step_by(1800) {
                let (s, e) = (z.day_start(t), z.day_start_add(t, 1));
                assert!(s <= t && t < e, "{a}->{b} {t}: [{s}, {e})");
                assert_eq!(z.day_start_add(e, -1), s, "{a}->{b} {t}: back from the next day");
            }
            assert_eq!(z.day_start(switch + 60), switch, "the day of the change starts at it");
        }
        let _ = (kol, la);
    }
}
