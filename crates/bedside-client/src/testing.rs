//! A fake daemon for testing code that uses this crate, without a bedside
//! daemon (feature `testing`): a [`Client`] connected to a [`FakeDaemon`]
//! that the test drives frame by frame.
//!
//! The two ends are a socket pair (on Windows a loopback TCP pair) in this
//! process. What the fake daemon sends waits in the socket until the
//! client reads it, so a test can send the answers first and then make
//! the calls, as long as they fit in the socket's buffer (some hundreds of
//! KiB); for more, send from another thread, or answer as requests come
//! with [`FakeDaemon::serve`].
//!
//! ```
//! use bedside_client::testing::FakeDaemon;
//!
//! let (client, mut daemon) = FakeDaemon::pair().unwrap();
//! daemon.info("host=box\nproto=4\ninterval=1\ngpu.g0=RTX\ngpu_series.g0=nvidia,g0.u,g0.mem,g0.memt,,\n").unwrap();
//! daemon.directory(&[("cpu", 10), ("g0.u", 1), ("g0.mem", 1), ("g0.memt", 1)]).unwrap();
//! daemon.sample(1_800_000_000, &[Some(12.5), Some(80.0), Some(2048.0), Some(24576.0)]).unwrap();
//!
//! let mut client = client;
//! let info = client.info().unwrap();
//! let mut live = client.subscribe().unwrap();
//! let s = live.next().unwrap();
//! assert_eq!(s.cpu(), Some(12.5));
//! assert_eq!(s.gpus(&info)[0].1.mem_total, Some(24576.0));
//! // the requests the client sent, in order
//! assert_eq!(daemon.request().unwrap().0, bedside_client::proto::req::INFO);
//! assert_eq!(daemon.request().unwrap().0, bedside_client::proto::req::SUBSCRIBE);
//! ```
use crate::Client;
use crate::conn::{Conn, Fill};
use crate::transport::Stream;
use bedside_proto::codec::Put;
use bedside_proto::{self as proto, QueryResult, resp};
use std::io;
use std::time::Duration;

/// The daemon end of a test connection ([`FakeDaemon::pair`]).
pub struct FakeDaemon {
    conn: Conn,
    /// the scales of the last directory sent, for [`FakeDaemon::sample`]
    scales: Vec<u32>,
    generation: u32,
}

impl FakeDaemon {
    /// A client and the fake daemon it is connected to. The client has
    /// the default timeout ([`crate::DEFAULT_TIMEOUT`]).
    pub fn pair() -> io::Result<(Client, FakeDaemon)> {
        #[cfg(unix)]
        let (a, b) = {
            let (a, b) = crate::transport::LocalStream::pair()?;
            (Stream::Local(a), Stream::Local(b))
        };
        #[cfg(windows)]
        let (a, b) = {
            let (a, b) = crate::transport::tcp_pair()?;
            (Stream::Tcp(a), Stream::Tcp(b))
        };
        Ok((Client::from_conn(Conn::new(b)), FakeDaemon { conn: Conn::new(a), scales: Vec::new(), generation: 0 }))
    }

    /// Send one frame of type `ty` with `payload`.
    pub fn frame(&mut self, ty: u8, payload: &[u8]) -> io::Result<()> {
        let mut b = Vec::with_capacity(payload.len() + 5);
        let at = proto::begin(&mut b, ty);
        b.extend_from_slice(payload);
        proto::end(&mut b, at);
        self.raw(&b)
    }

    /// Send bytes as they are (whole frames, or a part of one).
    pub fn raw(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.conn.send(bytes)
    }

    /// Send an info answer (`I`): `key=value` lines.
    pub fn info(&mut self, text: &str) -> io::Result<()> {
        self.frame(resp::INFO, text.as_bytes())
    }

    /// Send a directory (`D`): the series of the samples that follow, with
    /// their scales. Each directory gets the next generation number.
    pub fn directory(&mut self, series: &[(&str, u32)]) -> io::Result<()> {
        self.generation = self.generation.wrapping_add(1);
        let mut b = Vec::new();
        b.u32le(self.generation);
        b.u16le(series.len() as u16);
        for (n, sc) in series {
            proto::str16(&mut b, n);
            b.u32le(*sc);
        }
        self.scales = series.iter().map(|(_, s)| *s).collect();
        self.frame(resp::DIRECTORY, &b)
    }

    /// Send a live sample (`L`) taken at `t` (Unix seconds) of stored
    /// integers ([`proto::NONE`] for a missing value), in the order of the
    /// directory.
    pub fn live(&mut self, t: i64, values: &[i32]) -> io::Result<()> {
        self.live_ms(t.saturating_mul(1000), values)
    }

