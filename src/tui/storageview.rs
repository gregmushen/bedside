//! The storage page (`S` in the `?` overlay): one total size for the host
//! shown, on a slider with notches, and the rows it splits into: raw, 1m,
//! 15m and jobs, each with its budget, retention and the history that
//! leaves (the planner: crate::storageplan). `↓` moves into the rows, where
//! `←`/`→` set a row's budget or retention by hand (`tab` picks which);
//! the other rows rebalance under the total, and `a` gives a row back to
//! the planner. Enter shows what changes and what goes at once; `y`
//! writes `[retention]` and `[budget]` (the daemon writes its own config
//! file, `u`; a daemon without `storage_cfg=1` on this machine has the
//! file written here and reloads it, `l`). Over TCP the page is read-only
//! and names the command to run on that host.
use super::btop::{Ctx, Rect, panel, tag, tag_r};
use super::input::{Act, Hits};
use super::term::{Screen, Style};
use super::ulen;
use crate::budget::{self, NAMES, Usage};
use crate::storageplan::{self as sp, Choice, Input, NO_LIMIT, NOTCHES, Plan};
use crate::sys;
use std::path::PathBuf;

/// Selectable cells: the total, then budget and retention of raw, 1m,
/// 15m and jobs (`Act::StorageRow`: 0, then 1 + 2 × row + column).
pub const ROWS: usize = 9;

/// Where a change goes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Src {
    /// nowhere: read-only
    #[default]
    None,
    /// the daemon on this local socket writes its own config file (`u`)
    Daemon(String),
    /// this config file, written here, then `l` to the local daemon
    /// (None: no file to write, as in `--dump`)
    File(Option<PathBuf>),
}

#[derive(Default)]
pub struct View {
    /// 0: the total; 1..=4: raw, 1m, 15m, jobs
    pub row: usize,
    /// in a row: 0 its budget, 1 its retention
    pub col: usize,
    /// what the host's files and filesystem look like (None: only the
    /// daemon's info, over TCP)
    pub input: Option<Input>,
    /// the settings when the page opened
    pub base: Option<Choice>,
    /// the settings as edited (None: read-only)
    pub choice: Option<Choice>,
    pub src: Src,
    /// showing what Enter would apply; `y` writes it
    pub confirm: bool,
    pub msg: String,
    /// the daemon keeps its history in memory for this many seconds
    /// (`storage=memory`, built without storage): nothing to show or set
    pub memory: Option<i64>,
    /// the last frame showed every line of the review: `y` may apply it
    pub review_fits: std::cell::Cell<bool>,
}

impl View {
    pub fn editable(&self) -> bool {
        self.choice.is_some() && self.input.is_some() && self.src != Src::None
    }

    pub fn dirty(&self) -> bool {
        self.choice.is_some() && self.choice != self.base
    }

    /// The plan for the settings as edited.
    pub fn plan(&self) -> Option<Plan> {
        Some(sp::plan(self.input.as_ref()?, self.choice.as_ref()?))
    }

    pub fn select(&mut self, delta: i32) {
        if !self.confirm {
            self.row = (self.row as i32 + delta).clamp(0, 4) as usize;
        }
    }

    /// Tab: a row's budget or its retention.
    pub fn toggle_col(&mut self) {
        if !self.confirm && self.row > 0 {
            self.col ^= 1;
        }
    }

    /// The cell `idx` (`Act::StorageRow`).
    pub fn select_cell(&mut self, idx: usize) {
        if idx == 0 {
            self.row = 0;
        } else {
            self.row = 1 + (idx - 1) / 2;
            self.col = (idx - 1) % 2;
        }
    }

    pub fn cell(&self) -> usize {
        if self.row == 0 { 0 } else { 1 + 2 * (self.row - 1) + self.col }
    }

