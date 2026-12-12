//! End to end: who gets process command lines, the environment variables a
//! listening request names, and coding-agent details (`[api] proc_args`,
//! `proc_env`, `agent_details`), from scratch daemons (their own config,
//! data directory, socket, tokens and home directory: nothing of this
//! user's is read). By default ("auto") local clients and TCP clients that
//! authenticated over an encrypted session get them; a plain token
//! handshake or auth = "off" gets the safe view.
//!
//! Needs the TCP API (the `net` feature); the encrypted cases need
//! `encrypt`.
#![cfg(feature = "net")]
use bedside_client::auth::{Encrypt, TokenSpec};
use bedside_client::{Addr, AgentsRequest, Client, EnvStatus, ListeningRequest, SortKey, proto};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The binary under test; BEDSIDE_BIN overrides it.
fn bin() -> String {
    std::env::var("BEDSIDE_BIN").unwrap_or_else(|_| env!("CARGO_BIN_EXE_bedside").to_string())
}

/// An environment variable of the daemon a client may ask for.
const VAR: &str = "BEDSIDE_IT_DISCLOSE";
const VAL: &str = "not-for-the-network";

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

/// `bedside ARGS` on the scratch directory `dir`, in its own home.
fn command(dir: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(bin());
    cmd.args(args)
        .args(["--config", dir.join("config.toml").to_str().unwrap(), "--data", dir.join("data").to_str().unwrap()])
        .args(["--socket", dir.join("sock").to_str().unwrap()])
        .env("HOME", dir.join("home"))
        .env("USERPROFILE", dir.join("home"))
        .env("XDG_CONFIG_HOME", dir.join("xdg"))
        .env("XDG_DATA_HOME", dir.join("xdg-data"))
        .env_remove("XDG_RUNTIME_DIR")
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("CODEX_HOME")
        .env_remove("OPENCODE_DB")
        .stdin(Stdio::null());
    cmd
}

/// A daemon with these `[api]` lines on a TCP port, and a token `laptop`
/// in `key` when auth is required.
struct Setup {
    /// the daemon offers no encryption (`encrypt = "off"`, or auth off)
    plain: bool,
    _s: Scratch,
    dir: PathBuf,
    addr: String,
    pid: u32,
    _d: Daemon,
}

fn setup(tag: &str, api: &str) -> Setup {
    let dir = std::env::temp_dir().join(format!("bedside-disclose-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("home")).unwrap();
    let s = Scratch(dir.clone());
    let addr = format!("127.0.0.1:{}", free_port());
    let tokens = dir.join("tokens");
    std::fs::write(
        dir.join("config.toml"),
        format!("jobs = false\n[api]\nlisten = [\"{addr}\"]\ntokens = \"{}\"\n{api}\n", tokens.display().to_string().replace('\\', "/")),
    )
    .unwrap();
    if api.contains("auth = \"required\"") {
        let o = command(&dir, &["token", "add", "laptop"]).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        std::fs::write(dir.join("key"), &o.stdout).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir.join("key"), std::fs::Permissions::from_mode(0o600)).unwrap();
        }
    }
    let log = std::fs::File::create(dir.join("daemon.log")).unwrap();
    let mut cmd = command(&dir, &["daemon", "--interval", "1"]);
    cmd.env(VAR, VAL).stdout(log.try_clone().unwrap()).stderr(log);
    let d = Daemon(cmd.spawn().unwrap());
    let pid = d.0.id();
    let sock = dir.join("sock").to_str().unwrap().to_string();
    let until = Instant::now() + Duration::from_secs(20);
    while Client::open(&sock, None).is_err() || std::net::TcpStream::connect(&addr).is_err() {
        assert!(Instant::now() < until, "no daemon after 20 s: {}", std::fs::read_to_string(dir.join("daemon.log")).unwrap_or_default());
        std::thread::sleep(Duration::from_millis(100));
    }
    let plain = api.contains("encrypt = \"off\"") || !api.contains("auth = \"required\"");
    Setup { plain, _s: s, dir, addr, pid, _d: d }
}

