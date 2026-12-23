# check_journal

Count matching entries in the systemd journal. Platform: Linux (systemd 236 or newer).

Tested examples with real outputs: [check_journal scenarios](scenarios/check_journal.md).

The Linux counterpart of [check_eventlog](check_eventlog.md). The journal is read
with `journalctl -o json`, so the check works on every systemd system and stays a static
binary. The number of matching entries in the time window is checked against `-w`/`-c`.
**Without `-w`/`-c` every matching entry is CRITICAL** (same as `-c 0`). The newest match
is shown in the status line.

## Options

| Option | Meaning |
|---|---|
| `-u, --unit UNIT` | systemd unit; `.service` may be omitted, globs allowed (`'php*-fpm'`); repeat for several |
| `-i, --identifier ID` | syslog identifier (`SYSLOG_IDENTIFIER`), e.g. `kernel`, `sshd`, `CROND`; repeat for several |
| `-p, --priority PRIORITY` | This priority and all more important ones (`err` = emerg, alert, crit, err), or a range `warning..err` |
| `-f, --field FIELD=VALUE` | Any journal match, e.g. `_COMM=sshd`, `_UID=0`, `MESSAGE_ID=…`; repeat for several |
| `-T, --text TEXT` | Text in the message; repeat for several (any of them matches) |
| `--regex` | `--text` are regular expressions |
| `--match-case` | Case-sensitive text search |
| `--since DURATION` | Time window back from now; default `15m`, plain number = minutes |
| `-l, --list` | List the newest matching entries (max. 20) |
| `--incremental` | Count only entries new since the last run (see [incremental mode](incremental.md)) |
| `--hold DURATION` | With `--incremental`: entries of earlier runs within this time count too |
| `--state-file FILE` | With `--incremental`: state file instead of the default one |

Plus the [shared options](options.md#options-shared-by-all-checks).

Priorities: `emerg` (0), `alert` (1), `crit` (2), `err` (3), `warning` (4), `notice` (5),
`info` (6), `debug` (7). The long forms `critical`, `error`, `warn` and the numbers work too.

How filters combine: several values of the **same** option (or the same field) are
alternatives, different options must **all** match. `--unit nginx --unit php-fpm --priority err`
means "errors of nginx or php-fpm".

`--unit` works like `journalctl --unit`: it also finds the messages systemd itself logs
about the unit (started, failed, …) and its core dumps.

## Examples

### Errors of a service

```sh
# any error (or worse) of nginx within 15 minutes
check_journal --unit nginx --priority err

# the same for the last hour, warn from 1, critical from 10, list them
check_journal --unit nginx --priority err --since 1h -w 0 -c 9 --list

# several units: errors of the PHP and web server
check_journal --unit nginx --unit php-fpm --priority err

# all units matching a pattern (php8.2-fpm, php8.3-fpm, ...)
check_journal --unit 'php*-fpm' --priority err --since 1h

# only warnings and notices, not errors
check_journal --unit postgresql --priority warning..notice --since 1h -w 50 -c 200
```

### Kernel and system messages

```sh
# the kernel OOM killer struck
check_journal --identifier kernel --text 'Out of memory' --since 1h

# disk or file system errors from the kernel
check_journal --identifier kernel --priority err --text 'I/O error' --text 'EXT4-fs error' --text 'XFS' --since 1h

# a unit failed (systemd's own message)
check_journal --identifier systemd --text 'Failed with result' --since 1h --list

# anything critical (crit, alert, emerg) from any source
check_journal --priority crit --since 1d
```

### Text search and journal fields

```sh
# failed SSH logins: warn above 5, critical above 20 in 10 minutes
check_journal --unit sshd --text 'Failed password' --text 'Invalid user' --since 10m -w 5 -c 20

# regular expression
check_journal --unit myapp --regex --text 'timeout after \d+ ms' -w 2 -c 10

# case-sensitive
check_journal --unit myapp --text 'FATAL' --match-case

# by process name instead of the identifier
check_journal --field _COMM=dockerd --priority err --since 1h

# root cron jobs that reported errors
check_journal --identifier CROND --field _UID=0 --priority err --since 1d
```

### Alive checks (something must be logged)

```sh
# the backup must report success within the last 26 hours
check_journal --unit backup.service --text 'backup finished' --since 26h -c 1:

# a heartbeat every 5 minutes: at least 2 in 15 minutes
check_journal --identifier myapp-heartbeat --since 15m -c 2:
```

### Only new entries (incremental)

```sh
# each new nginx error alerts once, in the run that finds it
check_journal --unit nginx --priority err --incremental

# ... and keeps the service CRITICAL for an hour
check_journal --unit nginx --priority err --incremental --hold 1h

# failed SSH logins since the last run: warn from 5, critical from 20
check_journal --unit sshd --text 'Failed password' --incremental -w 4 -c 19

# own state file, first run reads at most one day back
check_journal --identifier kernel --priority crit --incremental --since 1d --state-file /var/tmp/kernel-crit.json
```

### Time restrictions

```sh
# do not alert during the Sunday patch window
check_journal --priority err --unit nginx --skip-weekday Sun

# only office hours
check_journal --unit myapp --priority err --only-between 07:00-19:00
```

## Output

```text
CRITICAL - 3 matching entries (identifier myapp, priority err or higher, last 15m), newest: 2026-12-22 11:36:05 myapp[150] (err): database connection failed (3) | 'entries'=3;;0;0
2026-12-22 11:36:05 myapp[150] (err): database connection failed (3)
2026-12-22 11:36:05 myapp[149] (err): database connection failed (2)
2026-12-22 11:36:05 myapp[147] (err): database connection failed (1)
```

With `--incremental` (and `--hold 1h`):

```text
CRITICAL - 2 new matching entries (identifier myapp, priority err or higher, since last run), newest: 2026-12-22 12:11:23 myapp[623] (err): inc error 2 | 'entries'=2;;0;0 'new'=2;;;0
CRITICAL - 1 matching entry in the last 1h (0 new) (identifier myapp, priority err or higher, since last run), newest: 2026-12-22 12:11:23 myapp[637] (err): held error | 'entries'=1;;0;0 'new'=0;;;0
```

Each entry: local time, identifier with PID, priority and the message (whitespace
collapsed, at most 200 characters).

## Performance data

`entries` – number of matching entries, with the thresholds. With `--incremental` also
`new` – entries new in this run (`entries` then includes the held ones).

## Notes

- **Permissions:** the user running the check (`nagios`, `icinga`) must be allowed to read
  the system journal, e.g. as member of the group `systemd-journal`:
  `usermod -aG systemd-journal nagios`. Without that, `journalctl` silently shows only the
  user's own entries; the check detects this and reports UNKNOWN instead of a false OK.
- With `--incremental` the bookmark is the journal cursor of the newest entry read. If the
  journal no longer accepts it (e.g. a damaged state file), the check reads the `--since`
  window again.
- The time window starts `--since` before now, to the second. Without a persistent journal
  (`/var/log/journal`) only entries since the last boot exist.
- Units, identifiers, priorities and fields are filtered by `journalctl`; texts are compared
  in the check itself, so no PCRE support in `journalctl` is needed.
- The output of `journalctl` is read as a stream; even millions of matches need no memory.
  Use narrow filters anyway, reading a large journal takes time.
- On other systems the check only reports `UNKNOWN - check_journal is only supported on Linux`.