    /// The selected setting one notch up (dir > 0) or down. A row changed
    /// so is set by hand from then on.
    pub fn step(&mut self, dir: i32) -> bool {
        if self.confirm || !self.editable() {
            return false;
        }
        let plan = self.plan();
        let Some(ch) = self.choice.as_mut() else { return false };
        let before = *ch;
        match self.row {
            0 => ch.total = sp::step_total(ch.total, dir),
            r => {
                let c = r - 1;
                if self.col == 1 {
                    ch.retention[c] = sp::step_retention(c, ch.retention[c], dir);
                } else {
                    // from what the planner gave it
                    let cur = ch.pinned[c].unwrap_or_else(|| plan.and_then(|p| p.rows[c].budget));
                    ch.pinned[c] = Some(sp::step_row_budget(cur, dir));
                }
            }
        }
        *ch != before
    }

    /// The total on notch `i` (`NO_LIMIT`: no limit).
    pub fn set_notch(&mut self, i: usize) -> bool {
        if self.confirm || !self.editable() || i > NO_LIMIT {
            return false;
        }
        self.row = 0;
        let Some(ch) = self.choice.as_mut() else { return false };
        let t = NOTCHES.get(i).copied();
        let changed = ch.total != t;
        ch.total = t;
        changed
    }

    /// `a`: the total to the recommended notch, or a row back to the
    /// planner with the retention it had.
    pub fn auto(&mut self) -> bool {
        if self.confirm || !self.editable() {
            return false;
        }
        let (Some(input), Some(base)) = (self.input.as_ref(), self.base) else { return false };
        let rec = sp::recommend(input).bytes();
        let Some(ch) = self.choice.as_mut() else { return false };
        let before = *ch;
        match self.row {
            0 => ch.total = Some(rec),
            r => {
                ch.pinned[r - 1] = None;
                ch.retention[r - 1] = base.retention[r - 1];
            }
        }
        *ch != before
    }
}

/// "9.6M", "1.0G", "800k" for narrow columns.
fn short(b: f64) -> String {
    let s = sys::human_bytes(b);
    match s.split_once(' ') {
        Some((n, u)) => format!("{n}{}", &u[..1]).replace('B', ""),
        None => s,
    }
}

/// A row's budget as shown: "120M" (by hand), "off", "auto 120M", "auto".
fn budget_text(p: &Plan, c: usize) -> String {
    let r = &p.rows[c];
    match (r.auto, r.budget) {
        (false, Some(b)) => budget::fmt_size(b),
        (false, None) => "off".into(),
        (true, Some(b)) => format!("auto {}", budget::fmt_size(b)),
        (true, None) => "auto".into(),
    }
}