fn is_encrypted_via(via: Via) -> bool {
    #[cfg(feature = "encrypt")]
    if matches!(via, Via::Encrypted) {
        return true;
    }
    let _ = via;
    false
}

/// How a test client connects.
#[derive(Clone, Copy, Debug)]
enum Via {
    Socket,
    Stdio,
    /// TCP, no token (auth = "off")
    Open,
    /// TCP, the token handshake in the clear (`encrypt` off)
    Token,
    /// TCP, the token with bedside-client's default (encrypted where the
    /// daemon offers it and the build can)
    Default,
    /// TCP, the token over an encrypted session
    #[cfg(feature = "encrypt")]
    Encrypted,
}

impl Setup {
    fn client(&self, via: Via) -> Client {
        let tcp: Addr = self.addr.parse().unwrap();
        let token = || TokenSpec::File(self.dir.join("key"));
        match via {
            Via::Socket => Client::open(self.dir.join("sock").to_str().unwrap(), None).unwrap(),
            Via::Stdio => Client::over_command(command(&self.dir, &["connect", "--stdio"])).unwrap(),
            Via::Open => Client::connect(&tcp).unwrap(),
            Via::Token => Client::connect_encrypted(&tcp, Some(&token()), Encrypt::Off).unwrap(),
            Via::Default => Client::connect_with_token(&tcp, Some(&token())).unwrap(),
            #[cfg(feature = "encrypt")]
            Via::Encrypted => Client::connect_encrypted(&tcp, Some(&token()), Encrypt::Required).unwrap(),
        }
    }

    /// What `via` gets: (command line, environment, agent details). The
    /// environment counts as given where Windows says it cannot read one
    /// (it would have been sent).
    fn sees(&self, via: Via) -> (bool, bool, Option<bool>) {
        let mut c = self.client(via);
        let encrypted = c.conn().is_encrypted();
        assert_eq!(encrypted, matches!(via, Via::Default) && cfg!(feature = "encrypt") && !self.plain || is_encrypted_via(via), "{via:?}: encrypted");
        let l = c.listening_with(&ListeningRequest::new().env([VAR])).unwrap();
        let me = l.listeners.iter().find(|r| r.pid == Some(self.pid)).unwrap_or_else(|| panic!("{via:?}: the daemon's listener in {l:?}"));
        let args = me.args.as_ref().is_some_and(|a| a.contains("daemon"));
        let env = match l.env {
            EnvStatus::Sent => {
                let v = me.env.as_ref().expect("env sent");
                assert!(v.iter().any(|(k, v)| k == VAR && v == VAL), "{via:?}: {v:?}");
                true
            }
            // Windows reads no process's environment
            EnvStatus::Unsupported => cfg!(windows),
            EnvStatus::Withheld => false,
            other => panic!("{via:?}: env={other:?}"),
        };
        // the process list: command lines in it or not (this test's own
        // processes have some, so a list with details has one)
        let ps = c.processes(SortKey::Mem, proto::procs::MAX_ROWS).unwrap();
        let p_args = ps.iter().any(|p| p.args.as_ref().is_some_and(|a| !a.is_empty()));
        assert_eq!(p_args, args, "{via:?}: `p` and `t` agree");
        // `"details":true` in the answer to `g` (no sessions in this home)
        let agents = cfg!(feature = "agents").then(|| {
            let g = c.agents(&AgentsRequest::new()).unwrap();
            assert!(g.contains("\"details\":"), "{g}");
            g.contains("\"details\":true")
        });
        (args, env, agents)
    }

    fn expect(&self, via: Via, want: bool) {
        let (args, env, agents) = self.sees(via);
        assert_eq!((args, env, agents.unwrap_or(want)), (want, want, want), "{via:?}: (args, env, agent details)");
    }
}

