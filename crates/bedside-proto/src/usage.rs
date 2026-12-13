//! The coding-agents request (`g`) and its usage ranges
//! (docs/PROTOCOL.md, "Usage ranges").
//!
//! A daemon keeps agent usage in UTC 15-minute buckets. A client that
//! wants totals per local day (or any other span) of the zone it shows
//! computes the spans' boundaries itself, as UTC instants, with its own
//! time-zone data (so a range of 30 days over a DST change is right), and
//! the daemon sums the buckets that start in each `[from, to)`. Every UTC
//! offset in use is a whole multiple of 15 minutes, so a local day of any
//! zone is a whole number of buckets.
//!
//! On the wire `g` is always `i64 since`, `u8 flags`, `u16 days`, `u8 by`
//! ([`BY_KIND`] or [`BY_KEY`]), `u16 n` and `n` × (`i64 from`, `i64 to`);
//! the answer has `ranges` when `n` is not 0.
//!
//! ```
//! use bedside_proto::usage::{self, AgentsRequest};
//!
//! let r = AgentsRequest::new(0, 0, 0).with_ranges(usage::BY_KIND, vec![(1_800_000_000, 1_800_086_400)]);
//! let mut b = Vec::new();
//! usage::request_frame(&mut b, &r);
//! assert_eq!(usage::decode(&b[5..]).unwrap(), r);
//! ```
use crate::codec::{Corrupt, Put as _, Reader};

/// `by`: one row per agent kind and range (with `unpriced`).
pub const BY_KIND: u8 = 0;
/// `by`: one row per kind, model and repository and range.
pub const BY_KEY: u8 = 1;

/// Most ranges in one request (ten years of days); a daemon answers
/// `E` `Corrupt` to more.
pub const MAX_RANGES: usize = 4096;

/// Most time the ranges of one request cover together, seconds (twice
/// [`MAX_RANGES`] days: every day of ten years and periods besides), so a
/// request cannot make a daemon sum its whole history thousands of times;
/// a daemon answers `E` `Corrupt` to more.
pub const MAX_SPAN: i64 = 2 * MAX_RANGES as i64 * 86400;

/// A `g` request as the frame carries it. Later versions may add fields:
/// build one with [`AgentsRequest::new`] (or from
/// [`AgentsRequest::default`], setting the fields), or use bedside-client's
/// `AgentsRequest` builder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct AgentsRequest {
    /// per-day rows (`days`) from the daemon's local day of this time on
    /// (0: none)
    pub since: i64,
    /// `AGENTS_*` flags
    pub flags: u8,
    /// with `AGENTS_PERIODS`: a period of the last that many days too (0: none)
    pub days: u16,
    /// the rows of each range: [`BY_KIND`] or [`BY_KEY`]
    pub by: u8,
    /// `[from, to)` UTC instants to sum the usage over, at most
    /// [`MAX_RANGES`] (none: no `ranges` in the answer)
    pub ranges: Vec<(i64, i64)>,
}

impl AgentsRequest {
    /// Per-day rows from `since` (0: none), `flags` (`AGENTS_*`) and, with
    /// `AGENTS_PERIODS`, a period of the last `days` days (0: none); no
    /// ranges.
    pub fn new(since: i64, flags: u8, days: u16) -> AgentsRequest {
        AgentsRequest { since, flags, days, ..AgentsRequest::default() }
    }

    /// The same with `ranges`, their rows by `by` ([`BY_KIND`] or [`BY_KEY`]).
    pub fn with_ranges(mut self, by: u8, ranges: Vec<(i64, i64)>) -> AgentsRequest {
        self.by = by;
        self.ranges = ranges;
        self
    }
}

/// The `g` frame of `r` (at most [`MAX_RANGES`] of its ranges).
pub fn request_frame(b: &mut Vec<u8>, r: &AgentsRequest) {
    let at = crate::begin(b, crate::req::AGENTS);
    b.i64le(r.since);
    b.push(r.flags);
    b.u16le(r.days);
    b.push(r.by);
    let n = r.ranges.len().min(MAX_RANGES);
    b.u16le(n as u16);
    for &(from, to) in &r.ranges[..n] {
        b.i64le(from);
        b.i64le(to);
    }
    crate::end(b, at);
}

/// A `g` payload (after the type byte). Every field is always there: a
/// payload of another length, more than [`MAX_RANGES`] ranges, a range
/// whose end is before its start or ranges longer than [`MAX_SPAN`]
/// together is Corrupt.
pub fn decode(payload: &[u8]) -> Result<AgentsRequest, Corrupt> {
    let mut r = Reader::new(payload);
    let mut q = AgentsRequest { since: r.i64le()?, flags: r.byte()?, days: r.u16le()?, by: r.byte()?, ..Default::default() };
    let n = r.u16le()? as usize;
    if n > MAX_RANGES || r.rest() != n * 16 {
        return Err(Corrupt);
    }
    q.ranges.reserve(n);
    let mut span: i64 = 0;
    for _ in 0..n {
        let (from, to) = (r.i64le()?, r.i64le()?);
        span = span.saturating_add(to.saturating_sub(from));
        if to < from || span > MAX_SPAN {
            return Err(Corrupt);
        }
        q.ranges.push((from, to));
    }
    Ok(q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_is_fixed_and_round_trips() {
        let mut b = Vec::new();
        let r = AgentsRequest { since: 7, flags: crate::AGENTS_PERIODS, days: 90, ..Default::default() };
        request_frame(&mut b, &r);
        assert_eq!((b[4], b.len()), (crate::req::AGENTS, 5 + 14));
        assert_eq!(decode(&b[5..]).unwrap(), r);
        for cut in 0..b.len() - 5 {
            assert!(decode(&b[5..5 + cut]).is_err(), "cut at {cut}");
        }
        assert!(decode(&[&b[5..], &[0]].concat()).is_err(), "a byte too many");
        let r = AgentsRequest { since: 0, flags: crate::AGENTS_NO_DETAILS, days: 0, by: BY_KEY, ranges: vec![(0, 900), (900, 1800)] };
        b.clear();
        request_frame(&mut b, &r);
        assert_eq!(decode(&b[5..]).unwrap(), r);
        // cut short, backwards, too many
        assert!(decode(&b[5..b.len() - 1]).is_err());
        let mut bad = r.clone();
        bad.ranges = vec![(10, 5)];
        b.clear();
        request_frame(&mut b, &bad);
        assert!(decode(&b[5..]).is_err());
        let mut p = vec![0u8; 8];
        p.extend_from_slice(&[0, 0, 0, BY_KIND]);
        p.extend_from_slice(&((MAX_RANGES + 1) as u16).to_le_bytes());
        p.extend(std::iter::repeat_n(0, (MAX_RANGES + 1) * 16));
        assert!(decode(&p).is_err());
        // the same long range many times: more than MAX_SPAN together
        let mut many = r.clone();
        many.ranges = vec![(0, 400 * 86400); 100];
        b.clear();
        request_frame(&mut b, &many);
        assert!(decode(&b[5..]).is_err());
        many.ranges.truncate(20);
        b.clear();
        request_frame(&mut b, &many);
        assert!(decode(&b[5..]).is_ok());
    }
}
