# Command line

`bedside --help` prints the same list. Running `bedside` with no command
starts the TUI (docs/TUI.md).

```
bedside [--host NAME|ADDR] [--token file:PATH|env:VAR]   TUI (local daemon by default)
       [--fleet] [--discover] [--privacy 1|2] [--no-mouse] [--interval SECONDS]
       [--dump WxH | --dump-ansi WxH] [--zoom N] [--jobs | --agents]
       [--keys STR] [--scroll ROWS]                 one frame as text (with colours), then exit
bedside --version | --help
bedside daemon [--interval SECONDS] [--log FILE]  collector + read-only API; --log: messages to
                                                  FILE (kept under 1 MiB), not stderr
bedside status                                    daemon, storage use per tier, projection
bedside reload                                    daemon re-reads [retention], [budget], [alerts] (or SIGHUP)
bedside storage [--target SIZE|auto|off] [--dry-run]
                                                  one total size for this machine's history (below)
bedside show [-n 30]                              the latest samples, one line each
bedside tail [-n 10]                              the same, then follow new samples
bedside summary --since 7d [--json] [--tz Z]      avg/p5/p50/p95/max, time above thresholds,
                                                  kWh, cost, idle floor and its yearly cost,
                                                  cpu/load1/mem.used by local hour of day
bedside jobs [--since 7d] [--by label|as|repo] [--json]
bedside agents [--since 7d] [--by kind|repo|model|day] [--json] [--privacy 1] [--tz Z]
bedside agents --live [--json] [--privacy 1]      running coding-agent sessions
bedside agents-backfill [--since 30d] [--apply] [--days-only]
                                                  rebuild the tok.*/ses.* series from the agents' logs
bedside prices [--defaults]                       the agent price table in use, or the default file
bedside alerts [--json]                           active and recent alerts (docs/ALERTS.md)
bedside ports [--json] [--env A,B]                listening TCP and UDP sockets and their processes
bedside discover [--json]                         daemons on the local network that advertise themselves
bedside export --since 2h [--until T] [--step 1m] [--metrics a,b] [--wall] [--tz Z] --csv
bedside fsck                                      verify every chunk (CRC and decode)
bedside connect --stdio                           the local daemon's protocol on stdin/stdout
bedside token add NAME | list | revoke NAME       API client tokens (docs/SECURITY.md)
bedside import-btop [--from PATH] [--theme T] [--dry-run]
                                                  import btop.conf + theme into config.toml
bedside service enable | disable | status | helper-plist [--dry-run]
                                                  the daemon as a user service (opt-in)
bedside macos-helper [--socket P] [--uid U] [--gid G]   optional read-only root helper (macOS)
```