/// The default ("auto") with auth required and encryption offered: local
/// clients and encrypted ones see everything; a plain token handshake on
/// the same daemon gets the safe view.
#[test]
fn auto_gives_details_to_local_and_encrypted_clients_only() {
    let encrypt = if cfg!(feature = "encrypt") { "encrypt = \"on\"" } else { "" };
    let s = setup("auto", &format!("auth = \"required\"\n{encrypt}"));
    s.expect(Via::Socket, true);
    s.expect(Via::Stdio, true);
    s.expect(Via::Token, false);
    #[cfg(feature = "encrypt")]
    s.expect(Via::Encrypted, true);
}

/// No `encrypt` and no `proc_*` settings anywhere: a new client with a
/// token gets an encrypted session from a new daemon with tokens, and with
/// it the details; one that turns encryption off gets the safe view.
#[test]
fn defaults_end_encrypted_with_details() {
    let s = setup("defaults", "auth = \"required\"");
    s.expect(Via::Default, cfg!(feature = "encrypt"));
    s.expect(Via::Token, false);
    s.expect(Via::Socket, true);
    let log = std::fs::read_to_string(s.dir.join("daemon.log")).unwrap();
    assert!(!log.contains("warning") && !log.contains("encrypt = "), "no warning for the defaults: {log}");
    // a daemon whose encryption is off: the default client goes on plain
    let s = setup("defaultsoff", "auth = \"required\"\nencrypt = \"off\"");
    s.expect(Via::Default, false);
}

/// "auto" with encryption required: every TCP client is encrypted, and
/// sees everything.
#[cfg(feature = "encrypt")]
#[test]
fn auto_with_encryption_required() {
    let s = setup("autoreq", "auth = \"required\"\nencrypt = \"required\"");
    s.expect(Via::Encrypted, true);
}

/// auth = "off": no TCP client is known, so none gets details by default,
/// nor environments even with proc_env = "all".
#[test]
fn auth_off_gets_the_safe_view() {
    let s = setup("off", "auth = \"off\"");
    s.expect(Via::Socket, true);
    s.expect(Via::Open, false);
    // the default encrypt = "on" is inert here: no error, no warning
    let log = std::fs::read_to_string(s.dir.join("daemon.log")).unwrap();
    assert!(!log.contains("encrypt"), "{log}");
    let s = setup("offall", "auth = \"off\"\nproc_args = \"all\"\nproc_env = \"all\"\nagent_details = \"all\"");
    let (args, env, agents) = s.sees(Via::Open);
    assert_eq!((args, env, agents.unwrap_or(true)), (true, false, true), "all: command lines and agent details, never environments");
}

/// The explicit settings keep their meaning: "local" withholds from an
/// encrypted client too, "all" gives a plain one everything, "none"
/// withholds from local clients as well.
#[test]
fn explicit_settings() {
    let encrypt = if cfg!(feature = "encrypt") { "encrypt = \"on\"" } else { "" };
    let s = setup("local", &format!("auth = \"required\"\n{encrypt}\nproc_args = \"local\"\nproc_env = \"local\"\nagent_details = \"local\""));
    s.expect(Via::Socket, true);
    s.expect(Via::Token, false);
    #[cfg(feature = "encrypt")]
    s.expect(Via::Encrypted, false);
    let s = setup("all", "auth = \"required\"\nproc_args = \"all\"\nproc_env = \"all\"\nagent_details = \"all\"");
    s.expect(Via::Token, true);
    let s = setup("none", "auth = \"required\"\nproc_args = \"none\"\nproc_env = \"none\"\nagent_details = \"none\"");
    s.expect(Via::Socket, false);
    // each on its own: command lines yes, environments no
    let s = setup("mixed", "auth = \"required\"\nproc_args = \"all\"\nproc_env = \"none\"");
    let (args, env, agents) = s.sees(Via::Token);
    assert_eq!((args, env, agents.unwrap_or(false)), (true, false, false));
}

