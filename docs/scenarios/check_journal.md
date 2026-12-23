# check_journal scenarios

`check_journal` counts matching entries in the systemd journal within a time window, the Linux
counterpart of check_eventlog. See [check_journal](../check_journal.md) for the full option
reference.

The scenarios run in a Fedora container with systemd. They write their own entries with
`logger` (identifier `myapp`, `backup`, …) and start short test services `shop-*` with
`systemd-run`, so other entries of the system do not interfere.

Each scenario explains the situation, shows the command with its real output and the resulting state (exit code). Paths of the test data are shown as `C:\omni\data` (Windows) or `/tmp/omni/data` (Linux).

Tested with: Linux 1.1.3.

## Contents

- **Errors of a service**
  - [1. Any error of a service is critical](#1-any-error-of-a-service-is-critical)
  - [2. No error, everything is fine](#2-no-error-everything-is-fine)
  - [3. Warn from the first error, critical from many](#3-warn-from-the-first-error-critical-from-many)
  - [4. With or without .service](#4-with-or-without-service)
  - [5. Errors of several services](#5-errors-of-several-services)
  - [6. All services matching a pattern](#6-all-services-matching-a-pattern)
  - [7. systemd's own messages about a service](#7-systemds-own-messages-about-a-service)
- **Priorities**
  - [8. A priority includes the more important ones](#8-a-priority-includes-the-more-important-ones)
  - [9. Only a range of priorities](#9-only-a-range-of-priorities)
  - [10. Names and numbers for priorities](#10-names-and-numbers-for-priorities)
  - [11. Only really critical entries](#11-only-really-critical-entries)
- **Identifiers, fields and text**
  - [12. By syslog identifier](#12-by-syslog-identifier)
  - [13. By any journal field](#13-by-any-journal-field)
  - [14. By process name](#14-by-process-name)
  - [15. A text in the message](#15-a-text-in-the-message)
  - [16. Regular expression](#16-regular-expression)
  - [17. Exact case](#17-exact-case)
- **Time window**
  - [18. Only the last minutes count](#18-only-the-last-minutes-count)
- **Something must be logged**
  - [19. A success message must be logged](#19-a-success-message-must-be-logged)
- **Only new entries (incremental)**
  - [20. Report each new error once](#20-report-each-new-error-once)
  - [21. Keep the alert for a while](#21-keep-the-alert-for-a-while)
  - [22. Thresholds for the new entries](#22-thresholds-for-the-new-entries)
  - [23. A damaged state file](#23-a-damaged-state-file)
- **Permissions**
  - [24. A user who may not read the system journal](#24-a-user-who-may-not-read-the-system-journal)
  - [25. Allowed through the group systemd-journal](#25-allowed-through-the-group-systemd-journal)
- **Wrong options**
  - [26. Unknown priority](#26-unknown-priority)
  - [27. A field without value](#27-a-field-without-value)
- **Checking only at certain times**
  - [28. Not during the patch window](#28-not-during-the-patch-window)

## Errors of a service

### 1. Any error of a service is critical

`--unit` selects the messages of one systemd service, `--priority err` errors and worse. Without
`-w`/`-c` every match is CRITICAL. The status line shows the newest entry.

The service `shop-api` logs *listening on port 8080* (info) and *database connection failed* (error).

```sh
check_journal --unit shop-api --priority err
```

```text
CRITICAL - 1 matching entry (unit shop-api, priority err or higher, last 15m), newest: 2026-12-23 21:55:31 sh[823] (err): database connection failed | 'entries'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 2. No error, everything is fine

Without matching entries in the time window the check is OK.

`shop-api` only logs *listening on port 8080* (info).

```sh
check_journal --unit shop-api --priority err
```

```text
OK - 0 matching entries (unit shop-api, priority err or higher, last 15m) | 'entries'=0;;0;0
```

Result: **OK** (exit code 0)

### 3. Warn from the first error, critical from many

`-w 0 -c 9`: one to nine errors are a WARNING, ten or more CRITICAL. `--list` shows the newest entries (at most 20).

`myapp` logs three errors *request N timed out*.

```sh
check_journal --identifier myapp --priority err -w 0 -c 9 --list
```

```text
WARNING - 3 matching entries (identifier myapp, priority err or higher, last 15m), newest: 2026-12-23 21:55:33 myapp[847] (err): request 3 timed out | 'entries'=3;0;9;0
2026-12-23 21:55:33 myapp[847] (err): request 3 timed out
2026-12-23 21:55:33 myapp[846] (err): request 2 timed out
2026-12-23 21:55:33 myapp[845] (err): request 1 timed out
```

Result: **WARNING** (exit code 1)

### 4. With or without .service

`--unit shop-api` and `--unit shop-api.service` are the same.

`shop-api` logs an error *disk quota exceeded*.

```sh
check_journal --unit shop-api.service --priority err
```

```text
CRITICAL - 1 matching entry (unit shop-api.service, priority err or higher, last 15m), newest: 2026-12-23 21:55:34 sh[857] (err): disk quota exceeded | 'entries'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 5. Errors of several services

Repeat `--unit`: errors of any of the services count.

`shop-web` and `shop-php` each log an error.

```sh
check_journal --unit shop-web --unit shop-php --priority err --list
```

```text
CRITICAL - 2 matching entries (unit shop-web/shop-php, priority err or higher, last 15m), newest: 2026-12-23 21:55:36 sh[871] (err): child exited on signal 11 | 'entries'=2;;0;0
2026-12-23 21:55:36 sh[871] (err): child exited on signal 11
2026-12-23 21:55:35 sh[869] (err): upstream timed out
```

Result: **CRITICAL** (exit code 2)

### 6. All services matching a pattern

`--unit` accepts wildcards, e.g. `php*-fpm` for every PHP version (`.service` may be left out
here too). Here `shop-php*-fpm` finds two services.

`shop-php81-fpm` and `shop-php83-fpm` each log an error.

```sh
check_journal --unit 'shop-php*-fpm' --priority err
```

```text
CRITICAL - 2 matching entries (unit shop-php*-fpm, priority err or higher, last 15m), newest: 2026-12-23 21:55:37 sh[885] (err): pool api: server reached max_children | 'entries'=2;;0;0
```

Result: **CRITICAL** (exit code 2)

### 7. systemd's own messages about a service

Like `journalctl --unit`, `--unit` also finds what systemd itself logs about the service, e.g.
*Failed with result 'exit-code'* when it crashes.

The service `shop-db` exits with an error code.

```sh
check_journal --unit shop-db --text 'Failed with result' --list
```

```text
CRITICAL - 1 matching entry (unit shop-db, text 'Failed with result', last 15m), newest: 2026-12-23 21:55:38 systemd[1] (warning): shop-db.service: Failed with result 'exit-code'. | 'entries'=1;;0;0
2026-12-23 21:55:38 systemd[1] (warning): shop-db.service: Failed with result 'exit-code'.
```

Result: **CRITICAL** (exit code 2)

## Priorities

### 8. A priority includes the more important ones

`--priority warning` means warnings and everything more important (err, crit, alert, emerg).
Notices and info do not count.

`myapp` logs one entry each with the priorities info, notice, warning, err and crit.

```sh
check_journal --identifier myapp --priority warning -w 5 -c 10 --list
```

```text
OK - 3 matching entries (identifier myapp, priority warning or higher, last 15m), newest: 2026-12-23 21:55:39 myapp[905] (crit): database corrupted | 'entries'=3;5;10;0
2026-12-23 21:55:39 myapp[905] (crit): database corrupted
2026-12-23 21:55:39 myapp[911] (err): query failed
2026-12-23 21:55:39 myapp[910] (warning): slow query
```

Result: **OK** (exit code 0)

### 9. Only a range of priorities

`warning..notice` counts warnings and notices, but not errors (they have their own check).

`myapp` logs a notice, a warning and an error.

```sh
check_journal --identifier myapp --priority warning..notice -w 0
```

```text
WARNING - 2 matching entries (identifier myapp, priority warning..notice, last 15m), newest: 2026-12-23 21:55:40 myapp[922] (warning): slow query | 'entries'=2;0;;0
```

Result: **WARNING** (exit code 1)

### 10. Names and numbers for priorities

Besides `err` the long forms (`error`, `critical`, `warn`) and the numbers 0–7 work: `3` is `err`.

`myapp` logs an error.

```sh
check_journal --identifier myapp --priority error
```

```text
CRITICAL - 1 matching entry (identifier myapp, priority err or higher, last 15m), newest: 2026-12-23 21:55:41 myapp[929] (err): query failed | 'entries'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

```sh
check_journal --identifier myapp --priority 3
```

```text
CRITICAL - 1 matching entry (identifier myapp, priority err or higher, last 15m), newest: 2026-12-23 21:55:41 myapp[929] (err): query failed | 'entries'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 11. Only really critical entries

`--priority crit` ignores normal errors and counts only crit, alert and emerg.

`myapp` logs an error and an alert.

```sh
check_journal --identifier myapp --priority crit
```

```text
CRITICAL - 1 matching entry (identifier myapp, priority crit or higher, last 15m), newest: 2026-12-23 21:55:42 myapp[944] (alert): replication broken | 'entries'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

## Identifiers, fields and text

### 12. By syslog identifier

`--identifier` is the program name in syslog terms, e.g. `kernel`, `sshd`, `CROND`. Messages
from scripts written with `logger -t` carry the given tag.

The backup script logs `logger -t backup -p user.err 'tape not ready'`.

```sh
check_journal --identifier backup
```

```text
CRITICAL - 1 matching entry (identifier backup, last 15m), newest: 2026-12-23 21:55:43 backup[954] (err): tape not ready | 'entries'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 13. By any journal field

`--field` matches any journal field, here a field `ORDER_STATE` that the application writes
itself. Several different options must all match.

The shop writes two entries with an extra field `ORDER_STATE` (`failed` and `shipped`).

```sh
check_journal --identifier shop --field ORDER_STATE=failed
```

```text
CRITICAL - 1 matching entry (identifier shop, ORDER_STATE=failed, last 15m), newest: 2026-12-23 21:55:44 shop[967] (err): order 4711 failed | 'entries'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 14. By process name

`--field _COMM=…` selects entries by the name of the process that wrote them, whatever identifier it used.

`logger` writes an error with the identifier `whatever`.

```sh
check_journal --field _COMM=logger --identifier whatever
```

```text
CRITICAL - 1 matching entry (identifier whatever, _COMM=logger, last 15m), newest: 2026-12-23 21:55:45 whatever[976] (err): written by logger | 'entries'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 15. A text in the message

`--text` searches the message without regard to case; repeat it for alternatives.

`sshd` logs a failed password, an invalid user and a successful login.

```sh
check_journal --identifier sshd --text 'failed password' --text 'invalid user' -w 5 -c 20
```

```text
OK - 2 matching entries (identifier sshd, text 'failed password' or 'invalid user', last 15m), newest: 2026-12-23 21:55:46 sshd[989] (notice): Invalid user admin from 10.0.0.6 | 'entries'=2;5;20;0
```

Result: **OK** (exit code 0)

### 16. Regular expression

With `--regex`, `timeout after \d+ ms` finds a timeout with any number.

`myapp` logs three entries *timeout after 50N ms* and one *timeout after a while*.

```sh
check_journal --identifier myapp --regex --text 'timeout after \d+ ms' -w 2 -c 10
```

```text
WARNING - 3 matching entries (identifier myapp, text 'timeout after \d+ ms', last 15m), newest: 2026-12-23 21:55:47 myapp[1001] (notice): timeout after 503 ms | 'entries'=3;2;10;0
```

Result: **WARNING** (exit code 1)

### 17. Exact case

`--match-case` finds `FATAL` but not `fatal`.

`myapp` logs *FATAL: out of memory* and *non-fatal retry*.

```sh
check_journal --identifier myapp --text FATAL --match-case
```

```text
CRITICAL - 1 matching entry (identifier myapp, text 'FATAL', last 15m), newest: 2026-12-23 21:55:48 myapp[1011] (notice): FATAL: out of memory | 'entries'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

## Time window

### 18. Only the last minutes count

`--since` sets the time window (default `15m`, a plain number is minutes). Older entries no
longer count, so the check turns OK by itself. Here the window is 3 seconds.

`myapp` logs an error.

```sh
check_journal --identifier myapp --since 3s
```

```text
CRITICAL - 1 matching entry (identifier myapp, last 3s), newest: 2026-12-23 21:55:49 myapp[1018] (err): query failed | 'entries'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

Wait 4s

```sh
check_journal --identifier myapp --since 3s
```

```text
OK - 0 matching entries (identifier myapp, last 3s) | 'entries'=0;;0;0
```

Result: **OK** (exit code 0)

## Something must be logged

### 19. A success message must be logged

`-c 1:` requires at least one matching entry: the backup must report success within 26 hours.

```sh
check_journal --identifier backup --text 'backup finished' --since 26h -c 1:
```

```text
CRITICAL - 0 matching entries (identifier backup, text 'backup finished', last 1d 2h) | 'entries'=0;;1:;0
```

Result: **CRITICAL** (exit code 2)

The backup finishes and logs *backup finished: 1532 files, 4.2 GB*:

```sh
check_journal --identifier backup --text 'backup finished' --since 26h -c 1:
```

```text
OK - 1 matching entry (identifier backup, text 'backup finished', last 1d 2h), newest: 2026-12-23 21:55:54 backup[1039] (notice): backup finished: 1532 files, 4.2 GB | 'entries'=1;;1:;0
```

Result: **OK** (exit code 0)

## Only new entries (incremental)

### 20. Report each new error once

With `--incremental` the check remembers the journal position and counts only entries written
since the last run. The first run reads the `--since` window.

`myapp` logs an error *first crash*.

```sh
check_journal --identifier myapp --priority err --incremental --state-file /tmp/omni/state.json
```

```text
CRITICAL - 1 new matching entry (identifier myapp, priority err or higher, first run, last 15m), newest: 2026-12-23 21:55:55 myapp[1048] (err): first crash | 'entries'=1;;0;0 'new'=1;;;0
```

Result: **CRITICAL** (exit code 2)

```sh
check_journal --identifier myapp --priority err --incremental --state-file /tmp/omni/state.json
```

```text
OK - 0 new matching entries (identifier myapp, priority err or higher, since last run) | 'entries'=0;;0;0 'new'=0;;;0
```

Result: **OK** (exit code 0)

`myapp` logs another error *second crash*:

```sh
check_journal --identifier myapp --priority err --incremental --state-file /tmp/omni/state.json
```

```text
CRITICAL - 1 new matching entry (identifier myapp, priority err or higher, since last run), newest: 2026-12-23 21:55:56 myapp[1065] (err): second crash | 'entries'=1;;0;0 'new'=1;;;0
```

Result: **CRITICAL** (exit code 2)

### 21. Keep the alert for a while

`--hold 10s` keeps counting entries of earlier runs for 10 seconds (in practice e.g. `1h`).

`myapp` logs an error.

```sh
check_journal --identifier myapp --incremental --hold 10s --state-file /tmp/omni/state.json
```

```text
CRITICAL - 1 matching entry in the last 10s (1 new) (identifier myapp, first run, last 15m), newest: 2026-12-23 21:55:57 myapp[1074] (err): crash | 'entries'=1;;0;0 'new'=1;;;0
```

Result: **CRITICAL** (exit code 2)

Run again right away: nothing new, but the entry is still held:

```sh
check_journal --identifier myapp --incremental --hold 10s --state-file /tmp/omni/state.json
```

```text
CRITICAL - 1 matching entry in the last 10s (0 new) (identifier myapp, since last run), newest: 2026-12-23 21:55:57 myapp[1074] (err): crash | 'entries'=1;;0;0 'new'=0;;;0
```

Result: **CRITICAL** (exit code 2)

Wait 11s

```sh
check_journal --identifier myapp --incremental --hold 10s --state-file /tmp/omni/state.json
```

```text
OK - 0 matching entries in the last 10s (0 new) (identifier myapp, since last run) | 'entries'=0;;0;0 'new'=0;;;0
```

Result: **OK** (exit code 0)

### 22. Thresholds for the new entries

The thresholds apply to the new entries: `-w 1 -c 4` warns from two new failed logins since the last run.

```sh
check_journal --identifier sshd --text 'Failed password' --incremental --state-file /tmp/omni/state.json -w 1 -c 4
```

```text
OK - 0 new matching entries (identifier sshd, text 'Failed password', first run, last 15m) | 'entries'=0;1;4;0 'new'=0;;;0
```

Result: **OK** (exit code 0)

Two failed logins are logged:

```sh
check_journal --identifier sshd --text 'Failed password' --incremental --state-file /tmp/omni/state.json -w 1 -c 4
```

```text
WARNING - 2 new matching entries (identifier sshd, text 'Failed password', since last run), newest: 2026-12-23 21:56:09 sshd[1105] (notice): Failed password for admin from 10.0.0.5 | 'entries'=2;1;4;0 'new'=2;;;0
```

Result: **WARNING** (exit code 1)

### 23. A damaged state file

If the journal does not accept the stored position (e.g. a damaged state file), the check does
not fail: it reads the `--since` window again, as on the first run.

`myapp` logs an error.

The state file contains a cursor the journal does not know:

```text
{"bookmark": "garbage", "held": []}
```

```sh
check_journal --identifier myapp --incremental --state-file /tmp/omni/state.json
```

```text
CRITICAL - 1 new matching entry (identifier myapp, first run, last 15m), newest: 2026-12-23 21:56:11 myapp[1115] (err): crash | 'entries'=1;;0;0 'new'=1;;;0
```

Result: **CRITICAL** (exit code 2)

## Permissions

### 24. A user who may not read the system journal

Without permission, `journalctl` silently shows a user only their own entries. The check notices
this and reports UNKNOWN instead of a false OK. Here it runs as the user `nobody`.

```sh
# as user nobody:
check_journal --priority err
```

```text
UNKNOWN - no permission to read the system journal (/var/log/journal/834b3f5e0768449099d6b1f60df487c0/system.journal); add the user running the check to the group systemd-journal
```

Result: **UNKNOWN** (exit code 3)

### 25. Allowed through the group systemd-journal

Members of the group `systemd-journal` may read the whole journal. Add the monitoring user: `usermod -aG systemd-journal nagios`.

The user `nagios` is added to the group `systemd-journal`; `myapp` logs an error.

```sh
# as user nagios:
check_journal --identifier myapp --priority err
```

```text
CRITICAL - 1 matching entry (identifier myapp, priority err or higher, last 15m), newest: 2026-12-23 21:56:12 myapp[1133] (err): query failed | 'entries'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

## Wrong options

### 26. Unknown priority

Valid priorities are `emerg`, `alert`, `crit`, `err`, `warning`, `notice`, `info`, `debug` (or 0–7).

```sh
check_journal --priority fatal
```

```text
UNKNOWN - invalid arguments: invalid value 'fatal' for '--priority <PRIORITY>': unknown priority 'fatal' (emerg, alert, crit, err, warning, notice, info, debug or 0-7)
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

### 27. A field without value

`--field` needs the form `FIELD=VALUE`.

```sh
check_journal --field _COMM
```

```text
UNKNOWN - invalid arguments: invalid value '_COMM' for '--field <FIELD=VALUE>': '_COMM' is not FIELD=VALUE
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

## Checking only at certain times

### 28. Not during the patch window

On skipped days the check reports OK without reading the journal (the scenario skips today).

`myapp` logs an error.

```sh
check_journal --identifier myapp --skip-weekday Wed
```

```text
OK - check suppressed on Wed
```

Result: **OK** (exit code 0)

