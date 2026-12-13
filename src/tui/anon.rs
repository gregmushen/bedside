//! Generic labels for what identifies work at privacy 1 and above: job
//! labels become "job 3", agent-coord agents and worktrees "agent 1",
//! repositories "repo 2", agent sessions (titles and ids) "session 4",
//! programs named by a path in a home directory "process 5", filesystems
//! mounted in one "fs 1" and other such paths in messages "path 1".
//!
//! A number is handed out the first time a value is seen and kept while the
//! TUI runs, one map per kind: the same job is "job 3" across refreshes,
//! views and the fleet's hosts, and the same repository "repo 2" wherever
//! it shows.
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Job,
    Agent,
    Repo,
    Session,
    Process,
    Fs,
    Path,
}

const KINDS: usize = 7;

impl Kind {
    fn prefix(self) -> &'static str {
        match self {
            Kind::Job => "job",
            Kind::Agent => "agent",
            Kind::Repo => "repo",
            Kind::Session => "session",
            Kind::Process => "process",
            Kind::Fs => "fs",
            Kind::Path => "path",
        }
    }
}

/// The numbers handed out so far, per kind (real value -> number).
pub(crate) struct Anon {
    maps: Mutex<[BTreeMap<String, usize>; KINDS]>,
}

impl std::fmt::Debug for Anon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Anon")
    }
}

impl Default for Anon {
    fn default() -> Self {
        Anon::new()
    }
}

/// The labels of `btop::Ctx::DEFAULT` (tests).
#[cfg(test)]
pub(crate) static SHARED: Anon = Anon::new();

impl Anon {
    pub const fn new() -> Self {
        Anon { maps: Mutex::new([const { BTreeMap::new() }; KINDS]) }
    }

    /// The number of `real` among its kind: the next free one the first
    /// time it is seen, the same one after that.
    pub fn num(&self, k: Kind, real: &str) -> usize {
        let mut maps = self.maps.lock().unwrap_or_else(|e| e.into_inner());
        let m = &mut maps[k as usize];
        if let Some(&n) = m.get(real) {
            return n;
        }
        let n = m.len() + 1;
        m.insert(real.to_string(), n);
        n
    }

    /// "job 3": `real`'s label.
    pub fn label(&self, k: Kind, real: &str) -> String {
        format!("{} {}", k.prefix(), self.num(k, real))
    }

    /// `real`, or its label at privacy 1 and above (an empty value stays
    /// empty: there is nothing to hide).
    pub fn work<'a>(&self, privacy: u8, k: Kind, real: &'a str) -> Cow<'a, str> {
        if privacy == 0 || real.is_empty() { Cow::Borrowed(real) } else { Cow::Owned(self.label(k, real)) }
    }

    /// A program's name as shown: at privacy 1 the last part of a path
    /// ("process N" for a path in a home directory, where the program's own
    /// name can name the work), at 2 always "process N".
    pub fn program<'a>(&self, privacy: u8, name: &'a str) -> Cow<'a, str> {
        match privacy {
            0 => Cow::Borrowed(name),
            1 if !name.contains(['/', '\\']) => Cow::Borrowed(name),
            1 if !in_home(name) => Cow::Borrowed(base(name)),
            _ if name.is_empty() => Cow::Borrowed(name),
            _ => Cow::Owned(self.label(Kind::Process, name)),
        }
    }

    /// A mount point as shown: "fs N" at privacy 1 and above for one in a
    /// home directory.
    pub fn mount<'a>(&self, privacy: u8, m: &'a str) -> Cow<'a, str> {
        if privacy >= 1 && in_home(m) { Cow::Owned(self.label(Kind::Fs, m)) } else { Cow::Borrowed(m) }
    }

    /// Free text (status lines, messages) with every path in a home
    /// directory replaced by "path N" at privacy 1 and above.
    pub fn scrub<'a>(&self, privacy: u8, text: &'a str) -> Cow<'a, str> {
        if privacy == 0 || !HOME_MARKS.iter().any(|m| text.contains(m)) && home().is_none_or(|h| !text.contains(h)) {
            return Cow::Borrowed(text);
        }
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while !rest.is_empty() {
            // the next word, with the blanks before it
            let start = rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len());
            out.push_str(&rest[..start]);
            rest = &rest[start..];
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let word = &rest[..end];
            rest = &rest[end..];
            // where a path in a home directory starts in it ("unix:/home/…",
            // "'/Users/…'"), up to the punctuation that ends a sentence
            match path_start(word) {
                Some(i) => {
                    let p = word[i..].trim_end_matches(END);
                    out.push_str(&word[..i]);
                    out.push_str(&self.label(Kind::Path, p));
                    out.push_str(&word[i + p.len()..]);
                }
                None => out.push_str(word),
            }
        }
        Cow::Owned(out)
    }
}

/// What ends a sentence or quote after a path.
const END: [char; 8] = [';', ',', ':', ')', ']', '\'', '"', '.'];