/// `command`, run with the binary `b` instead.
fn command_of(b: &str, dir: &Path, args: &[&str]) -> Command {
    let cmd = command(dir, args);
    let mut c = Command::new(b);
    c.args(cmd.get_args()).stdin(Stdio::null());
    // the variables `command` sets, and those it removes
    for (k, v) in cmd.get_envs() {
        match v {
            Some(v) => c.env(k, v),
            None => c.env_remove(k),
        };
    }
    c
}

/// A `[hosts]` entry `box` for `addr` with the scratch key, no `encrypt`.
fn add_host(dir: &Path, addr: &str) {
    let cfg = dir.join("config.toml");
    let mut t = std::fs::read_to_string(&cfg).unwrap();
    t.push_str(&format!("[hosts]\nbox = {{ addr = \"{addr}\", token = \"file:{}\" }}\n", dir.join("key").display().to_string().replace('\\', "/")));
    std::fs::write(&cfg, t).unwrap();
}

/// `export --host box` with the binary `b`, retried until the daemon has
/// samples.
fn export_ok(b: &str, dir: &Path, what: &str) {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let o = command_of(b, dir, &["export", "--host", "box", "--metrics", "cpu", "--csv", "--since", "5m"]).output().unwrap();
        if o.status.success() {
            return;
        }
        assert!(Instant::now() < until, "{what}: {}", String::from_utf8_lossy(&o.stderr));
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// bedside 0.3.0 (no encryption) and this one, both ways, with no
/// `encrypt` setting on either side: they talk plain. Needs a 0.3.0
/// binary in BEDSIDE_OLD_BIN (skipped without one).
#[test]
fn old_and_new_interoperate_by_default() {
    let Some(old) = std::env::var_os("BEDSIDE_OLD_BIN") else {
        eprintln!("BEDSIDE_OLD_BIN not set: skipped");
        return;
    };
    let old = old.to_str().unwrap().to_string();
    // a new daemon (encrypt "on" by default), an old client
    let s = setup("newd", "auth = \"required\"");
    add_host(&s.dir, &s.addr);
    export_ok(&old, &s.dir, "old client, new daemon");
    // an old daemon, new clients: the CLI and bedside-client's default
    let dir = std::env::temp_dir().join(format!("bedside-disclose-oldd-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("home")).unwrap();
    let _s = Scratch(dir.clone());
    let addr = format!("127.0.0.1:{}", free_port());
    let tokens = dir.join("tokens").display().to_string().replace('\\', "/");
    std::fs::write(dir.join("config.toml"), format!("jobs = false\n[api]\nlisten = [\"{addr}\"]\nauth = \"required\"\ntokens = \"{tokens}\"\n")).unwrap();
    let o = command_of(&old, &dir, &["token", "add", "laptop"]).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    std::fs::write(dir.join("key"), &o.stdout).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.join("key"), std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let log = std::fs::File::create(dir.join("daemon.log")).unwrap();
    let _d = Daemon(command_of(&old, &dir, &["daemon", "--interval", "1"]).stdout(log.try_clone().unwrap()).stderr(log).spawn().unwrap());
    let until = Instant::now() + Duration::from_secs(20);
    while std::net::TcpStream::connect(&addr).is_err() {
        assert!(Instant::now() < until, "no old daemon after 20 s");
        std::thread::sleep(Duration::from_millis(100));
    }
    let tcp: Addr = addr.parse().unwrap();
    let mut cl = Client::connect_with_token(&tcp, Some(&TokenSpec::File(dir.join("key")))).unwrap();
    assert!(!cl.conn().is_encrypted());
    assert!(cl.info().unwrap().host().is_some());
    add_host(&dir, &addr);
    export_ok(&bin(), &dir, "new client, old daemon");
}
