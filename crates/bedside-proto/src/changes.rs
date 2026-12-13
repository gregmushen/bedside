//! What changed since a client's last sync (`y` → `Y`; docs/PROTOCOL.md,
//! "Changes"): a client that reconnects after hours asks once, then
//! fetches only the history buckets, agent usage and finished jobs that
//! are new or changed, instead of everything the daemon keeps.
//!
//! The request carries a [`Cursor`]: the one the last answer handed out,
//! or [`Cursor::NONE`] the first time. The cursor is opaque: a client keeps
//! it as it came (per daemon) and sends it back unchanged. The answer `Y`
//! is text, `key=value` lines ([`write()`], [`parse()`]); unknown keys are
//! ignored, so later versions may add some:
//!
//! | key | example | meaning |
//! |-----|---------|---------|
//! | `t` | `1800000000` | the daemon's time |
//! | `cursor` | 80 hex digits | the cursor to send next time |
//! | `full` | `0` | `1`: the cursor was not this daemon's (none, another daemon's, or from before its change journal was lost): every `from` is the oldest time kept |
//! | `history.from` | `1799971200` | history at or after this time may have changed since the cursor; empty: nothing kept |
//! | `history.oldest.<tier>` | `history.oldest.raw=1797379200` | the first time tier `raw`, `1m` or `15m` keeps; empty: none |
//! | `agents.from`, `agents.oldest` | | the same for coding-agent usage; absent when the daemon does not track agents |
//! | `jobs.from`, `jobs.oldest` | | the same for finished jobs (their `end`); absent when it does not track jobs |
//!
//! ```
//! use bedside_proto::changes::{self, Changes, Cursor};
//!
//! let mut frame = Vec::new();
//! changes::encode_request(&mut frame, &Cursor::NONE);
//! assert_eq!(changes::decode_request(&frame[5..]).unwrap(), Cursor::NONE);
//!
//! let mut c = Changes::default();
//! c.t = 1_800_000_000;
//! c.history_from = Some(1_799_971_200);
//! c.history_oldest = [Some(1_797_379_200), Some(1_740_000_000), None];
//! let mut text = String::new();
//! changes::write(&mut text, &c);
//! assert_eq!(changes::parse(text.as_bytes()), c);
//! // a history query of the 1m tier starts here
//! assert_eq!(c.history_start(1), Some(1_799_971_200));
//! ```

use crate::codec::{Corrupt, Reader};
use crate::{begin, end, req};
use std::fmt::{self, Write as _};

/// The history tiers, in the order of [`Changes::history_oldest`].
pub const TIERS: [&str; 3] = ["raw", "1m", "15m"];

/// Bytes in a cursor (the `y` payload).
pub const CURSOR_LEN: usize = 40;

/// Where a client's last sync left off, as the daemon handed it out.
/// Opaque: keep it per daemon as it came and send it back unchanged. To
/// store it, keep its text ([`Display`](fmt::Display) or
/// [`Cursor::to_hex`]: 80 lowercase hex digits, read back with
/// [`str::parse`] or [`Cursor::from_hex`]) or its bytes
/// ([`Cursor::as_bytes`], [`Cursor::from_bytes`]).
///
/// ```
/// use bedside_proto::changes::Cursor;
///
/// let c = Cursor::from_bytes([7; 40]);
/// let text = c.to_string();
/// assert_eq!(text.len(), 80);
/// assert_eq!(text.parse::<Cursor>().unwrap(), c);
/// assert_eq!(Cursor::from_bytes(*c.as_bytes()), c);
/// assert!("not a cursor".parse::<Cursor>().is_err());
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cursor([u8; CURSOR_LEN]);

impl Default for Cursor {
    fn default() -> Self {
        Cursor::NONE
    }
}

impl Cursor {
    /// No cursor: the first sync (every `from` is the oldest time kept).
    pub const NONE: Cursor = Cursor([0; CURSOR_LEN]);

    /// The cursor of these bytes, as [`Cursor::as_bytes`] gave them (or
    /// as a daemon reads them from a `y` frame).
    pub const fn from_bytes(bytes: [u8; CURSOR_LEN]) -> Cursor {
        Cursor(bytes)
    }

    /// Its bytes, as the `y` frame carries them.
    pub const fn as_bytes(&self) -> &[u8; CURSOR_LEN] {
        &self.0
    }

    /// Whether this is [`Cursor::NONE`].
    pub fn is_none(&self) -> bool {
        *self == Cursor::NONE
    }