    /// [`FakeDaemon::live`] at `ms` Unix milliseconds.
    pub fn live_ms(&mut self, ms: i64, values: &[i32]) -> io::Result<()> {
        let mut b = Vec::with_capacity(10 + 4 * values.len());
        b.i64le(ms);
        b.u16le(values.len() as u16);
        for v in values {
            b.i32le(*v);
        }
        self.frame(resp::LIVE, &b)
    }

    /// Send a live sample of real values (None: missing), scaled by the
    /// last directory sent.
    pub fn sample(&mut self, t: i64, values: &[Option<f64>]) -> io::Result<()> {
        let v: Vec<i32> = values
            .iter()
            .enumerate()
            .map(|(i, v)| v.map_or(proto::NONE, |v| proto::clamp32((v * self.scales.get(i).copied().unwrap_or(1).max(1) as f64).round() as i64)))
            .collect();
        self.live(t, &v)
    }

    /// Send a history answer (`C`) for `res` ([`QueryResult::new`] and its
    /// `aggs` to fill in).
    pub fn history(&mut self, res: &QueryResult) -> io::Result<()> {
        let mut b = Vec::new();
        proto::encode_history(&mut b, res, None).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "history answer over the frame limit"))?;
        self.raw(&b)
    }

    /// Send an events frame (`H`) of `events`, seen at `t_ms` (Unix
    /// milliseconds), as a daemon puts them between the samples of a
    /// subscription with events ([`Client::subscribe_events`]). An empty
    /// list sends the header alone.
    ///
    /// ```
    /// use bedside_client::testing::FakeDaemon;
    /// use bedside_client::{EventKind, Job};
    ///
    /// let (client, mut daemon) = FakeDaemon::pair().unwrap();
    /// daemon.directory(&[("cpu", 10)]).unwrap();
    /// let mut job = Job::default();
    /// job.lease = "L7".into();
    /// daemon.events(1_800_000_000_250, &[EventKind::JobStarted(job), EventKind::Resync { dropped: 2 }]).unwrap();
    ///
    /// let mut live = client.subscribe_events().unwrap();
    /// let e = live.next_event(None).unwrap();
    /// assert!(matches!(&e.kind, EventKind::JobStarted(j) if j.lease == "L7"));
    /// assert_eq!(e.t_ms, 1_800_000_000_250);
    /// assert_eq!(live.next_event(None).unwrap().kind, EventKind::Resync { dropped: 2 });
    /// ```
    pub fn events(&mut self, t_ms: i64, events: &[proto::events::EventKind]) -> io::Result<()> {
        let mut text = String::new();
        proto::events::write_header(&mut text, t_ms);
        for e in events {
            proto::events::write_line(&mut text, e);
        }
        self.frame(resp::EVENTS, text.as_bytes())
    }

    /// Send a changes answer (`Y`) of `c`, as for a `y` request
    /// ([`Client::changes`]). A test of a malformed answer sends its own
    /// text with [`FakeDaemon::frame`] (type [`resp::CHANGES`]).
    ///
    /// ```
    /// use bedside_client::testing::FakeDaemon;
    /// use bedside_client::{Changes, Cursor};
    ///
    /// let (mut client, mut daemon) = FakeDaemon::pair().unwrap();
    /// let mut ch = Changes::default();
    /// ch.t = 1_800_000_000;
    /// ch.full = true;
    /// ch.history_from = Some(1_799_000_000);
    /// daemon.changes(&ch).unwrap();
    ///
    /// let got = client.changes(&Cursor::NONE).unwrap();
    /// assert!(got.full && got.history_start(0) == Some(1_799_000_000));
    /// assert_eq!(daemon.request().unwrap().0, bedside_client::proto::req::CHANGES);
    /// ```
    pub fn changes(&mut self, c: &proto::changes::Changes) -> io::Result<()> {
        let mut text = String::new();
        proto::changes::write(&mut text, c);
        self.frame(resp::CHANGES, text.as_bytes())
    }

    /// Send an error answer (`E`): one of [`proto::err`], or any name.
    pub fn error(&mut self, name: &str) -> io::Result<()> {
        self.frame(resp::ERR, name.as_bytes())
    }

    /// The next request the client sent (type, payload), waiting up to
    /// [`crate::DEFAULT_TIMEOUT`]. `UnexpectedEof` when the client is gone,
    /// `TimedOut` when it sent nothing.
    pub fn request(&mut self) -> io::Result<(u8, Vec<u8>)> {
        self.request_timeout(Some(crate::DEFAULT_TIMEOUT))
    }

    /// [`FakeDaemon::request`], waiting up to `timeout` (None: no limit).
    pub fn request_timeout(&mut self, timeout: Option<Duration>) -> io::Result<(u8, Vec<u8>)> {
        loop {
            if let Some(f) = self.conn.poll_frame().map_err(io::Error::from)? {
                return Ok(f);
            }
            match self.conn.fill(timeout).map_err(io::Error::from)? {
                Fill::Ready => {}
                Fill::Eof => return Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
                Fill::WouldBlock => return Err(io::Error::from(io::ErrorKind::TimedOut)),
            }
        }
    }

    /// Answer requests in a thread of its own until the client is gone:
    /// `answer` gets each request (type, payload) and this daemon, to send
    /// what it likes (nothing, one answer, samples as well). The thread
    /// returns the daemon when the client has closed the connection, or
    /// the first error.
    pub fn serve<F>(mut self, mut answer: F) -> std::thread::JoinHandle<io::Result<FakeDaemon>>
    where
        F: FnMut(u8, &[u8], &mut FakeDaemon) -> io::Result<()> + Send + 'static,
    {
        std::thread::spawn(move || {
            loop {
                match self.request_timeout(None) {
                    Ok((ty, p)) => answer(ty, &p, &mut self)?,
                    Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(self),
                    Err(e) => return Err(e),
                }
            }
        })
    }

    /// Close the connection's sending half: the client reads the end of
    /// the stream ([`crate::ConnError::Closed`]) after what was sent.
    pub fn close(&mut self) -> io::Result<()> {
        self.conn.stream().shutdown_write()
    }
}