Every command except `import-btop` and `macos-helper` also accepts
`--config PATH`, `--data DIR` and `--socket PATH`. The TUI, `show`, `tail`,
`summary`, `jobs`, `agents`, `alerts`, `ports` and `export` also take
`--host NAME|ADDR` (a `[hosts]` name or an address) and `--token
file:PATH|env:VAR` (the token for that `--host`, else its `[hosts]`
entry's).

`bedside --version` prints `bedside 0.3.0`, with `(without …)` naming any
Cargo features the build leaves out. A development build (built from a git
checkout that is not at the release tag; INSTALL.md, "Build from source")
prints `bedside 0.3.0dev`, `dev` in colour on a terminal unless `NO_COLOR`
is set, and the branch it was built from on the next line (the commit on a
detached HEAD, else the build time):

```
bedside 0.3.0dev
dev-build-version
```

`--since` and `--until` accept `30m`, `12h`, `7d`, `2w`, `3mo`, `1y`, or a
local time such as `2026-12-01` or `"2026-12-01 08:00"`.

**Time zones.** `--tz` (the TUI, `summary`, `agents`, `export`; the
config's `tz` sets the default) names the zone days and times are shown
in: `local` (this machine's, the default), `host` (the host's: its
daemon's `tz`, else its UTC offset), `UTC`, an IANA name
(`Asia/Kolkata`) or an offset (`+05:30`). A `--since`/`--until` date or
time is read in it. `summary` shows its range and the hour-of-day table
in it; `export` writes its `time` column as ISO 8601 with the offset
(`2026-12-08T14:00:05+01:00`) in it; `agents --by day` and the agents
totals sum the host's UTC 15-minute buckets into the days of that zone
(docs/CODING-AGENTS.md). With `host`, or a daemon from before the
buckets, `agents` shows the daemon's own days and says so.

Each command takes only the options listed for it: an unknown option, one
the command does not use, a bad value (`--interval abc`, `-n 0`,
`--privacy 3`) or an option missing its value is an error (exit code 2)
that lists the options the command takes. A command that needs a Cargo
feature the build leaves out exits with code 2 and names the feature. The
TUI needs a terminal; without one, use `--dump WxH`.

`show`, `tail`, `summary` and `export` read through the daemon (the local
socket, or `--host`), which includes the current hour. Without a running
daemon they read the data directory directly, the current hour from the
write-ahead log, so right after a crash and reboot `bedside show` prints the
last seconds before it. On a machine running the history collector
(docs/COLLECTOR.md), `summary --host H` and `export --host H` read the copy
when H does not answer. `show` prints:

```
time      cpu% core% busy     u/s/io%  load availG swapG stall m/io disk r/w MB/s net rx/tx MB/s  tCPU      W   gpu W/°C/%
-- 2026-12-08
14:00:05    46   100    3     30/12/3   7.3   20.0   0.5     12/240       1.5/2.0        3.0/0.1    71     88    312/66/98
```

`core%` is the busiest core and `busy` the cores at or above 80 %;
`stall m/io` is memory and I/O stall in ms per second (Linux; on macOS the
column is `mem press`, the memory-pressure percentage); disk and network
are summed over physical disks and interfaces (not Tailscale or VPNs); `W`
is the plug, the whole Mac, or the CPU package; the GPU is the first one.

`export --csv` writes a `time` column (ISO 8601 with the UTC offset, in
the `--tz` zone) and a `unix` column, then one column per series.
`export --wall` adds a `wall_w` column, the estimated power at the wall.
`--step` averages the samples into buckets of that size.

## storage

`bedside storage` shows how this machine's history is kept: where the
data directory is and how big its filesystem is, the recommended total and
why, the total in use (`auto` by default: the recommended one capped at
256M, followed as the disk and growth change), and per store (raw, 1m, 15m, jobs) its
use, growth per day, budget, retention and the history that leaves.
`--target` sets the total the way the TUI's storage page does
(docs/STORAGE.md, "One total per machine"): `auto`, a size (512M, 2G;
binary units) or
`off` (no limit); the planner's budgets and retention are planned for it
and rows set by hand stay as they are (a total too small for them is
raised to the notch that holds them: "32M (raised to fit raw 7 d)").
Each store's line ends with the size its history comes to, and the total
with the projected size of the whole. It prints what changes and what
would be deleted at once, then has the local daemon write its config file
and reload; `--dry-run` stops before that.

```
$ bedside storage --target 4G --dry-run
data         /home/me/.local/state/bedside (on /: 1.8 TiB, 354.7 GiB free)
config       /home/me/.config/bedside/config.toml
recommended  data on / (1.8 TiB, 354.7 GiB free) → 512M; at default retention it needs ~387.3 MiB; auto caps at 256M
total        auto 256M → 4G, projected ~2.5 GiB (a limit, not reserved)
store         used      per day             budget                 keep      history        size  now
raw       60.0 MiB      3.0 MiB    auto 21M → auto auto 30 d → auto 1 y          1 y    ~1.1 GiB
1m        17.6 MiB    300.0 KiB   auto 156M → auto auto 2 y → auto 10 y         10 y    ~1.0 GiB
15m        1.5 MiB     21.4 KiB               auto auto 10 y → auto 50 y         50 y  ~381.1 MiB
jobs       1.6 MiB     40.0 KiB               auto auto 180 d → auto 5 y          5 y   ~71.3 MiB
agents/, jobs/live.state and the open hour (the WAL) are outside the budgets

dry run: nothing written
```

It works on the machine it runs on: over ssh, `ssh HOST bedside storage
--target 1G`. With no daemon running it writes the config file for the
daemon's next start; with a daemon that does not serve storage settings
(no `storage_cfg=1` in its info), it writes the file and runs `bedside
reload`.

## For agents

When diagnosing slowness, crashes, thermal or memory pressure or power use
on a host that runs the daemon, read what it recorded instead of sampling
in a loop:

- `bedside status`: is the daemon running, since when, how much is stored.
- `bedside show -n 30`: the last 30 samples, for a quick look at what is
  happening now (or, after a crash, what happened just before it).
- `bedside tail`: the same, then each new sample as it comes; for watching a
  job run. Stop it with Ctrl-C.
- `bedside summary --since 24h --json`: per-series avg/p50/p95/max, % of
  time above thresholds, energy and cost, and cpu/load/memory by local hour,
  for "how has this machine been doing". Use `--since 7d` for longer
  patterns.
- `bedside export --since 2h --metrics 'cpu,cpu.max,stall.*' --csv`: the
  raw series of a window, for a closer look at one incident (`--since` and
  `--until` take local times such as `"2026-12-08 13:40"`).
- `bedside jobs --since 7d`: what each agent-coord job reserved and what it
  used (cores, memory, GPU, energy), to size `--cores`/`--mem`.
- `bedside agents --since 7d --by repo`: coding-agent tokens and estimated
  cost per repository (or `--by kind|model|day`); `bedside agents --live`:
  the sessions running now.
- `bedside alerts`: the alerts that are active and those that fired lately,
  on hosts with alert rules.
- `bedside ports`: what listens on the host (each listening TCP socket and
  bound UDP socket, with its process and command line), from the daemon
  or, with none running, read in place; no `lsof` or `ss` needed. Other
  users' processes need a root daemon (or the macOS helper); without one
  the output says how many it could not read. `--env NAME,NAME` adds
  those environment variables of each process (an `ENV` column, `-`
  where they could not be read; values percent-encode `%`, spaces and
  control characters): from a local daemon, or over TCP from one whose
  `[api] proc_env` allows it (by default: with a token; docs/CONFIG.md); on
  macOS only for the daemon's own process unless the root helper runs,
  and then for its user's processes; not on Windows.
- `bedside agents-backfill --since 30d`: compare the stored token series
  with a fresh count of the agents' logs; `--apply` (daemon stopped)
  rewrites them from the logs, filling hours the daemon missed and dropping
  what a tracker bug counted. Rewritten chunks are copied to
  `<data>/backfill-backup-<time>/` first. It also adds the per-day totals
  of days before the oldest one kept, from the logs still on disk;
  `--since 400d --days-only` does only that (no token series).

Add `--host NAME` to ask another machine's daemon. Running the daemon is
opt-in (`bedside service enable`); do not enable or disable it, change its
retention or delete its data unless asked.

## Over SSH

`bedside connect --stdio` carries the protocol between its stdin and stdout
and the host's local daemon socket. A client that already reaches a host
over SSH runs `ssh HOST bedside connect --stdio` and talks to that host's
daemon through it: no TCP listener, no token, and SSH authenticates and
encrypts the traffic. It ends when the client closes its end. The history
collector (`ssh` in `[collector.host.NAME]`) and programs built on
bedside-client use it; INSTALL.md says how to make `bedside` reachable in
the non-interactive shell ssh starts.