    /// Lowercase hex, 80 digits (what [`Display`](fmt::Display) writes).
    pub fn to_hex(&self) -> String {
        self.to_string()
    }

    /// From [`Cursor::to_hex`]'s text (surrounding white space ignored);
    /// None unless it is 80 hex digits. [`str::parse`] does the same with
    /// an error.
    pub fn from_hex(s: &str) -> Option<Cursor> {
        let s = s.trim().as_bytes();
        if s.len() != 2 * CURSOR_LEN {
            return None;
        }
        let mut c = [0u8; CURSOR_LEN];
        for (i, pair) in s.chunks(2).enumerate() {
            let pair = std::str::from_utf8(pair).ok()?;
            c[i] = u8::from_str_radix(pair, 16).ok()?;
        }
        Some(Cursor(c))
    }
}

impl fmt::Display for Cursor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self.0 {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Cursor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Cursor({self})")
    }
}

impl std::str::FromStr for Cursor {
    type Err = InvalidCursor;

    fn from_str(s: &str) -> Result<Cursor, InvalidCursor> {
        Cursor::from_hex(s).ok_or(InvalidCursor)
    }
}

/// Text that is not a [`Cursor`] (not 80 hex digits), from [`str::parse`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidCursor;

impl fmt::Display for InvalidCursor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a change cursor (80 hex digits)")
    }
}

impl std::error::Error for InvalidCursor {}

/// The `y` frame: the cursor (40 bytes).
pub fn encode_request(b: &mut Vec<u8>, c: &Cursor) {
    let at = begin(b, req::CHANGES);
    b.extend_from_slice(&c.0);
    end(b, at);
}

/// Read a `y` payload: Corrupt unless it is exactly the 40 cursor bytes.
pub fn decode_request(payload: &[u8]) -> Result<Cursor, Corrupt> {
    let mut r = Reader::new(payload);
    let c: [u8; CURSOR_LEN] = r.take(CURSOR_LEN)?.try_into().map_err(|_| Corrupt)?;
    if r.rest() != 0 {
        return Err(Corrupt);
    }
    Ok(Cursor(c))
}

/// One store's part of the answer: coding-agent usage or finished jobs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Span {
    /// what the store holds at or after this time (Unix seconds) may have
    /// changed since the cursor; None: it holds nothing
    pub from: Option<i64>,
    /// the first time it keeps; None: nothing
    pub oldest: Option<i64>,
}

impl Span {
    /// A span from its two times.
    pub fn new(from: Option<i64>, oldest: Option<i64>) -> Span {
        Span { from, oldest }
    }

    /// Where to start fetching: `from`, or `oldest` when that is later
    /// (nothing before it is kept). None: nothing to fetch.
    pub fn start(&self) -> Option<i64> {
        Some(self.from?.max(self.oldest.unwrap_or(i64::MIN)))
    }
}

/// The `Y` answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Changes {
    /// the daemon's time, Unix seconds
    pub t: i64,
    /// the cursor to send next time
    pub cursor: Cursor,
    /// the cursor sent was not this daemon's (or none): `from` is the
    /// oldest time kept everywhere, and a client replaces all it holds of
    /// this daemon
    pub full: bool,
    /// history at or after this time may have changed; None: none kept
    pub history_from: Option<i64>,
    /// the first time each tier keeps ([`TIERS`] order)
    pub history_oldest: [Option<i64>; 3],
    /// coding-agent usage; None: the daemon does not track agents
    pub agents: Option<Span>,
    /// finished jobs, by their end; None: the daemon does not track jobs
    pub jobs: Option<Span>,
}

impl Changes {
    /// Where a history query of tier `i` ([`TIERS`]) starts: `history_from`,
    /// or the tier's oldest time when that is later. None: nothing to fetch.
    pub fn history_start(&self, i: usize) -> Option<i64> {
        let oldest = self.history_oldest.get(i).copied().flatten();
        Some(self.history_from?.max(oldest.unwrap_or(i64::MIN)))
    }
}

fn opt(v: Option<i64>) -> String {
    v.map(|v| v.to_string()).unwrap_or_default()
}