impl std::fmt::Debug for FakeDaemon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeDaemon").field("generation", &self.generation).finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConnError;
    use proto::req;

    #[test]
    fn serve_answers_requests() {
        let (mut c, d) = FakeDaemon::pair().unwrap();
        let h = d.serve(|ty, _, d| match ty {
            req::INFO => d.info("host=served\n"),
            req::QUERY => {
                let mut r = QueryResult::new(&["cpu"], 0, 60, 30, "raw");
                r.series[0].scale = 10;
                r.series[0].aggs[0].add_raw(125);
                d.history(&r)
            }
            _ => d.error(proto::err::UNKNOWN_REQUEST),
        });
        assert_eq!(c.info().unwrap().host(), Some("served"));
        assert_eq!(c.history(0, 60, 30, &["cpu"]).unwrap().find("cpu").unwrap().avg(0), Some(12.5));
        assert!(matches!(c.listening(), Err(ConnError::Server(crate::ServerError::UnknownRequest))));
        drop(c);
        h.join().unwrap().unwrap();
    }

    /// events and changes answers, and a daemon without them
    #[test]
    fn events_and_changes() {
        use proto::changes::{Changes, Cursor, Span};
        use proto::events::EventKind;
        let (c, mut d) = FakeDaemon::pair().unwrap();
        d.info("proto=4\ncaps=changes,events\n").unwrap();
        d.directory(&[("cpu", 10)]).unwrap();
        d.events(5_000, &[]).unwrap();
        d.events(6_000, &[EventKind::Resync { dropped: 1 }]).unwrap();
        d.sample(7, &[Some(1.5)]).unwrap();
        let mut ch = Changes::default();
        ch.t = 9;
        ch.cursor = Cursor::from_bytes([3; proto::changes::CURSOR_LEN]);
        ch.agents = Some(Span::new(Some(4), Some(2)));
        let mut c = c;
        assert!(c.info().unwrap().serves_events());
        let mut s = c.subscribe_events().unwrap();
        let e = s.next_event(None).unwrap();
        assert_eq!((e.t_ms, e.kind), (6_000, EventKind::Resync { dropped: 1 }));
        assert_eq!(s.next().unwrap().cpu(), Some(1.5));
        // (sent once the samples before it are taken: `next` skips other
        // frames)
        d.changes(&ch).unwrap();
        assert_eq!(s.changes(&Cursor::NONE).unwrap(), ch);
        assert_eq!(d.request().unwrap().0, req::INFO);
        assert_eq!(d.request().unwrap(), (req::SUBSCRIBE, vec![proto::SUBSCRIBE_EVENTS]));
        assert_eq!(d.request().unwrap(), (req::CHANGES, vec![0; proto::changes::CURSOR_LEN]));
        // a malformed answer, and a daemon from before `y`
        d.frame(resp::CHANGES, b"t=9\n").unwrap();
        assert!(matches!(s.changes(&Cursor::NONE), Err(ConnError::Corrupt { what: "changes answer" })));
        d.error(proto::err::CORRUPT).unwrap();
        assert!(matches!(s.changes(&Cursor::NONE), Err(ConnError::Server(crate::ServerError::Corrupt))));
    }

    #[test]
    fn close_is_closed() {
        let (mut c, mut d) = FakeDaemon::pair().unwrap();
        d.close().unwrap();
        let e = c.info().unwrap_err();
        assert!(matches!(e, ConnError::Closed), "{e:?}");
    }
}
