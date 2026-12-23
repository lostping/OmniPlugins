# Output, exit codes and shared options

Applies to every check. Tested examples with real outputs:
[shared options scenarios](scenarios/common.md).

## Output and exit codes

Every check prints one status line, optional performance data after `|`, and optional
details on the following lines (long output):

```text
CRITICAL - 2 files match '*.tmp' in /var/spool/in | 'count'=2;;0;0
/var/spool/in/a.tmp (2h 5m old)
/var/spool/in/b.tmp (1h 31m old)
```

| Exit code | State | Meaning |
|---|---|---|
| 0 | OK | everything within the thresholds |
| 1 | WARNING | warning threshold exceeded |
| 2 | CRITICAL | critical threshold exceeded, or something expected is missing |
| 3 | UNKNOWN | invalid options, missing permissions, timeout or internal error |

Wrong options never lead to CRITICAL: every usage error is `UNKNOWN` with a message.
Output is UTF-8. In a Windows console run `chcp 65001` first to see umlauts correctly.

## Options shared by all checks

| Option | Meaning |
|---|---|
| `-w, --warning RANGE` | Warning threshold (see [Ranges](#ranges)) |
| `-c, --critical RANGE` | Critical threshold |
| `-t, --timeout DURATION` | Maximum run time, default `30s`; exceeding it reports UNKNOWN |
| `--skip-weekday DAYS` | Do not check on these days, report OK instead (`Sat,Sun`, `Fri-Mon`) |
| `--only-between WINDOWS` | Only check inside these local time windows, report OK outside (`08:00-18:00,22:00-02:00`) |
| `-v, --verbose` | Diagnostics on stderr; repeat (`-vv`) for more |
| `-h, --help` / `-V, --version` | Help / version |

### Ranges

Thresholds use the standard Nagios range syntax. A value **alerts** if it is outside the
range (or inside, with `@`). Bounds are inclusive.

| Range | Alerts if the value is … | Typical use |
|---|---|---|
| `10` | `< 0` or `> 10` | at most 10 |
| `10:` | `< 10` | at least 10 |
| `~:10` | `> 10` (negative values allowed) | at most 10 |
| `10:20` | `< 10` or `> 20` | between 10 and 20 |
| `@10:20` | `>= 10` and `<= 20` | not between 10 and 20 |
| `0` | `> 0` | nothing may be found |
| `1:` | `< 1` | at least one must be found |
| `1:1` | not exactly 1 | exactly one |

CRITICAL wins over WARNING. Examples: `-w 80 -c 90` (above 80 warn, above 90 critical),
`-w 2: -c 1:` (below 2 warn, below 1 critical).

### Durations

`ms`, `s`, `m`/`min`, `h`, `d`, `w`, combinable and with decimals: `90s`, `15m`, `1h30m`,
`1.5h`, `3d`. A plain number uses the default unit of the option (stated in its help).

### Sizes

Case does not matter, decimals are allowed (`1.5GiB`).

| Unit | Factor |
|---|---|
| `B` or none | 1 |
| `KB`, `MB`, `GB`, `TB`, `PB` | 1000, 1000², … |
| `KiB`, `MiB`, `GiB`, `TiB`, `PiB` | 1024, 1024², … |

`10G` is rejected because it is ambiguous; write `10GB` or `10GiB`. Performance data
always reports sizes in bytes (`B`).

### Weekdays and time windows

```text
--skip-weekday Sat,Sun                 no check on weekends
--skip-weekday Fri-Mon                 ranges may wrap around the week
--only-between 08:00-18:00             office hours
--only-between 22:00-02:00             windows may cross midnight
--only-between 06:00-12:00,13:00-20:00 several windows: any of them
--skip-weekday Sun --only-between 08:00-24:00
```

A window includes its start and excludes its end. All times are local time. While a
check is suppressed it reports `OK - check suppressed ...` and does not run at all.
