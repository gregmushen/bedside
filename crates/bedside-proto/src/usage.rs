//! Coding-agent usage over ranges of time the client chooses (the `g`
//! request with [`RANGES`]; docs/PROTOCOL.md, "Usage ranges").
//!
//! A daemon keeps agent usage in UTC 15-minute buckets. A client that
//! wants totals per local day (or any other span) of the zone it shows
//! computes the spans' boundaries itself, as UTC instants, with its own
//! time-zone data (so a range of 30 days over a DST change is right), and
//! the daemon sums the buckets that start in each `[from, to)`. Every UTC
//! offset in use is a whole multiple of 15 minutes, so a local day of any
//! zone is a whole number of buckets.
//!
//! On the wire this is the `g` payload with [`RANGES`] set in its flags,
//! the optional `u16 days` always present, then `u8 by` ([`BY_KIND`] or
//! [`BY_KEY`]), `u16 n` and `n` × (`i64 from`, `i64 to`). A daemon that
//! does not know the flag reads the first fields and answers without
//! `ranges`; the client then falls back to the daemon's own per-day rows.
//!
//! ```
//! use bedside_proto::usage::{self, AgentsRequest};
//!
//! let r = AgentsRequest { flags: usage::RANGES, by: usage::BY_KIND, ranges: vec![(1_800_000_000, 1_800_086_400)], ..Default::default() };
//! let mut b = Vec::new();
//! usage::encode(&mut b, &r);
//! assert_eq!(usage::decode(&b[5..]).unwrap(), r);
//! ```
use crate::codec::{Corrupt, Put as _, Reader};

/// `g` flag: answer `ranges` for the [`AgentsRequest::ranges`] given.
pub const RANGES: u8 = 4;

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

/// A `g` request: what every form of it carries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentsRequest {
    /// per-day rows (`days`) from the daemon's local day of this time on
    /// (0: none)
    pub since: i64,
    /// `AGENTS_*` flags, and [`RANGES`]
    pub flags: u8,
    /// with `AGENTS_PERIODS`: a period of the last that many days too (0: none)
    pub days: u16,
    /// with [`RANGES`]: [`BY_KIND`] or [`BY_KEY`]
    pub by: u8,
    /// with [`RANGES`]: `[from, to)` UTC instants, at most [`MAX_RANGES`]
    pub ranges: Vec<(i64, i64)>,
}

/// The `g` frame of `r` (without [`RANGES`]: the older form, `days` only
/// when not 0).
pub fn encode(b: &mut Vec<u8>, r: &AgentsRequest) {
    let at = crate::begin(b, crate::req::AGENTS);
    b.i64le(r.since);
    b.push(r.flags);
    if r.flags & RANGES != 0 {
        b.u16le(r.days);
        b.push(r.by);
        let n = r.ranges.len().min(MAX_RANGES);
        b.u16le(n as u16);
        for &(from, to) in &r.ranges[..n] {
            b.i64le(from);
            b.i64le(to);
        }
    } else if r.days > 0 {
        b.u16le(r.days);
    }
    crate::end(b, at);
}

/// A `g` payload (after the type byte). Missing trailing fields of the
/// older forms are 0; with [`RANGES`], a payload cut short, more than
/// [`MAX_RANGES`] ranges, a range whose end is before its start or ranges
/// longer than [`MAX_SPAN`] together is Corrupt.
pub fn decode(payload: &[u8]) -> Result<AgentsRequest, Corrupt> {
    let mut r = Reader::new(payload);
    let mut q = AgentsRequest { since: r.i64le().unwrap_or(0), flags: r.byte().unwrap_or(0), ..Default::default() };
    if q.flags & RANGES == 0 {
        q.days = r.u16le().unwrap_or(0);
        return Ok(q);
    }
    q.days = r.u16le()?;
    q.by = r.byte()?;
    let n = r.u16le()? as usize;
    if n > MAX_RANGES || r.rest() < n * 16 {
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
    fn older_forms_and_ranges_round_trip() {
        let mut b = Vec::new();
        crate::encode_agents_days(&mut b, 7, crate::AGENTS_PERIODS, 90);
        assert_eq!(decode(&b[5..]).unwrap(), AgentsRequest { since: 7, flags: crate::AGENTS_PERIODS, days: 90, ..Default::default() });
        assert_eq!(decode(&[]).unwrap(), AgentsRequest::default(), "an empty payload: the defaults");
        let r = AgentsRequest { since: 0, flags: RANGES | crate::AGENTS_NO_DETAILS, days: 0, by: BY_KEY, ranges: vec![(0, 900), (900, 1800)] };
        b.clear();
        encode(&mut b, &r);
        assert_eq!(decode(&b[5..]).unwrap(), r);
        // cut short, backwards, too many
        assert!(decode(&b[5..b.len() - 1]).is_err());
        let mut bad = r.clone();
        bad.ranges = vec![(10, 5)];
        b.clear();
        encode(&mut b, &bad);
        assert!(decode(&b[5..]).is_err());
        let mut p = vec![0u8; 8];
        p.push(RANGES);
        p.extend_from_slice(&[0, 0, BY_KIND]);
        p.extend_from_slice(&((MAX_RANGES + 1) as u16).to_le_bytes());
        assert!(decode(&p).is_err());
        // the same long range many times: more than MAX_SPAN together
        let mut many = r.clone();
        many.ranges = vec![(0, 400 * 86400); 100];
        b.clear();
        encode(&mut b, &many);
        assert!(decode(&b[5..]).is_err());
        many.ranges.truncate(20);
        b.clear();
        encode(&mut b, &many);
        assert!(decode(&b[5..]).is_ok());
    }

    /// A daemon that does not know [`RANGES`] reads since, flags and days
    /// as before (days 0 here) and ignores the rest.
    #[test]
    fn older_daemons_read_the_head() {
        let r = AgentsRequest { since: 5, flags: RANGES, days: 0, by: BY_KIND, ranges: vec![(1, 2)] };
        let mut b = Vec::new();
        encode(&mut b, &r);
        let mut rd = Reader::new(&b[5..]);
        assert_eq!((rd.i64le().unwrap(), rd.byte().unwrap(), rd.u16le().unwrap()), (5, RANGES, 0));
    }
}
