// Whether a build is a development build, and the label shown under its
// version: build.rs decides with these functions (it include!s this file,
// which is why there are no inner doc comments or crate paths here), and
// the tests below check them without depending on the checkout's git state.
//
// A build is a release unless it is built from a git checkout of bedside
// (a `.git` beside Cargo.toml) whose HEAD is not at the tag `v{version}`.
// `cargo package`, crates.io and distribution source tarballs have no
// `.git` there, so they build releases; BEDSIDE_BUILD=release|dev overrides
// the decision either way.

/// What git says about the checkout: the tags at HEAD, the branch (None on
/// a detached HEAD) and the abbreviated commit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitState {
    pub tags_at_head: Vec<String>,
    pub branch: Option<String>,
    pub sha: Option<String>,
}

/// The longest label kept, in characters (a branch name can be long).
pub const LABEL_MAX: usize = 48;

/// None for a release; for a development build, the label shown under its
/// version. `build` is BEDSIDE_BUILD; `git` is None when the source is not
/// a git checkout or git could not read it; `epoch` is the build time
/// (SOURCE_DATE_EPOCH or now), the label when git has nothing better.
pub fn decide(version: &str, build: Option<&str>, git: Option<&GitState>, epoch: i64) -> Result<Option<String>, String> {
    let dev = match build.map(str::trim).filter(|b| !b.is_empty()) {
        Some("release") => false,
        Some("dev") => true,
        Some(other) => return Err(format!("BEDSIDE_BUILD={other:?}: expected \"release\" or \"dev\"")),
        None => git.is_some_and(|g| !g.tags_at_head.iter().any(|t| t.strip_prefix('v') == Some(version))),
    };
    Ok(dev.then(|| label(git, epoch)))
}

/// The branch, else the commit, else the build time in UTC.
pub fn label(git: Option<&GitState>, epoch: i64) -> String {
    let some = |s: &Option<String>| s.as_deref().map(clean).filter(|s| !s.is_empty());
    git.and_then(|g| some(&g.branch).or_else(|| some(&g.sha))).unwrap_or_else(|| utc_minute(epoch))
}

/// A development build's bar: `branch - commit - time`, leaving out what
/// is unknown (the label already is the commit or the time when there is
/// no branch, so neither repeats).
pub fn bar_text(label: &str, sha: Option<&str>, time: Option<i64>) -> String {
    let mut parts = vec![clean(label)];
    let mut add = |p: String| {
        if !p.is_empty() && !parts.contains(&p) {
            parts.push(p);
        }
    };
    if let Some(s) = sha {
        add(clean(s));
    }
    if let Some(t) = time {
        add(utc_minute(t));
    }
    parts.retain(|p| !p.is_empty());
    parts.join(" - ")
}

/// One line of printable text, at most LABEL_MAX characters.
fn clean(s: &str) -> String {
    let s: String = s.trim().chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    if s.chars().count() <= LABEL_MAX {
        return s;
    }
    let mut t: String = s.chars().take(LABEL_MAX - 1).collect();
    t.push('…');
    t
}

/// `2026-12-12 09:05 UTC`.
pub fn utc_minute(epoch: i64) -> String {
    let days = epoch.div_euclid(86400);
    let secs = epoch.rem_euclid(86400);
    // Howard Hinnant's civil_from_days
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} UTC", secs / 3600, secs % 3600 / 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(tags: &[&str], branch: Option<&str>, sha: Option<&str>) -> GitState {
        GitState { tags_at_head: tags.iter().map(|t| t.to_string()).collect(), branch: branch.map(Into::into), sha: sha.map(Into::into) }
    }

    #[test]
    fn a_checkout_at_its_tag_is_a_release() {
        assert_eq!(decide("0.3.0", None, Some(&git(&["v0.3.0"], None, Some("fefbcda"))), 0), Ok(None));
        assert_eq!(decide("0.3.0", None, Some(&git(&["latest", "v0.3.0"], Some("main"), Some("fefbcda"))), 0), Ok(None));
    }

    #[test]
    fn a_checkout_off_its_tag_is_dev_labelled_by_branch_then_commit() {
        let at = |tags: &[&str], b, s| decide("0.3.0", None, Some(&git(tags, b, s)), 0);
        assert_eq!(at(&[], Some("main"), Some("fefbcda")), Ok(Some("main".into())));
        // another version's tag, or a tag that only starts like it
        assert_eq!(at(&["v0.2.0"], Some("main"), Some("fefbcda")), Ok(Some("main".into())));
        assert_eq!(at(&["v0.3.0-rc1", "0.3.0"], None, Some("fefbcda")), Ok(Some("fefbcda".into())));
        // detached HEAD (CI): the commit
        assert_eq!(at(&[], None, Some("fefbcda")), Ok(Some("fefbcda".into())));
    }

    #[test]
    fn no_git_is_a_release() {
        assert_eq!(decide("0.3.0", None, None, 1_800_000_000), Ok(None));
        assert_eq!(decide("0.3.0", Some(""), None, 1_800_000_000), Ok(None));
    }

    #[test]
    fn bedside_build_overrides_git() {
        let off_tag = git(&[], Some("main"), Some("fefbcda"));
        let on_tag = git(&["v0.3.0"], None, Some("fefbcda"));
        assert_eq!(decide("0.3.0", Some("release"), Some(&off_tag), 0), Ok(None));
        assert_eq!(decide("0.3.0", Some("dev"), Some(&on_tag), 0), Ok(Some("fefbcda".into())));
        assert_eq!(decide("0.3.0", Some(" dev\n"), Some(&off_tag), 0), Ok(Some("main".into())));
        // no git: the build time, SOURCE_DATE_EPOCH's when set
        assert_eq!(decide("0.3.0", Some("dev"), None, 1_765_530_300), Ok(Some("2025-12-12 09:05 UTC".into())));
        assert!(decide("0.3.0", Some("nightly"), None, 0).unwrap_err().contains("nightly"));
    }

    #[test]
    fn the_label_is_one_short_line() {
        assert_eq!(label(Some(&git(&[], Some(""), Some("abc1234"))), 0), "abc1234");
        assert_eq!(label(Some(&git(&[], None, None)), 0), "1970-01-01 00:00 UTC");
        assert_eq!(label(Some(&git(&[], Some("a\tb"), None)), 0), "a b");
        let long = label(Some(&git(&[], Some(&"x".repeat(100)), None)), 0);
        assert_eq!(long.chars().count(), LABEL_MAX);
        assert!(long.ends_with('…'));
    }

    #[test]
    fn utc_minutes() {
        assert_eq!(utc_minute(0), "1970-01-01 00:00 UTC");
        assert_eq!(utc_minute(951_782_400), "2000-02-29 00:00 UTC");
        assert_eq!(utc_minute(1_798_761_599), "2026-12-31 23:59 UTC");
        assert_eq!(utc_minute(-60), "1969-12-31 23:59 UTC");
    }

    #[test]
    fn the_bar_is_branch_commit_time_without_repeats() {
        assert_eq!(bar_text("main", Some("5abd27b"), Some(0)), "main - 5abd27b - 1970-01-01 00:00 UTC");
        assert_eq!(bar_text("5abd27b", Some("5abd27b"), None), "5abd27b");
        assert_eq!(bar_text("1970-01-01 00:00 UTC", None, Some(0)), "1970-01-01 00:00 UTC");
        assert_eq!(bar_text("main", Some(" "), None), "main");
    }
}
