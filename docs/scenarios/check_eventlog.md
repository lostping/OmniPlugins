# check_eventlog scenarios

`check_eventlog` counts matching events in a Windows event log within a time window, for
example errors of one application in the last 15 minutes. See
[check_eventlog](../check_eventlog.md) for the full option reference.

The scenarios write their own events with the source `MyApp` (or `Backup`, `Heartbeat`) into the
Application log, so the results do not depend on other events of the machine. Message texts of
Windows components appear in the language of the system (German on the test machine).

Each scenario explains the situation, shows the command with its real output and the resulting state (exit code). Paths of the test data are shown as `C:\omni\data` (Windows) or `/tmp/omni/data` (Linux).

Tested with: Windows 1.1.3.

## Contents

- **Errors of an application**
  - [1. Any error is critical](#1-any-error-is-critical)
  - [2. No error, everything is fine](#2-no-error-everything-is-fine)
  - [3. Warn from the first error, critical from many](#3-warn-from-the-first-error-critical-from-many)
  - [4. Critical and error events together](#4-critical-and-error-events-together)
  - [5. Only warnings](#5-only-warnings)
  - [6. All levels of a source](#6-all-levels-of-a-source)
  - [7. Only the last minutes count](#7-only-the-last-minutes-count)
  - [8. A plain number means minutes](#8-a-plain-number-means-minutes)
- **Choosing the source**
  - [9. Upper and lower case of the source](#9-upper-and-lower-case-of-the-source)
  - [10. Several sources](#10-several-sources)
  - [11. Sources by wildcard](#11-sources-by-wildcard)
  - [12. Sources by part of the name](#12-sources-by-part-of-the-name)
  - [13. Sources by regular expression](#13-sources-by-regular-expression)
- **Event IDs**
  - [14. One specific event ID](#14-one-specific-event-id)
  - [15. Several IDs and ranges](#15-several-ids-and-ranges)
  - [16. Repeating --id](#16-repeating---id)
- **Searching the message text**
  - [17. A text in the message](#17-a-text-in-the-message)
  - [18. Several texts](#18-several-texts)
  - [19. Regular expression](#19-regular-expression)
  - [20. Exact case](#20-exact-case)
  - [21. Invalid regular expression](#21-invalid-regular-expression)
- **Something must be logged**
  - [22. A success message must be logged](#22-a-success-message-must-be-logged)
  - [23. A heartbeat at regular intervals](#23-a-heartbeat-at-regular-intervals)
- **Newer event channels**
  - [24. A channel of the newer event log](#24-a-channel-of-the-newer-event-log)
  - [25. A log that does not exist](#25-a-log-that-does-not-exist)
  - [26. Security log without administrator rights](#26-security-log-without-administrator-rights)
  - [27. Failed logons](#27-failed-logons)
- **Only new events (incremental)**
  - [28. Report each new error once](#28-report-each-new-error-once)
  - [29. Keep the alert for a while](#29-keep-the-alert-for-a-while)
  - [30. Thresholds for the new events](#30-thresholds-for-the-new-events)
  - [31. The log was cleared](#31-the-log-was-cleared)
- **Wrong options**
  - [32. Unknown level](#32-unknown-level)
  - [33. Invalid ID range](#33-invalid-id-range)
  - [34. --log is missing](#34---log-is-missing)
- **Checking only at certain times**
  - [35. Not during the patch day](#35-not-during-the-patch-day)
  - [36. Only during office hours](#36-only-during-office-hours)

## Errors of an application

### 1. Any error is critical

Without `-w`/`-c` every matching event is CRITICAL. The status line shows the newest matching
event, so the alert already says what happened.

`MyApp` logs an error event with ID 1000: *Database connection lost*.

```sh
check_eventlog --log Application --source MyApp --level error
```

```text
CRITICAL - 1 matching event (Application, source MyApp, level error, last 15m), newest: 2026-12-23 22:57:29 MyApp 1000 (error): Database connection lost | 'events'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 2. No error, everything is fine

If no event matches in the time window, the check is OK.

```sh
check_eventlog --log Application --source MyApp --level error
```

```text
OK - 0 matching events (Application, source MyApp, level error, last 15m) | 'events'=0;;0;0
```

Result: **OK** (exit code 0)

### 3. Warn from the first error, critical from many

`-w 0 -c 9`: one to nine errors are a WARNING, ten or more CRITICAL. `--list` shows the newest events (at most 20).

`MyApp` logs three errors *Request timed out* (ID 1001).

```sh
check_eventlog --log Application --source MyApp --level error -w 0 -c 9 --list
```

```text
WARNING - 3 matching events (Application, source MyApp, level error, last 15m), newest: 2026-12-23 22:57:30 MyApp 1001 (error): Request timed out | 'events'=3;0;9;0
2026-12-23 22:57:30 MyApp 1001 (error): Request timed out
2026-12-23 22:57:30 MyApp 1001 (error): Request timed out
2026-12-23 22:57:30 MyApp 1001 (error): Request timed out
```

Result: **WARNING** (exit code 1)

### 4. Critical and error events together

`--level critical,error` counts both levels. Most applications only write errors, Windows itself
also writes critical events (e.g. Kernel-Power 41).

`MyApp` logs an error event.

```sh
check_eventlog --log Application --source MyApp --level critical,error
```

```text
CRITICAL - 1 matching event (Application, source MyApp, level critical/error, last 15m), newest: 2026-12-23 22:57:30 MyApp 1000 (error): Service crashed | 'events'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 5. Only warnings

`--level warning` only counts warnings; the error event of the same source is ignored.

`MyApp` logs a warning (ID 2000) and an error (ID 1000).

```sh
check_eventlog --log Application --source MyApp --level warning -w 0 -c 5
```

```text
WARNING - 1 matching event (Application, source MyApp, level warning, last 15m), newest: 2026-12-23 22:57:31 MyApp 2000 (warning): Disk almost full | 'events'=1;0;5;0
```

Result: **WARNING** (exit code 1)

### 6. All levels of a source

Without `--level` every event counts, also information events.

`MyApp` logs one information, one warning and one error event.

```sh
check_eventlog --log Application --source MyApp -w 5 -c 10
```

```text
OK - 3 matching events (Application, source MyApp, last 15m), newest: 2026-12-23 22:57:31 MyApp 1000 (error): Failed | 'events'=3;5;10;0
```

Result: **OK** (exit code 0)

### 7. Only the last minutes count

`--since` sets the time window (default `15m`). Older events no longer count, so the check turns
OK by itself once the error is old enough. Here the window is only 3 seconds.

`MyApp` logs an error event.

```sh
check_eventlog --log Application --source MyApp --since 3s
```

```text
CRITICAL - 1 matching event (Application, source MyApp, last 3s), newest: 2026-12-23 22:57:32 MyApp 1000 (error): Service crashed | 'events'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

Wait 4s

```sh
check_eventlog --log Application --source MyApp --since 3s
```

```text
OK - 0 matching events (Application, source MyApp, last 3s) | 'events'=0;;0;0
```

Result: **OK** (exit code 0)

### 8. A plain number means minutes

`--since 60` is the same as `--since 60m`, i.e. one hour.

`MyApp` logs an error event.

```sh
check_eventlog --log Application --source MyApp --since 60
```

```text
CRITICAL - 1 matching event (Application, source MyApp, last 1h), newest: 2026-12-23 22:57:36 MyApp 1000 (error): Service crashed | 'events'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

## Choosing the source

### 9. Upper and lower case of the source

The source name is compared exactly, but without regard to case: `myapp` finds `MyApp`.

`MyApp` logs an error event.

```sh
check_eventlog --log Application --source myapp
```

```text
CRITICAL - 1 matching event (Application, source myapp, last 15m), newest: 2026-12-23 22:57:37 MyApp 1000 (error): Failed | 'events'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 10. Several sources

Repeat `--source` for several sources; an event of any of them counts.

`MyApp` and `MyWorker` each log an error event.

```sh
check_eventlog --log Application --source MyApp --source MyWorker --list
```

```text
CRITICAL - 2 matching events (Application, source MyApp/MyWorker, last 15m), newest: 2026-12-23 22:57:37 MyWorker 1000 (error): Worker failed | 'events'=2;;0;0
2026-12-23 22:57:37 MyWorker 1000 (error): Worker failed
2026-12-23 22:57:37 MyApp 1000 (error): Failed
```

Result: **CRITICAL** (exit code 2)

### 11. Sources by wildcard

`--source-match glob` allows `*` and `?`, e.g. for named instances like `MSSQL$SALES`. Here
`My*` finds `MyApp` and `MyWorker`.

`MyApp` and `MyWorker` each log an error event.

```sh
check_eventlog --log Application --source 'My*' --source-match glob
```

```text
CRITICAL - 2 matching events (Application, source My*, last 15m), newest: 2026-12-23 22:57:37 MyWorker 1000 (error): Worker failed | 'events'=2;;0;0
```

Result: **CRITICAL** (exit code 2)

### 12. Sources by part of the name

`--source-match substring` finds every source whose name contains the text.

`MyWorker` logs an error event.

```sh
check_eventlog --log Application --source 'Worker' --source-match substring
```

```text
CRITICAL - 1 matching event (Application, source Worker, last 15m), newest: 2026-12-23 22:57:38 MyWorker 1000 (error): Worker failed | 'events'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 13. Sources by regular expression

`--source-match regex` treats `--source` as a regular expression.

`MyApp` and `MyWorker` each log an error event.

```sh
check_eventlog --log Application --source '^My(App|Worker)$' --source-match regex
```

```text
CRITICAL - 2 matching events (Application, source ^My(App¦Worker)$, last 15m), newest: 2026-12-23 22:57:38 MyWorker 1000 (error): Worker failed | 'events'=2;;0;0
```

Result: **CRITICAL** (exit code 2)

## Event IDs

### 14. One specific event ID

`--id 1205` only counts events with this ID (in SQL Server: a deadlock).

`MyApp` logs an error with ID 1205 and one with ID 1000.

```sh
check_eventlog --log Application --source MyApp --id 1205
```

```text
CRITICAL - 1 matching event (Application, source MyApp, id 1205, last 15m), newest: 2026-12-23 22:57:39 MyApp 1205 (error): Transaction was deadlocked | 'events'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 15. Several IDs and ranges

`--id 1000-1002,1205` counts the IDs 1000, 1001, 1002 and 1205. ID 1500 is not included.

`MyApp` logs errors with the IDs 1000, 1002, 1205 and 1500.

```sh
check_eventlog --log Application --source MyApp --id 1000-1002,1205 --list
```

```text
CRITICAL - 3 matching events (Application, source MyApp, id 1000-1002,1205, last 15m), newest: 2026-12-23 22:57:39 MyApp 1205 (error): Error 1205 | 'events'=3;;0;0
2026-12-23 22:57:39 MyApp 1205 (error): Error 1205
2026-12-23 22:57:39 MyApp 1002 (error): Error 1002
2026-12-23 22:57:39 MyApp 1000 (error): Error 1000
```

Result: **CRITICAL** (exit code 2)

### 16. Repeating --id

`--id` can also be repeated instead of a comma list.

`MyApp` logs errors with the IDs 6008, 41 and 7.

```sh
check_eventlog --log Application --source MyApp --id 6008 --id 41
```

```text
CRITICAL - 2 matching events (Application, source MyApp, id 6008,41, last 15m), newest: 2026-12-23 22:57:40 MyApp 41 (error): Error 41 | 'events'=2;;0;0
```

Result: **CRITICAL** (exit code 2)

## Searching the message text

### 17. A text in the message

`--text` searches the message of the event, without regard to case.

`MyApp` logs a deadlock error and a login error.

```sh
check_eventlog --log Application --source MyApp --text deadlocked
```

```text
CRITICAL - 1 matching event (Application, source MyApp, text 'deadlocked', last 15m), newest: 2026-12-23 22:57:40 MyApp 1000 (error): Transaction (Process ID 61) was DEADLOCKED on lock resources | 'events'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 18. Several texts

Repeat `--text`: an event matches if its message contains any of the texts.

`MyApp` logs three warnings: *The disk is full*, *Volume D: is low on disk space*, *Backup slow*.

```sh
check_eventlog --log Application --source MyApp --text 'disk is full' --text 'low on disk space'
```

```text
CRITICAL - 2 matching events (Application, source MyApp, text 'disk is full' or 'low on disk space', last 15m), newest: 2026-12-23 22:57:40 MyApp 2001 (warning): Volume D: is low on disk space | 'events'=2;;0;0
```

Result: **CRITICAL** (exit code 2)

### 19. Regular expression

With `--regex`, `timeout after \d+ ms` finds a timeout with any number.

`MyApp` logs three warnings *timeout after 5000 ms* and one *timeout after a while*.

```sh
check_eventlog --log Application --source MyApp --regex --text 'timeout after \d+ ms' -w 2 -c 10
```

```text
WARNING - 3 matching events (Application, source MyApp, text 'timeout after \d+ ms', last 15m), newest: 2026-12-23 22:57:41 MyApp 2000 (warning): timeout after 5000 ms | 'events'=3;2;10;0
```

Result: **WARNING** (exit code 1)

### 20. Exact case

`--match-case` finds `FATAL` but not `fatal`.

`MyApp` logs *FATAL: out of memory* and *non-fatal retry*.

```sh
check_eventlog --log Application --source MyApp --text FATAL
```

```text
CRITICAL - 2 matching events (Application, source MyApp, text 'FATAL', last 15m), newest: 2026-12-23 22:57:41 MyApp 1000 (error): non-fatal retry | 'events'=2;;0;0
```

Result: **CRITICAL** (exit code 2)

```sh
check_eventlog --log Application --source MyApp --text FATAL --match-case
```

```text
CRITICAL - 1 matching event (Application, source MyApp, text 'FATAL', last 15m), newest: 2026-12-23 22:57:41 MyApp 1000 (error): FATAL: out of memory | 'events'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 21. Invalid regular expression

An invalid expression is a configuration error: UNKNOWN.

```sh
check_eventlog --log Application --regex --text '(unclosed'
```

```text
UNKNOWN - invalid regex '(unclosed': regex parse error:     (unclosed     ^ error: unclosed group
```

Result: **UNKNOWN** (exit code 3)

## Something must be logged

### 22. A success message must be logged

`-c 1:` requires at least one matching event. The backup software must report success within
26 hours; as long as there is no such event, the check is CRITICAL.

```sh
check_eventlog --log Application --source Backup --text Success --since 26h -c 1:
```

```text
CRITICAL - 0 matching events (Application, source Backup, text 'Success', last 1d 2h) | 'events'=0;;1:;0
```

Result: **CRITICAL** (exit code 2)

The backup finishes and logs *Job Nightly finished with Success*:

```sh
check_eventlog --log Application --source Backup --text Success --since 26h -c 1:
```

```text
OK - 1 matching event (Application, source Backup, text 'Success', last 1d 2h), newest: 2026-12-23 22:57:42 Backup 190 (information): Job Nightly finished with Success | 'events'=1;;1:;0
```

Result: **OK** (exit code 0)

### 23. A heartbeat at regular intervals

A program logs a heartbeat every 5 minutes, so there should be three in 15 minutes. `-c 2:`
requires at least two: one missed heartbeat is tolerated, two missed ones are CRITICAL.

`Heartbeat` logs one heartbeat:

```sh
check_eventlog --log Application --source Heartbeat --level information --since 15m -c 2:
```

```text
CRITICAL - 1 matching event (Application, source Heartbeat, level information, last 15m), newest: 2026-12-23 22:57:42 Heartbeat 1 (information): alive | 'events'=1;;2:;0
```

Result: **CRITICAL** (exit code 2)

The next heartbeat arrives:

```sh
check_eventlog --log Application --source Heartbeat --level information --since 15m -c 2:
```

```text
OK - 2 matching events (Application, source Heartbeat, level information, last 15m), newest: 2026-12-23 22:57:43 Heartbeat 1 (information): alive | 'events'=2;;2:;0
```

Result: **OK** (exit code 0)

## Newer event channels

### 24. A channel of the newer event log

Besides the classic logs, the newer channels like `Microsoft-Windows-PowerShell/Operational`
work too. Every start of PowerShell logs event 40961 there; the scenario starts PowerShell once.

PowerShell is started (it logs event 40961 *PowerShell console is starting up*).

```sh
check_eventlog --log Microsoft-Windows-PowerShell/Operational --id 40961 --since 1m -c 1:
```

```text
OK - 32 matching events (Microsoft-Windows-PowerShell/Operational, id 40961, last 1m), newest: 2026-12-23 22:57:42 Microsoft-Windows-PowerShell 40961 (information): PowerShell-Konsole wird gestartet. | 'events'=32;;1:;0
```

Result: **OK** (exit code 0)

### 25. A log that does not exist

A misspelled log name is UNKNOWN, not OK: otherwise a typo would hide every error.

```sh
check_eventlog --log Aplication --level error
```

```text
UNKNOWN - event log 'Aplication' not found
```

Result: **UNKNOWN** (exit code 3)

### 26. Security log without administrator rights

The Security log can only be read by administrators or LocalSystem (the Icinga agent runs as
LocalSystem). Run by a normal user, the check reports UNKNOWN.

```sh
check_eventlog --log Security --level audit-failure --id 4625
```

```text
UNKNOWN - access to event log 'Security' denied
```

Result: **UNKNOWN** (exit code 3)

### 27. Failed logons

Failed logons are event 4625 with the level "audit failure" in the Security log.
`-w 5 -c 20`: more than 5 failed logons in 15 minutes are a WARNING, more than 20 CRITICAL
(a brute-force attempt).

> **Not tested automatically:** reading the Security log needs administrator rights, and failed logons cannot be produced safely in an automated test.

```sh
check_eventlog --log Security --level audit-failure --id 4625 -w 5 -c 20
```

Result: **WARNING** (exit code 1)

## Only new events (incremental)

### 28. Report each new error once

With `--incremental` the check remembers the newest event it has seen and counts only events
logged since the last run. The first run reads the `--since` window.

`MyApp` logs an error *First crash*.

```sh
check_eventlog --log Application --source MyApp --level error --incremental --state-file C:\omni\state.json
```

```text
CRITICAL - 1 new matching event (Application, source MyApp, level error, first run, last 15m), newest: 2026-12-23 22:57:44 MyApp 1000 (error): First crash | 'events'=1;;0;0 'new'=1;;;0
```

Result: **CRITICAL** (exit code 2)

```sh
check_eventlog --log Application --source MyApp --level error --incremental --state-file C:\omni\state.json
```

```text
OK - 0 new matching events (Application, source MyApp, level error, since last run) | 'events'=0;;0;0 'new'=0;;;0
```

Result: **OK** (exit code 0)

`MyApp` logs another error *Second crash*:

```sh
check_eventlog --log Application --source MyApp --level error --incremental --state-file C:\omni\state.json
```

```text
CRITICAL - 1 new matching event (Application, source MyApp, level error, since last run), newest: 2026-12-23 22:57:44 MyApp 1000 (error): Second crash | 'events'=1;;0;0 'new'=1;;;0
```

Result: **CRITICAL** (exit code 2)

### 29. Keep the alert for a while

`--hold 10s` keeps counting events of earlier runs for 10 seconds (in practice e.g. `1h`).

`MyApp` logs an error.

```sh
check_eventlog --log Application --source MyApp --incremental --hold 10s --state-file C:\omni\state.json
```

```text
CRITICAL - 1 matching event in the last 10s (1 new) (Application, source MyApp, first run, last 15m), newest: 2026-12-23 22:57:45 MyApp 1000 (error): Crash | 'events'=1;;0;0 'new'=1;;;0
```

Result: **CRITICAL** (exit code 2)

Run again right away: nothing new, but the event is still held:

```sh
check_eventlog --log Application --source MyApp --incremental --hold 10s --state-file C:\omni\state.json
```

```text
CRITICAL - 1 matching event in the last 10s (0 new) (Application, source MyApp, since last run), newest: 2026-12-23 22:57:45 MyApp 1000 (error): Crash | 'events'=1;;0;0 'new'=0;;;0
```

Result: **CRITICAL** (exit code 2)

Wait 11s

```sh
check_eventlog --log Application --source MyApp --incremental --hold 10s --state-file C:\omni\state.json
```

```text
OK - 0 matching events in the last 10s (0 new) (Application, source MyApp, since last run) | 'events'=0;;0;0 'new'=0;;;0
```

Result: **OK** (exit code 0)

### 30. Thresholds for the new events

The thresholds apply to the new events: `-w 1 -c 4` warns from two new errors since the last run.

```sh
check_eventlog --log Application --source MyApp --incremental --state-file C:\omni\state.json -w 1 -c 4
```

```text
OK - 0 new matching events (Application, source MyApp, first run, last 15m) | 'events'=0;1;4;0 'new'=0;;;0
```

Result: **OK** (exit code 0)

`MyApp` logs two errors:

```sh
check_eventlog --log Application --source MyApp --incremental --state-file C:\omni\state.json -w 1 -c 4
```

```text
WARNING - 2 new matching events (Application, source MyApp, since last run), newest: 2026-12-23 22:57:56 MyApp 1000 (error): Crash | 'events'=2;1;4;0 'new'=2;;;0
```

Result: **WARNING** (exit code 1)

### 31. The log was cleared

When a log is cleared, the record numbers start again from 1. The check notices that its
bookmark is higher than the newest record and reads the `--since` window again, so no event is
missed.

> **Not tested automatically:** clearing an event log needs administrator rights.

```sh
check_eventlog --log Application --source MyApp --incremental
```

Result: **OK** (exit code 0)

## Wrong options

### 32. Unknown level

Valid levels are `critical`, `error`, `warning`, `information`, `verbose`, `audit-failure` and `audit-success`.

```sh
check_eventlog --log Application --level fatal
```

```text
UNKNOWN - invalid arguments: invalid value 'fatal' for '--level <LEVELS>'
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

### 33. Invalid ID range

In `5-2` the start is larger than the end.

```sh
check_eventlog --log Application --id 5-2
```

```text
UNKNOWN - invalid arguments: invalid value '5-2' for '--id <IDS>': invalid ID range '5-2'
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

### 34. --log is missing

The log must always be named.

```sh
check_eventlog --level error
```

```text
UNKNOWN - invalid arguments: the following required arguments were not provided:
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

## Checking only at certain times

### 35. Not during the patch day

During the patch window errors are expected. `--skip-weekday` suppresses the check on that day (the scenario uses today).

`MyApp` logs an error.

```sh
check_eventlog --log Application --source MyApp --skip-weekday Wed
```

```text
OK - check suppressed on Wed
```

Result: **OK** (exit code 0)

### 36. Only during office hours

Outside the time window the check reports OK without reading the log.

`MyApp` logs an error.

```sh
check_eventlog --log Application --source MyApp --only-between 19:57-21:57
```

```text
OK - check suppressed outside of 19:57-21:57
```

Result: **OK** (exit code 0)

```sh
check_eventlog --log Application --source MyApp --only-between 21:57-23:57
```

```text
CRITICAL - 1 matching event (Application, source MyApp, last 15m), newest: 2026-12-23 22:57:57 MyApp 1000 (error): Failed | 'events'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

