//! The TUI starts near instantly: in a pseudo-terminal, against a daemon on
//! a scratch socket that is already sampling, its first frame with data
//! (numbers, not "connecting…" or "loading…") comes within a second, even
//! with a `[hosts]` entry that cannot be reached (a blackhole address) and
//! a history that the daemon has to read for the graphs.
//!
//! Unix only (a pty); needs the TUI and `[hosts]` (the `tui` and `net`
//! features).
#![cfg(all(unix, feature = "tui", feature = "net"))]
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The binary under test; BEDSIDE_BIN overrides it.
fn bin() -> String {
    std::env::var("BEDSIDE_BIN").unwrap_or_else(|_| env!("CARGO_BIN_EXE_bedside").to_string())
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A child killed when dropped (also when an assertion fails).
struct Kill(Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// How long the first data frame may take: generous for a loaded CI
/// runner and a debug build; on a desktop it takes some 20-50 ms.
const FIRST_DATA: Duration = Duration::from_secs(1);

fn config(dir: &Path) {
    let key = dir.join("key");
    std::fs::write(&key, "blackhole-token\n").unwrap();
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
    // 10.255.255.1 drops packets: a connection there hangs until it times out
    std::fs::write(
        dir.join("config.toml"),
        format!(
            "interval = 1\n[hosts]\nblackhole = {{ addr = \"10.255.255.1:7777\", token = \"file:{}\" }}\nlate = {{ addr = \"10.255.255.2:7777\", token = \"file:{}\", encrypt = \"required\" }}\n",
            key.display(),
            key.display()
        ),
    )
    .unwrap();
}

fn start_daemon(dir: &Path, sock: &Path) -> Kill {
    let log = std::fs::File::create(dir.join("daemon.log")).unwrap();
    let child = Command::new(bin())
        .args(["daemon", "--interval", "1"])
        .args(["--config", dir.join("config.toml").to_str().unwrap(), "--data", dir.join("data").to_str().unwrap()])
        .args(["--socket", sock.to_str().unwrap()])
        .env("XDG_CONFIG_HOME", dir.join("xdg"))
        .stdin(Stdio::null())
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .unwrap();
    Kill(child)
}

/// A pty of 160x50: (master, slave).
fn pty() -> (OwnedFd, OwnedFd) {
    let (mut m, mut s) = (-1, -1);
    let ws = libc::winsize { ws_row: 50, ws_col: 160, ws_xpixel: 0, ws_ypixel: 0 };
    // SAFETY: valid out pointers and winsize; null name and termios.
    let r = unsafe { libc::openpty(&mut m, &mut s, std::ptr::null_mut(), std::ptr::null_mut(), &ws as *const _ as *mut _) };
    assert_eq!(r, 0, "openpty: {}", std::io::Error::last_os_error());
    // SAFETY: openpty returned two fresh descriptors we own.
    unsafe { (OwnedFd::from_raw_fd(m), OwnedFd::from_raw_fd(s)) }
}

/// Start the TUI in a pty; return how long until its output first holds a
/// number with a percent sign (the CPU box's figures: drawn only from data)
/// and the output so far.
fn first_data(dir: &Path, sock: &Path) -> (Option<Duration>, String) {
    let (master, slave) = pty();
    let io = |fd: &OwnedFd| Stdio::from(fd.try_clone().unwrap());
    let t0 = Instant::now();
    let tui = Kill(
        Command::new(bin())
            .args(["--config", dir.join("config.toml").to_str().unwrap(), "--data", dir.join("data").to_str().unwrap()])
            .args(["--socket", sock.to_str().unwrap(), "--no-mouse"])
            .env("XDG_CONFIG_HOME", dir.join("xdg"))
            .env("TERM", "xterm-256color")
            .stdin(io(&slave))
            .stdout(io(&slave))
            .stderr(io(&slave))
            .spawn()
            .unwrap(),
    );
    drop(slave);
    let mut f = std::fs::File::from(master);
    let mut out = Vec::new();
    let mut buf = [0u8; 65536];
    let until = t0 + Duration::from_secs(10);
    let mut found = None;
    while Instant::now() < until {
        let mut pfd = libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: one valid pollfd.
        if unsafe { libc::poll(&mut pfd, 1, 50) } <= 0 {
            continue;
        }
        let n = match f.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        out.extend_from_slice(&buf[..n]);
        if out.windows(2).any(|w| w[0].is_ascii_digit() && w[1] == b'%') {
            found = Some(t0.elapsed());
            break;
        }
    }
    drop(tui);
    (found, String::from_utf8_lossy(&out).into_owned())
}

#[test]
fn first_data_frame_is_near_instant() {
    let d = std::env::temp_dir().join(format!("bedside-it-tuistart-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let scratch = Scratch(d);
    let dir = scratch.0.as_path();
    config(dir);
    let sock = dir.join("sock");
    let _daemon = start_daemon(dir, &sock);
    let until = Instant::now() + Duration::from_secs(20);
    while std::os::unix::net::UnixStream::connect(&sock).is_err() {
        assert!(Instant::now() < until, "the daemon did not start: {}", std::fs::read_to_string(dir.join("daemon.log")).unwrap_or_default());
        std::thread::sleep(Duration::from_millis(50));
    }
    // a sample or two (and some history) to show
    std::thread::sleep(Duration::from_millis(2500));
    // the best of three: one slow start on a busy runner is not the TUI's
    let mut times = Vec::new();
    for _ in 0..3 {
        let (t, out) = first_data(dir, &sock);
        let t = t.unwrap_or_else(|| panic!("no data frame in 10 s; the TUI printed:\n{out}"));
        times.push(t);
        eprintln!("first data frame after {t:?}");
        if t < FIRST_DATA {
            return;
        }
    }
    panic!("the first data frame took {times:?} (want under {FIRST_DATA:?})");
}