/// `l` in lines of at most `w` columns, broken at spaces; the lines after
/// the first are indented.
fn wrap(l: &str, w: usize) -> Vec<String> {
    let w = w.max(8);
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in l.split(' ') {
        let n = cur.chars().count();
        let pre = if out.is_empty() { 0 } else { 4 };
        if n > pre && n + 1 + word.chars().count() > w {
            out.push(std::mem::take(&mut cur));
        }
        if cur.is_empty() {
            cur = if out.is_empty() { String::new() } else { "    ".into() };
        } else {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    out.push(cur);
    out.into_iter().map(|l| super::cut(&l, w).to_string()).collect()
}

/// The lines Enter shows: each change, and what goes at once.
pub fn summary(input: &Input, base: &Choice, ch: &Choice) -> Vec<String> {
    // against the settings as they are, not replanned for today's growth
    let (old_p, new_p) = (sp::plan_now(input), sp::plan(input, ch));
    let (st, _) = new_p.storage(ch);
    let del = sp::deletions(input, &st);
    let mut out = Vec::new();
    if base.total != ch.total {
        out.push(format!("total: {} → {}", sp::size_label(base.total), sp::size_label(ch.total)));
    }
    for (c, name) in NAMES.iter().enumerate() {
        let mut parts = Vec::new();
        let (ob, nb) = (budget_text(&old_p, c), budget_text(&new_p, c));
        if ob != nb || old_p.rows[c].budget != new_p.rows[c].budget {
            parts.push(format!("budget {ob} → {nb}"));
        }
        if base.retention[c] != ch.retention[c] {
            parts.push(format!("keep {} → {}", sp::fmt_ret(base.retention[c]), sp::fmt_ret(ch.retention[c])));
        }
        if let Some(d) = del.map(|d| d[c]).filter(|d| d.files > 0) {
            parts.push(sp::deleted_line(&d, input.now));
        } else if !parts.is_empty() && (old_p.rows[c].days - new_p.rows[c].days).abs() >= 1.0 {
            parts.push(format!("history {} → {}", sp::fmt_days(old_p.rows[c].days), sp::fmt_days(new_p.rows[c].days)));
        }
        if !parts.is_empty() {
            out.push(format!("{name}: {}", parts.join("; ")));
        }
    }
    if out.is_empty() {
        out.push("nothing changes".into());
    } else if del.is_some_and(|d| d.iter().all(|d| d.files == 0)) {
        out.push("nothing is deleted at once".into());
    }
    out
}

/// The page over `s` (a framed panel like the `?` overlay). `figs` is the
/// use as the daemon reports it (`store.*` in its info), for a page
/// without its own figures (over TCP).
pub fn draw(v: &View, cx: &Ctx, s: &mut Screen, hits: &mut Hits, host: &str, figs: Option<[Usage; 5]>, now: i64) {
    hits.clear();
    if s.w < 24 || s.h < 8 {
        // the page still takes the keys: say so rather than draw nothing
        if s.w > 0 && s.h > 0 {
            let y = s.h / 2;
            s.repeat(0, y, ' ', s.w, Style::PLAIN);
            s.text(0, y, "storage: too small · q closes", Style::BOLD, s.w);
        }
        return;
    }
    let th = cx.th;
    let mw = s.w.saturating_sub(if s.w < 56 { 2 } else { 4 }).min(100);
    // the review takes the height it needs: every line of it, or no `y`
    let review = match (&v.input, v.choice) {
        (Some(i), Some(ch)) if v.confirm && v.editable() => {
            let lw = mw.saturating_sub(4);
            summary(i, &v.base.unwrap_or(ch), &ch).iter().map(|l| wrap(l, lw).len()).sum::<usize>() + 6
        }
        _ => 0,
    };
    let mh = s.h.saturating_sub(2).min(review.max(15));
    let r = Rect { x: (s.w - mw) / 2, y: (s.h - mh) / 2, w: mw, h: mh };
    let bg = cx.bg_ink();
    let fill = Style { fg: th.main_fg, bg, bold: false, dim: false };
    panel(cx, s, r, th.mem_box, fill);
    tag(cx, s, r, 2, 0, th.mem_box, &[("S", cx.hi_st()), (" storage · ", cx.title_st()), (super::cut(host, mw.saturating_sub(26)), fill)], false);
    let cw = tag_r(cx, s, r, r.w - 1, 0, th.mem_box, &[("×", cx.hi_st()), (" close", cx.gtext())], false);
    if cw > 0 {
        hits.add(r.x + r.w - 1 - cw, r.y, cw, 1, Act::Key(b'q'));
    }
    let in_ = cx.reg(r).sub(1, 1, r.w.saturating_sub(2), r.h.saturating_sub(2));
    let (w, h) = (in_.r.w, in_.r.h);
    if h < 4 {
        return;
    }
    if w < 34 {
        in_.text(s, 0, 0, super::cut("a wider window shows storage", w), cx.gtext());
        return;
    }
    let close = |s: &mut Screen, hits: &mut Hits, y: usize| {
        in_.text(s, 0, y, "q", cx.hi_st());
        in_.text(s, 1, y, " close", fill);
        hits.add(in_.r.x, in_.r.y + y, 7, 1, Act::Key(b'q'));
    };
    if let Some(secs) = v.memory {
        // a live-only daemon: read-only, whichever host
        let lines = [
            format!("memory only: this daemon keeps the last {} min of samples in memory", secs / 60),
            "nothing is written to disk: no files, retention or budgets to set".to_string(),
            "(a daemon built without the storage feature)".to_string(),
        ];
        for (y, l) in lines.iter().enumerate().take(h.saturating_sub(1)) {
            in_.text(s, 0, y, super::cut(l, w), if y == 0 { fill } else { cx.gtext() });
        }
        close(s, hits, h - 1);
        return;
    }
    let tmp;
    let input: &Input = match (&v.input, figs) {
        (Some(i), _) => i,
        (None, Some(u)) => {
            tmp = Input::from_usage(u, now);
            &tmp
        }
        (None, None) => {
            in_.text(s, 0, 0, super::cut("this host's daemon does not report storage use", w), cx.gtext());
            if !v.msg.is_empty() {
                in_.text(s, 0, 1, super::cut(&v.msg, w), cx.gtext());
            }
            close(s, hits, h - 1);
            return;
        }
    };
    let edit = v.editable();
    let ch = v.choice.unwrap_or_else(|| Choice::literal(input));
    let base = v.base.unwrap_or(ch);
    let p = sp::plan(input, &ch);
    let rec = sp::recommend(input);
    let wide = w >= 70;
    let sel_st = Style { fg: th.title, bg, bold: true, dim: false };
    let dim = Style { dim: true, ..cx.gtext() };
    // a selectable value: ‹value› when selected, `*` when changed
    let cell = |s: &mut Screen, hits: &mut Hits, x: usize, y: usize, idx: usize, txt: &str, changed: bool| -> usize {
        let sel = edit && v.cell() == idx && !v.confirm;
        let txt = if changed { format!("{txt}*") } else { txt.to_string() };
        if sel {
            let n = in_.text(s, x, y, &format!("‹{txt}›"), sel_st);
            hits.add(in_.r.x + x, in_.r.y + y, 1, 1, Act::Key(b'-'));
            hits.add(in_.r.x + x + n.saturating_sub(1), in_.r.y + y, 1, 1, Act::Key(b'+'));
            hits.add(in_.r.x + x + 1, in_.r.y + y, n.saturating_sub(2), 1, Act::StorageRow(idx));
            n
        } else {
            let n = in_.text(s, x + 1, y, &txt, fill);
            if edit {
                hits.add(in_.r.x + x, in_.r.y + y, n + 2, 1, Act::StorageRow(idx));
            }
            n + 2
        }
    };
    // which optional lines fit: rows 6 (total, bar, four rows) and the
    // footer 2 are always there
    let spare = h.saturating_sub(8);
    let (marks, labels, reason, header, note) = (spare >= 1, spare >= 2, spare >= 3, spare >= 4, spare >= 5);
    let mut y = 0;
    // the total
    let mut x = in_.text(s, 0, y, if wide { "total storage " } else { "total " }, cx.title_st());
    x += cell(s, hits, x, y, 0, &sp::size_label(ch.total), ch.total != base.total);
    let used = input.usage[4].bytes as f64;
    let sum = if wide {
        format!("  in use {} · settles at ~{} · ★ {}", sys::human_bytes(used), sys::human_bytes(p.steady), budget::fmt_size(rec.bytes()))
    } else {
        format!(" {} → ~{} ★{}", short(used), short(p.steady), budget::fmt_size(rec.bytes()))
    };
    if x + 2 < w {
        in_.text(s, x, y, super::cut(&sum, w - x), cx.gtext());
    }
    y += 1;
    if v.confirm && edit {
        // what Enter would apply, in place of the slider and the rows;
        // every line of it, or no `y`
        let foot = h - 2;
        let mut lines = Vec::new();
        for l in summary(input, &base, &ch) {
            lines.extend(wrap(&l, w - 2));
        }
        let fits = y + 1 + lines.len() <= foot;
        v.review_fits.set(fits);
        if fits {
            in_.text(s, 0, y, super::cut(&format!("apply to {host}:"), w), cx.title_st());
            y += 1;
            for l in &lines {
                in_.text(s, if l.starts_with(' ') { 0 } else { 2 }, y, l, fill);
                y += 1;
            }
        } else {
            let msg = "the changes do not fit this window: make it larger to review them, or run bedside storage --dry-run on the host";
            for l in wrap(msg, w).into_iter().take(foot.saturating_sub(y)) {
                in_.text(s, 0, y, &l, fill);
                y += 1;
            }
        }
        let what = match &v.src {
            Src::Daemon(_) => "the daemon writes its config file and reloads",
            Src::File(Some(_)) => "writes config.toml and reloads the daemon",
            _ => "--dump: nothing is written",
        };
        let keys: &[(&str, &str, Act)] =
            if fits { &[("y", " apply  ", Act::Key(b'y')), ("n", " back", Act::Key(b'n'))] } else { &[("n", " back", Act::Key(b'n'))] };
        let mut x = 0;
        for &(k, l, a) in keys {
            let x0 = x;
            x += in_.text(s, x, foot, k, cx.hi_st());
            x += in_.text(s, x, foot, l, fill);
            hits.add(in_.r.x + x0, in_.r.y + foot, x - x0, 1, a);
        }
        in_.text(s, 0, foot + 1, super::cut(what, w), cx.gtext());
        return;
    }
    // the slider: notch i at column xs(i), the marks above, labels below
    let bw = w - 2;
    let xs = |pos: f64| 1 + ((pos / NO_LIMIT as f64) * (bw - 1) as f64).round() as usize;
    let knob = xs(sp::slider_pos(ch.total.map(|t| t as f64)));
    let mark_row = y;
    if marks {
        let use_st = Style { fg: th.used.e, bg, bold: true, dim: false };
        let st_st = Style { fg: th.cached.e, bg, bold: true, dim: false };
        let rec_st = Style { fg: th.hi_fg, bg, bold: true, dim: false };
        in_.put(s, xs(sp::slider_pos(Some(used))), y, '▼', use_st);
        in_.put(s, xs(sp::slider_pos(Some(p.steady))), y, '◆', st_st);
        in_.put(s, xs(rec.notch as f64), y, '★', rec_st);
        y += 1;
    }
    let notch_x: Vec<usize> = (0..=NO_LIMIT).map(|i| xs(i as f64)).collect();
    for x in 1..=bw {
        let filled = x <= knob;
        let on_notch = notch_x.contains(&x);
        let (ch_, st) = match (filled, on_notch) {
            _ if x == knob => ('●', Style { fg: th.title, bg, bold: true, dim: false }),
            (true, true) => ('┿', Style { fg: th.cpu.at(x as f64 / bw as f64), bg, bold: false, dim: false }),
            (true, false) => ('━', Style { fg: th.cpu.at(x as f64 / bw as f64), bg, bold: false, dim: false }),
            (false, true) => ('┼', cx.inactive()),
            (false, false) => ('─', cx.inactive()),
        };
        in_.put(s, x, y, ch_, st);
    }
    y += 1;
    if labels {
        // the selected and the recommended notch first, then the ends,
        // then the rest left to right, each only where it does not touch
        // another
        let label = |i: usize| if i == NO_LIMIT { "∞".to_string() } else { budget::fmt_size(NOTCHES[i]) };
        let sel_notch = sp::notch_of(ch.total);
        let mut order: Vec<usize> = sel_notch.into_iter().chain([rec.notch, 0, NO_LIMIT]).chain(0..=NO_LIMIT).collect();
        order.dedup();
        let mut taken = vec![false; w + 2];
        for i in order {
            let l = label(i);
            let n = ulen(&l);
            let x0 = (notch_x[i] + 1).saturating_sub(n.div_ceil(2)).min(w.saturating_sub(n));
            if (x0.saturating_sub(1)..(x0 + n + 1).min(w + 1)).any(|x| taken[x]) {
                continue;
            }
            for t in &mut taken[x0..x0 + n] {
                *t = true;
            }
            let st = if Some(i) == sel_notch {
                sel_st
            } else if i == rec.notch {
                cx.hi_st()
            } else {
                cx.gtext()
            };
            in_.text(s, x0, y, &l, st);
        }
        y += 1;
    }
    if edit {
        // a click or drag along the slider picks the notch nearest it
        let rows = (mark_row, y - mark_row);
        for i in 0..=NO_LIMIT {
            let lo = if i == 0 { 0 } else { (notch_x[i - 1] + notch_x[i]) / 2 + 1 };
            let hi = if i == NO_LIMIT { w } else { (notch_x[i] + notch_x[i + 1]) / 2 + 1 };
            hits.add(in_.r.x + lo, in_.r.y + rows.0, hi - lo, rows.1, Act::StorageNotch(i));
        }
    }
    if reason {
        in_.text(s, 0, y, super::cut(&format!("★ {}", sp::rec_line(input, &rec)), w), dim);
        y += 1;
    }
    let foot = h - 2;
    // the rows: name, used and growth (wide), budget, keep, history
    let (xb, xk, xh) = if wide { (27, 42, 52) } else { (5, 18, 26) };
    if header {
        if wide {
            in_.text_r(s, 15, y, "used", dim);
            in_.text_r(s, 25, y, "per day", dim);
        }
        in_.text(s, xb + 1, y, "budget", dim);
        in_.text(s, xk + 1, y, "keep", dim);
        in_.text(s, xh, y, "history", dim);
        y += 1;
    }
    for (c, name) in NAMES.iter().enumerate() {
        if y >= foot {
            break;
        }
        let row = &p.rows[c];
        let sel_row = edit && v.row == c + 1;
        in_.text(s, 0, y, name, if sel_row { cx.title_st() } else { fill });
        if wide {
            in_.text_r(s, 15, y, &sys::human_bytes(input.usage[c].bytes as f64), fill);
            let pd = format!("{}{}", if row.estimated { "~" } else { "" }, sys::human_bytes(row.rate));
            in_.text_r(s, 25, y, &pd, if row.estimated { dim } else { fill });
        }
        let pinned_changed = ch.pinned[c] != base.pinned[c];
        cell(s, hits, xb, y, 1 + 2 * c, &budget_text(&p, c), pinned_changed);
        cell(s, hits, xk, y, 2 + 2 * c, &sp::fmt_ret(ch.retention[c]), ch.retention[c] != base.retention[c]);
        let ret_days = ch.retention[c] as f64 / sp::DAY as f64;
        let cut_short = row.days + 0.5 < ret_days;
        let mut hist = if cut_short { format!("≈ {}", sp::fmt_days(row.days)) } else { sp::fmt_days(row.days) };
        if wide && cut_short {
            hist.push_str(&format!(" of {}", sp::fmt_ret(ch.retention[c])));
        }
        if xh + 2 < w {
            in_.text(s, xh, y, super::cut(&hist, w - xh), if cut_short { cx.warn_st() } else { cx.gtext() });
        }
        y += 1;
    }
    if note && y < foot {
        let (l, st) = if p.over {
            ("rows set by hand take more than the total: the total trims every row", cx.warn_st())
        } else {
            ("agents/, jobs/live.state and the open hour are outside the budgets", dim)
        };
        in_.text(s, 0, y, super::cut(l, w), st);
    }
    // footer: keys, then the last message or what to do
    if edit {
        let all: [(&str, &str, Act); 6] = [
            ("←→", " change  ", Act::Key(b'+')),
            ("↑↓", " row  ", Act::Key(b'j')),
            ("tab", " budget/keep  ", Act::Key(b'\t')),
            ("a", " auto  ", Act::Key(b'a')),
            ("Enter", " apply  ", Act::Key(b'\r')),
            ("q", " close", Act::Key(b'q')),
        ];
        // narrow (a phone): the cells are tapped, so the keys that apply
        let few: [(&str, &str, Act); 4] =
            [("←→", " set  ", Act::Key(b'+')), ("a", " auto  ", Act::Key(b'a')), ("Enter", " apply  ", Act::Key(b'\r')), ("q", " close", Act::Key(b'q'))];
        let keys: &[(&str, &str, Act)] = if wide { &all } else { &few };
        let mut x = 0;
        for &(k, l, a) in keys {
            if x + ulen(k) + ulen(l) > w {
                continue;
            }
            let x0 = x;
            x += in_.text(s, x, foot, k, cx.hi_st());
            x += in_.text(s, x, foot, l, fill);
            hits.add(in_.r.x + x0, in_.r.y + foot, x - x0, 1, a);
        }
        let note = if !v.msg.is_empty() {
            v.msg.clone()
        } else if v.dirty() {
            "unsaved: Enter shows what changes before anything is written".to_string()
        } else if v.row == 0 {
            format!("★ recommended {}; ↓ sets a row by hand, the others rebalance", budget::fmt_size(rec.bytes()))
        } else {
            "a row set by hand keeps its value; a gives it back to the total".to_string()
        };
        in_.text(s, 0, foot + 1, super::cut(&note, w), cx.gtext());
    } else {
        let why = if v.msg.is_empty() { "read-only over TCP" } else { v.msg.as_str() };
        let line = format!("{why} · on that host: bedside storage --target {}", budget::fmt_size(rec.bytes()));
        in_.text(s, 0, foot, super::cut(&line, w), cx.gtext());
        close(s, hits, foot + 1);
    }
}

/// The `store.*` lines of a daemon's info, when all five are there.
pub fn from_info(get: impl Fn(&str) -> Option<String>) -> Option<[Usage; 5]> {
    let mut u: [Usage; 5] = Default::default();
    for (i, slot) in u.iter_mut().enumerate() {
        let name = if i == 4 { "total" } else { NAMES[i] };
        *slot = budget::parse_info(&get(&format!("store.{name}"))?)?;
    }
    Some(u)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86400;
    const MB: u64 = 1 << 20;

    pub(crate) fn input() -> Input {
        let mut u: [Usage; 5] = Default::default();
        let pd = [3.0 * MB as f64, 300.0 * 1024.0, 20.0 * 1024.0, 40.0 * 1024.0];
        for c in 0..4 {
            u[c] = Usage { files: 10, bytes: (pd[c] * 5.0) as u64, oldest: 0, per_day: Some(pd[c]), retention: sp::default_retention()[c], budget: None };
            u[4].bytes += u[c].bytes;
        }
        let mut i = Input::from_usage(u, 1_796_601_600);
        i.fs = Some(sp::Fs { mount: "/".into(), size: 2 << 40, free: 1 << 40 });
        i
    }

    fn view() -> View {
        let i = input();
        let c = Choice::current(&i);
        View { input: Some(i), base: Some(c), choice: Some(c), src: Src::File(None), ..View::default() }
    }

    #[test]
    fn keys_move_the_total_and_set_rows_by_hand() {
        let mut v = view();
        assert!(v.editable() && !v.dirty());
        assert!(v.step(-1), "no limit → 50G");
        assert_eq!(v.choice.unwrap().total, Some(50 << 30));
        assert!(v.set_notch(2));
        assert_eq!(v.choice.unwrap().total, Some(250 * MB));
        assert!(!v.set_notch(2));
        assert!(v.dirty());
        // into raw: its budget from what the planner gave it, then by hand
        v.select(1);
        let auto_raw = v.plan().unwrap().rows[0].budget.unwrap();
        assert!(v.step(1));
        let ch = v.choice.unwrap();
        assert!(ch.pinned[0].unwrap().unwrap() > auto_raw);
        // its retention
        v.toggle_col();
        assert_eq!(v.cell(), 2);
        assert!(v.step(-1));
        assert_eq!(v.choice.unwrap().retention[0], 14 * DAY);
        // a: back to the planner and the retention it had
        assert!(v.auto());
        assert_eq!((v.choice.unwrap().pinned[0], v.choice.unwrap().retention[0]), (None, 30 * DAY));
        // a on the total: the recommendation
        v.select(-4);
        assert!(v.auto());
        assert_eq!(v.choice.unwrap().total, Some(500 * MB));
        v.select_cell(7);
        assert_eq!((v.row, v.col), (4, 0));
        // read-only: nothing moves
        v.src = Src::None;
        assert!(!v.step(1) && !v.set_notch(0) && !v.auto());
    }

    #[test]
    fn the_summary_says_what_changes() {
        let v = view();
        let base = v.base.unwrap();
        assert_eq!(summary(v.input.as_ref().unwrap(), &base, &base), ["nothing changes"]);
        let mut ch = base;
        ch.total = Some(250 * MB);
        ch.retention[3] = 30 * DAY;
        let l = summary(v.input.as_ref().unwrap(), &base, &ch);
        assert_eq!(l[0], "total: no limit → 250M");
        assert!(l[1].starts_with("raw: budget auto → auto 21M; history 30 d → 7 d"), "{l:?}");
        assert!(l[2].starts_with("1m: budget auto → auto "), "{l:?}");
        assert!(l.iter().any(|x| x.starts_with("jobs: keep 180 d → 30 d")), "{l:?}");
    }
}
