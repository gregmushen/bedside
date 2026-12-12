# Storage

The daemon keeps every series it samples in three tiers: raw samples (one
per second, every 2 s on macOS) for 30 days, 1-minute rollups for 2 years
and 15-minute rollups for 10 years. Queries pick the tier that fits the
time span and step asked for.

- Raw samples are kept in hourly chunks and the rollups in daily (1m) and
  weekly (15m) chunks. Every chunk is one self-describing, CRC-checked file
  with columnar encoding.
- Each column picks the smallest of constant, frame-of-reference, delta or
  delta-of-delta coding, packed with Simple-8b. Missing values cost only a
  run-length entry.
- The open hour is kept in an fsynced write-ahead log (synced every 5 s), so
  a crash loses at most a few seconds and a torn tail is recovered on start.
- Sealing a chunk is atomic (write to a temp file, fsync, rename).
- The format is fully specified in [FORMAT.md](FORMAT.md) and the
  daemon API in [PROTOCOL.md](PROTOCOL.md).

Measured sizes, CPU and memory use are in
[the Rust port's DEV-NOTES](https://github.com/theontho/bedside-testlangs/blob/main/testlangs/rust/docs/DEV-NOTES.md). The reasoning behind the encoding
(including why there is no general-purpose compressor) was written with the
Zig version, in
[testlangs/zig/docs/DEV-NOTES.md](https://github.com/theontho/bedside-testlangs/blob/main/testlangs/zig/docs/DEV-NOTES.md#storage-size).

## Retention and budgets

Data lives in `~/.local/state/bedside` (`data_dir` in the config, or
`--data`), the socket is `$XDG_RUNTIME_DIR/bedside.sock` (else `sock` in the
data dir), and TCP listeners and host addresses default to port 7777.

Retention deletes whole files once they are older than their tier's
retention. `[budget]` caps the size as well: after each hourly retention
pass, a category over its budget loses its oldest whole files (raw hours,
1m days, 15m weeks, jobs days and months) until it fits; over `total`, the
file deleted is the oldest one of the category furthest through its own
retention (oldest file's age ÷ retention; ties go raw, 1m, 15m, jobs), so
each loses about the same share of its history. The newest file of each
kind, today's and this week's or month's files, the WAL (the open hour),
`jobs/live.state` and `agents/` are never deleted, so a budget below
those can be exceeded. The daemon logs each pass that deletes files.
`bedside status` shows each category's use, growth per day (from the last
week's complete files), the size its retention leads to, and how many days
a budget holds. `bedside reload` (or SIGHUP) applies `[retention]` and
`[budget]` after editing the config file by hand.

Every key is in [CONFIG.md](CONFIG.md#retention).

## One total per machine

Rather than set five budgets, pick one total size for a machine's history
and let bedside split it: `S` in the TUI's `?` overlay (the storage page,
[TUI.md](TUI.md#the-storage-page)) or `bedside storage --target SIZE`
([CLI.md](CLI.md#storage)). Both use the same planner (`src/storageplan.rs`)
and write the same keys.

**Notches.** The total moves along 50M, 100M, 250M, 500M, 1G, 2G, 5G, 10G,
20G, 50G and no limit. A row's own budget moves along 1M to 50G and off
(no budget of its own); its retention along 1d, 3d, 7d, 14d, 30d, 90d,
180d, 1y, 2y, 5y and 10y, as far as fits the tier (raw 1d to 1y, 1m 7d to
10y, 15m 30d to 10y, jobs 7d to 5y).

**The recommended total** (★) comes from where the data directory is and
how fast each category grows:

- `need`: the size the history settles at under the default retention
  (raw 30 d, 1m 2 y, 15m 10 y, jobs 180 d) at the growth measured. Until a
  category has complete files to measure, its growth is estimated from
  raw's (1m a tenth of it, 15m 0.7%, from the sizes in the Rust port's DEV-NOTES), and
  raw's as 3 MiB a day; the page says so.
- `cap`: what the filesystem holding the data directory can spare, the
  smaller of 2% of its size and 10% of its free space (`statvfs`, or
  `GetDiskFreeSpaceEx` on Windows).
- The recommendation is the smallest notch that holds `need` plus 10%, or
  the largest notch at most `cap` when that is smaller; never below 50M.
  The notches are 2 to 2.5 times apart, so "at most 1.5 times the need"
  would often land below the need itself; the smallest notch above the
  need wastes at most one step. A Linux box growing 3 MiB of raw a day
  needs about 380 MiB at default retention: on a 2 TB disk that is 500M;
  on a 16 GB card, where 2% is 327 MiB, 250M.

**The split.** Rows set by hand keep their budget; the planner shares
what is left among the others:

- If it holds every row's steady size at its retention, the rows get no
  budget of their own: the total is the only limit, and every row keeps its
  full retention.
- Otherwise each row first gets a floor of history (raw 7 days, 1m 90
  days, jobs 30 days, 15m a year), then the rest goes to 15m, jobs, 1m and
  raw, in that order, each up to its steady size. A smaller total so
  shortens raw first, then 1m, then jobs, and 15m last: raw samples are the
  costliest per day and the 1-minute rollups still cover the times raw
  loses, while the 15-minute rollups are the cheapest and the only record
  of the oldest times. Below the floors' sum every floor shrinks alike.
- A planner's budget is written with the comment `# auto` in `[budget]`
  (after a comment already there; rounded down to whole MiB, or KiB under
  10 MiB), and a category with no line is the planner's too. A budget
  without the mark was set by hand and the planner leaves it alone; a row
  set by hand to no budget of its own is written `"off"`. `total` is written as
  `[budget] total`, so the daemon's own rule above still applies when growth
  changes.

Each row's history is then its budget over its growth per day, at most its
retention ("≈ 12 d of 30 d"). Before anything is written the page (and
`--dry-run`) shows what changes and what would be deleted at once: files
past a shorter retention, then whole files by the budget rule
("raw: deletes 35.0 MiB older than 8 d").

## The query cache

The daemon keeps the chunk files that queries read, with the series
decoded from them, in memory (at most 64 MiB, least recently read first
out), so zooming and scrolling the TUI over the same days, the fleet view's
history and repeated `summary` or `export` calls do not read and decode
the same files again. It is dropped when the files change: every writer
that rewrites or deletes sealed chunks (the hourly seal, retention,
budgets, `agents-backfill --apply`) appends a byte to `<data>/generation`,
and the daemon checks it before each query ([FORMAT.md](FORMAT.md#generation-generation)).

## Without the on-disk store

A build without the `storage` feature keeps the last hour in memory only;
docs/FEATURES.md says what it keeps and what it cannot do.