/// Prefixes of home directories on any host (a remote host's home is not
/// this one's `$HOME`).
const HOME_MARKS: [&str; 6] = ["/Users/", "/home/", "/root/", "/var/home/", "~/", ":\\Users\\"];

fn home() -> Option<&'static str> {
    static HOME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok().map(|h| h.trim_end_matches(['/', '\\']).to_string()).filter(|h| h.len() > 2)
    })
    .as_deref()
}

/// Whether `p` is a path in a home directory (any host's).
pub(crate) fn in_home(p: &str) -> bool {
    path_start(p) == Some(0)
}

/// Where a path in a home directory starts in `word`.
fn path_start(word: &str) -> Option<usize> {
    let mut best: Option<usize> = None;
    let mut see = |i: usize| best = Some(best.map_or(i, |b| b.min(i)));
    for m in HOME_MARKS {
        if let Some(i) = word.find(m) {
            // "C:\Users\…": from the drive letter
            see(if m.starts_with(':') { i.saturating_sub(1) } else { i });
        }
    }
    if let Some(h) = home()
        && let Some(i) = word.find(h)
        && word[i + h.len()..].chars().next().is_none_or(|c| c == '/' || c == '\\')
    {
        see(i);
    }
    // "/root" alone
    let t = word.trim_end_matches(END);
    if let Some(i) = t.rfind("/root")
        && i + 5 == t.len()
    {
        see(i);
    }
    best
}

/// The last part of a path.
fn base(p: &str) -> &str {
    let t = p.trim_end_matches(['/', '\\']);
    t.rsplit(['/', '\\']).next().filter(|b| !b.is_empty()).unwrap_or(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_stable_per_kind_and_value() {
        let a = Anon::new();
        assert_eq!(a.label(Kind::Job, "build-x"), "job 1");
        assert_eq!(a.label(Kind::Job, "test-y"), "job 2");
        assert_eq!(a.label(Kind::Job, "build-x"), "job 1", "seen again: the same number");
        // each kind counts on its own
        assert_eq!(a.label(Kind::Repo, "build-x"), "repo 1");
        assert_eq!(a.label(Kind::Repo, "/w/secret"), "repo 2");
        assert_eq!(a.label(Kind::Job, "test-y"), "job 2");
        // asked a thousand times in any order, nothing moves
        for i in 0..1000 {
            let _ = a.label(Kind::Session, &format!("s{}", i % 7));
        }
        assert_eq!(a.label(Kind::Session, "s3"), "session 4");
        assert_eq!(a.label(Kind::Job, "build-x"), "job 1");
    }

    #[test]
    fn work_programs_mounts_and_free_text() {
        let a = Anon::new();
        assert_eq!(a.work(0, Kind::Job, "secret"), "secret");
        assert_eq!(a.work(1, Kind::Job, "secret"), "job 1");
        assert_eq!(a.work(2, Kind::Job, "secret"), "job 1");
        assert_eq!(a.work(1, Kind::Job, ""), "");
        // programs: a plain name stays at 1; a path keeps its last part,
        // unless it is in a home directory; at 2 every name is a number
        assert_eq!(a.program(1, "sshd"), "sshd");
        assert_eq!(a.program(1, "/usr/bin/python3"), "python3");
        assert_eq!(a.program(1, "/home/u/secret-proj/target/release/tool"), "process 1");
        assert_eq!(a.program(1, "/Users/u/x/run.sh"), "process 2");
        assert_eq!(a.program(2, "sshd"), "process 3");
        assert_eq!(a.program(2, "/home/u/secret-proj/target/release/tool"), "process 1");
        assert_eq!(a.program(0, "/home/u/secret"), "/home/u/secret");
        // mounts in a home directory only
        assert_eq!(a.mount(1, "/"), "/");
        assert_eq!(a.mount(1, "/Volumes/Backup"), "/Volumes/Backup");
        assert_eq!(a.mount(1, "/home/u/secret-mount"), "fs 1");
        assert_eq!(a.mount(0, "/home/u/secret-mount"), "/home/u/secret-mount");
        // free text: the path only, the punctuation around it stays
        assert_eq!(a.scrub(1, "saved to /home/u/.config/bedside/config.toml; reloaded"), "saved to path 1; reloaded");
        assert_eq!(a.scrub(1, "no daemon on unix:/Users/u/s.sock (x)"), "no daemon on unix:path 2 (x)");
        assert_eq!(a.scrub(1, "open '/home/u/.config/bedside/config.toml': denied"), "open 'path 1': denied");
        assert_eq!(a.scrub(1, "C:\\Users\\u\\secret ok"), "path 3 ok");
        assert_eq!(a.scrub(1, "nothing here /usr/lib"), "nothing here /usr/lib");
        assert_eq!(a.scrub(0, "/home/u/x"), "/home/u/x");
        assert!(in_home("/root/x") && in_home("/root") && !in_home("/rootfs") && !in_home("/usr/home"));
    }
}