/// The `Y` text of `c`.
pub fn write(out: &mut String, c: &Changes) {
    let _ = writeln!(out, "t={}\ncursor={}\nfull={}", c.t, c.cursor.to_hex(), u8::from(c.full));
    let _ = writeln!(out, "history.from={}", opt(c.history_from));
    for (name, o) in TIERS.iter().zip(c.history_oldest) {
        let _ = writeln!(out, "history.oldest.{name}={}", opt(o));
    }
    for (name, s) in [("agents", c.agents), ("jobs", c.jobs)] {
        if let Some(s) = s {
            let _ = writeln!(out, "{name}.from={}\n{name}.oldest={}", opt(s.from), opt(s.oldest));
        }
    }
}

/// Read a `Y` answer; unknown keys and lines that do not parse are
/// skipped.
pub fn parse(text: &[u8]) -> Changes {
    let mut c = Changes::default();
    let num = |v: &str| v.parse::<i64>().ok();
    for line in String::from_utf8_lossy(text).lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        match k {
            "t" => c.t = num(v).unwrap_or(0),
            "cursor" => c.cursor = Cursor::from_hex(v).unwrap_or(Cursor::NONE),
            "full" => c.full = v == "1",
            "history.from" => c.history_from = num(v),
            "agents.from" => c.agents.get_or_insert_with(Span::default).from = num(v),
            "agents.oldest" => c.agents.get_or_insert_with(Span::default).oldest = num(v),
            "jobs.from" => c.jobs.get_or_insert_with(Span::default).from = num(v),
            "jobs.oldest" => c.jobs.get_or_insert_with(Span::default).oldest = num(v),
            _ => {
                if let Some(tier) = k.strip_prefix("history.oldest.")
                    && let Some(i) = TIERS.iter().position(|t| *t == tier)
                {
                    c.history_oldest[i] = num(v);
                }
            }
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_exactly_a_cursor() {
        let mut c = Cursor::NONE;
        c.0[0] = 7;
        c.0[39] = 0xfe;
        let mut b = Vec::new();
        encode_request(&mut b, &c);
        assert_eq!(b.len(), 5 + CURSOR_LEN);
        assert_eq!(b[4], b'y');
        assert_eq!(decode_request(&b[5..]).unwrap(), c);
        assert!(decode_request(&b[5..44]).is_err());
        assert!(decode_request(&[&b[5..], &[0][..]].concat()).is_err());
        assert!(decode_request(&[]).is_err());
    }

    #[test]
    fn cursors_round_trip_as_hex() {
        let mut c = Cursor::NONE;
        for (i, b) in c.0.iter_mut().enumerate() {
            *b = (i * 37) as u8;
        }
        assert_eq!(Cursor::from_hex(&c.to_hex()), Some(c));
        assert_eq!(c.to_hex().len(), 80);
        assert_eq!(Cursor::from_hex(&c.to_hex()[1..]), None);
        assert_eq!(Cursor::from_hex(&"zz".repeat(40)), None);
        assert!(Cursor::NONE.is_none() && !c.is_none());
    }

    #[test]
    fn answers_round_trip_and_unknown_keys_are_skipped() {
        let mut c = Changes { t: 5, full: true, history_from: Some(100), history_oldest: [Some(100), Some(50), Some(10)], ..Changes::default() };
        c.cursor.0[3] = 9;
        c.agents = Some(Span::new(Some(200), Some(20)));
        c.jobs = Some(Span::new(None, None));
        let mut s = String::new();
        write(&mut s, &c);
        assert_eq!(parse(s.as_bytes()), c);
        s.push_str("later.key=1\nnot a line\nhistory.oldest.5m=3\n");
        assert_eq!(parse(s.as_bytes()), c);
        // a daemon without agents or jobs sends no lines for them
        let bare = Changes { t: 1, ..Changes::default() };
        let mut s = String::new();
        write(&mut s, &bare);
        assert!(!s.contains("agents") && !s.contains("jobs"), "{s}");
        assert_eq!(parse(s.as_bytes()), bare);
    }

    #[test]
    fn starts_are_from_but_never_before_the_oldest() {
        let c = Changes { history_from: Some(100), history_oldest: [Some(150), Some(50), None], ..Changes::default() };
        assert_eq!(c.history_start(0), Some(150));
        assert_eq!(c.history_start(1), Some(100));
        assert_eq!(c.history_start(2), Some(100));
        assert_eq!(c.history_start(9), Some(100));
        assert_eq!(Changes::default().history_start(0), None);
        assert_eq!(Span::new(Some(5), Some(9)).start(), Some(9));
        assert_eq!(Span::new(None, Some(9)).start(), None);
    }
}
