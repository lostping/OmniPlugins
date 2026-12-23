# check_eventlog

Count matching events in a Windows event log. Platform: Windows.

Tested examples with real outputs: [check_eventlog scenarios](scenarios/check_eventlog.md).

Uses the Windows Event Log API, so the classic logs (System, Application, Security) and
the newer channels (`Microsoft-Windows-*/Operational`) both work. The number of matching
events in the time window is checked against `-w`/`-c`. **Without `-w`/`-c` every matching
event is CRITICAL** (same as `-c 0`). The newest match is shown in the status line.

## Options

| Option | Meaning |
|---|---|
| `-L, --log LOG` | Event log / channel, e.g. `System`, `Application`, `Microsoft-Windows-TaskScheduler/Operational` (required) |
| `-s, --source SOURCE` | Event source (provider); repeat for several |
| `--source-match exact\|substring\|regex\|glob` | How `--source` is matched; default `exact` (case-insensitive) |
| `--level LEVELS` | Comma separated: `critical`, `error`, `warning`, `information`, `verbose`, `audit-failure`, `audit-success` |
| `-i, --id IDS` | Event IDs and ranges: `1000,1001,2000-2010`; repeatable |
| `-T, --text TEXT` | Text in the message; repeat for several (any of them matches) |
| `--regex` | `--text` are regular expressions |
| `--match-case` | Case-sensitive text search |
| `--since DURATION` | Time window back from now; default `15m`, plain number = minutes |
| `-l, --list` | List the newest matching events (max. 20) |
| `--incremental` | Count only events new since the last run (see [incremental mode](incremental.md)) |
| `--hold DURATION` | With `--incremental`: events of earlier runs within this time count too |
| `--state-file FILE` | With `--incremental`: state file instead of the default one |

Plus the [shared options](options.md#options-shared-by-all-checks).

`information` includes level 0 ("log always"), as the Event Viewer shows it. The audit events
of the Security log also have level 0, but like in the Event Viewer they are not
`information`: select them with `audit-failure` or `audit-success`.

## Examples

### Errors in the classic logs

```sh
# any critical or error event in the System log within 15 minutes
check_eventlog --log System --level critical,error

# the same for the last hour, warn from 1, critical from 10, list them
check_eventlog --log System --level critical,error --since 1h -w 0 -c 9 --list

# application errors of one source
check_eventlog --log Application --source MSSQLSERVER --level error

# several sources
check_eventlog --log Application --source 'Application Error' --source 'Windows Error Reporting' --since 1h

# all sources starting with "MSSQL" (named instances)
check_eventlog --log Application --source 'MSSQL*' --source-match glob --level error,critical
```

### Specific event IDs

```sh
# SQL Server deadlock / scheduler messages
check_eventlog --log Application --source 'MSSQL*' --source-match glob --id 1205,17883,17884 --since 1h

# unexpected shutdowns (6008) and Kernel-Power 41 in the last day
check_eventlog --log System --id 6008,41 --since 1d

# ID range
check_eventlog --log System --source Disk --id 7,11,51,153 --since 1h
check_eventlog --log Application --id 1000-1002 --since 30m

# failed logons in the Security log: warn above 5, critical above 20 in 15 minutes
check_eventlog --log Security --level audit-failure --id 4625 -w 5 -c 20

# account lockouts
check_eventlog --log Security --id 4740 --since 1h
```

### Text search

```sh
# a text anywhere in the message
check_eventlog --log Application --text 'deadlock' --since 1h

# several texts: any of them counts
check_eventlog --log System --text 'disk is full' --text 'low on disk space' --since 1h

# regular expression
check_eventlog --log Application --source MyApp --regex --text 'timeout after \d+ ms' -w 2 -c 10

# case-sensitive
check_eventlog --log Application --source MyApp --text 'FATAL' --match-case
```

### Alive checks (something must be logged)

```sh
# the backup software must report success within the last 26 hours
check_eventlog --log Application --source 'Veeam Backup' --text 'Success' --since 26h -c 1:

# the task scheduler must have started tasks in the last hour
check_eventlog --log Microsoft-Windows-TaskScheduler/Operational --id 100 --since 1h -c 1:

# a heartbeat information event every 5 minutes: at least 2 in 15 minutes
check_eventlog --log Application --source MyAppHeartbeat --level information --since 15m -c 2:
```

### Newer channels

```sh
# PowerShell script block warnings
check_eventlog --log Microsoft-Windows-PowerShell/Operational --level warning --since 1h

# failed tasks of the task scheduler
check_eventlog --log Microsoft-Windows-TaskScheduler/Operational --id 101,103,201 --since 1h

# Windows Defender detections
check_eventlog --log 'Microsoft-Windows-Windows Defender/Operational' --id 1116,1117 --since 1d
```

### Only new events (incremental)

```sh
# each new critical/error event in the System log alerts once
check_eventlog --log System --level critical,error --incremental

# ... and keeps the service CRITICAL for an hour
check_eventlog --log System --level critical,error --incremental --hold 1h

# failed logons since the last run: warn from 5, critical from 20
check_eventlog --log Security --level audit-failure --id 4625 --incremental -w 4 -c 19

# first run reads at most one day back, own state file
check_eventlog --log Application --source 'MSSQL*' --source-match glob --level error --incremental --since 1d --state-file 'D:\monitoring\state\mssql.json'
```

### Time restrictions

```sh
# do not alert during the Sunday patch window
check_eventlog --log System --level critical,error --skip-weekday Sun

# only office hours
check_eventlog --log Application --source MyApp --level error --only-between 07:00-19:00
```

## Performance data

`events` – number of matching events, with the thresholds. With `--incremental` also
`new` – events new in this run (`events` then includes the held ones).

## Notes

- The Security log needs administrator rights or LocalSystem (the Icinga agent runs as LocalSystem).
- If the message text of a source cannot be resolved (missing message DLL), the raw event
  data is shown and searched instead.
- Only numbers (levels, IDs, time window, record ID) go into the event query; sources and
  texts are compared in the check itself.
- With `--incremental` the bookmark is the `EventRecordID` of the newest event in the log.
  A cleared log starts its record IDs again; the check notices that (bookmark above the
  newest record) and reads the `--since` window again.
