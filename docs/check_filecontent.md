# check_filecontent

Search files for text and count the matching lines.
Platforms: Windows, Linux, macOS.

Tested examples with real outputs: [check_filecontent scenarios](scenarios/check_filecontent.md).

The files are read line by line (large files are fine). The number of **matching lines**
over all files is checked against `-w`/`-c`. **Without `-w`/`-c` every match is CRITICAL**
(same as `-c 0`).

## Options

| Option | Meaning |
|---|---|
| `-T, --text TEXT` | Text to search; repeat for several – a line matches if it contains **any** of them (required) |
| `--regex` | The texts are regular expressions |
| `--match-case` | Case-sensitive text search (default: case-insensitive) |
| `--encoding auto\|utf8\|utf16le\|utf16be\|latin1` | Encoding; `auto` detects UTF-8/UTF-16 byte order marks and UTF-16 without BOM |

File selection is the same as in [check_file](check_file.md): `-p/--path`,
`-n/--name`, `-r/--recursive`, `--max-depth`, `--older-than`, `--newer-than`,
`--larger-than`, `--smaller-than`, `--on-day`, `--time`, `--day-offset`, `--missing-ok`,
`--on-error`, `--case-sensitive` (file names), plus the
[shared options](options.md#options-shared-by-all-checks).

| Option | Meaning |
|---|---|
| `--incremental` | Count only lines added since the last run (see [incremental mode](incremental.md)) |
| `--hold DURATION` | With `--incremental`: matches of earlier runs within this time count too |
| `--state-file FILE` | With `--incremental`: state file instead of the default one |

Up to 100 matching lines are shown in the long output as `file:line: text`.

## Examples

### Error messages in logs

```sh
# any "Fatal error" in any log file is CRITICAL
check_filecontent --path /var/log/myapp --name '*.log' --text 'Fatal error'

# several texts: any of them counts
check_filecontent --path 'D:\app\logs' --name '*.log' -T 'Fatal error' -T 'Access violation' -T 'Out of memory'

# warn from the first match, critical from 10 matches
check_filecontent --path /var/log/myapp --name '*.log' --text error -w 0 -c 9

# only files changed in the last hour
check_filecontent --path /var/log/myapp --name '*.log' --newer-than 1h --text exception

# only today's files (like the legacy FileContentCheck)
check_filecontent --path 'D:\app\logs' --on-day --text 'Fatal error'

# yesterday's files
check_filecontent --path 'D:\app\logs' --on-day --day-offset -1 --text 'Fatal error'

# today's dated log file
check_filecontent --path 'D:\app\logs' --name 'app_{yyyy-MM-dd}.log' --text 'Fatal error'
```

### Success messages (alive check)

```sh
# today's job log must contain "completed successfully" at least once
check_filecontent --path /var/log/jobs --name 'job_{yyyy-MM-dd}.log' --text 'completed successfully' -c 1:

# the nightly export must have finished in the last 26 hours
check_filecontent --path /data/export --name 'export.log' --newer-than 26h --text 'Export finished' -c 1:

# exactly one "started" line in today's log
check_filecontent --path /var/log/jobs --on-day --text 'job started' -c 1:1
```

### Regular expressions and case

```sh
# error codes like "ERR;1234" at the start of a line
check_filecontent --path /data/in --name '*.csv' --regex --text '^ERR;\d+' -w 0 -c 10

# HTTP 5xx in an access log
check_filecontent --path /var/log/nginx --name 'access.log' --regex --text '" 5\d\d ' -w 10 -c 100

# exact case: "ERROR" but not "error"
check_filecontent --path /var/log/myapp --text ERROR --match-case

# two words in any order on one line
check_filecontent --path /var/log/myapp --regex --text '(?i)(disk.*full|full.*disk)'
```

### Encodings and file selection

```sh
# UTF-16 logs from Windows programs are detected automatically
check_filecontent --path 'C:\ProgramData\Vendor\Logs' --text 'Fehler'

# old programs writing Windows-1252/Latin-1
check_filecontent --path 'D:\legacy\log' --encoding latin1 --text 'Größe überschritten'

# search all subdirectories, only files below 50 MB
check_filecontent --path /var/log --name '*.log' --recursive --smaller-than 50MB --text 'segfault'

# directory may be missing (application not installed everywhere)
check_filecontent --path /opt/optional/logs --missing-ok --text error
```

### Only new lines (incremental)

```sh
# each new "Fatal error" alerts once, even if the log is never rotated
check_filecontent --path /var/log/myapp --name '*.log' --text 'Fatal error' --incremental

# ... and keeps the service CRITICAL for an hour
check_filecontent --path /var/log/myapp --name '*.log' --text 'Fatal error' --incremental --hold 1h

# daily log files: a new file is read from its start
check_filecontent --path 'D:\app\logs' --name 'app_{yyyy-MM-dd}.log' --text 'Exception' --incremental -w 0 -c 9
```

### Time restrictions

```sh
# only during business hours
check_filecontent --path /var/log/myapp --text 'Fatal error' --only-between 06:00-22:00

# not on Sundays (maintenance)
check_filecontent --path /var/log/myapp --text 'connection lost' --skip-weekday Sun
```

## Performance data

| Label | Meaning |
|---|---|
| `lines` | matching lines (with thresholds); with `--incremental` new plus held ones |
| `new` | only with `--incremental`: lines new in this run |
| `files_matched` | files with at least one match |
| `files_searched` | files searched |
| `errors` | only if files could not be read |

## Notes

- `--text` is matched against each line; a line break inside the searched text cannot match.
- Invalid bytes in UTF-8 files are replaced and do not stop the search.
- `-t` is the timeout; the short option for the text is `-T`.
- With `--incremental` the check stores per file the position after the last complete line
  and a fingerprint of the first 1 KiB. A file that got smaller (truncated, `copytruncate`)
  or whose first bytes changed (rotated: a new file under the same name) is read from the
  start. A last line without line break is counted once it is complete. Bookmarks of files
  that no longer exist are dropped.
