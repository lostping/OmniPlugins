# check_filecontent scenarios

`check_filecontent` searches files for text and counts the matching lines, for example error
messages in log files or a success message of a nightly job. See
[check_filecontent](../check_filecontent.md) for the full option reference.

The scenarios were run on Windows. Linux behaves the same; the differences are shown in
[Linux specifics](#linux-specifics).

Each scenario explains the situation, shows the command with its real output and the resulting state (exit code). Paths of the test data are shown as `C:\omni\data` (Windows) or `/tmp/omni/data` (Linux).

Tested with: Windows 1.1.3, Linux 1.1.3.

## Contents

- **Finding error messages**
  - [1. Any match is critical](#1-any-match-is-critical)
  - [2. Nothing found](#2-nothing-found)
  - [3. Upper and lower case do not matter](#3-upper-and-lower-case-do-not-matter)
  - [4. Several texts at once](#4-several-texts-at-once)
  - [5. Warn at the first match, critical from many](#5-warn-at-the-first-match-critical-from-many)
  - [6. Tolerate a few matches](#6-tolerate-a-few-matches)
  - [7. Very many matches](#7-very-many-matches)
  - [8. Search subfolders too](#8-search-subfolders-too)
- **Success messages (alive checks)**
  - [9. A success message must be there](#9-a-success-message-must-be-there)
  - [10. The job must have started exactly once](#10-the-job-must-have-started-exactly-once)
  - [11. The success message must be recent](#11-the-success-message-must-be-recent)
- **Exact case and regular expressions**
  - [12. Exact case](#12-exact-case)
  - [13. Pattern at the start of a line](#13-pattern-at-the-start-of-a-line)
  - [14. HTTP server errors in an access log](#14-http-server-errors-in-an-access-log)
  - [15. Two words in any order](#15-two-words-in-any-order)
  - [16. Special characters without --regex](#16-special-characters-without---regex)
  - [17. Invalid regular expression](#17-invalid-regular-expression)
- **File encodings**
  - [18. UTF-16 log files from Windows programs](#18-utf-16-log-files-from-windows-programs)
  - [19. UTF-16 without byte order mark](#19-utf-16-without-byte-order-mark)
  - [20. UTF-16 big endian](#20-utf-16-big-endian)
  - [21. UTF-8 with byte order mark](#21-utf-8-with-byte-order-mark)
  - [22. Old programs writing Latin-1](#22-old-programs-writing-latin-1)
  - [23. Broken characters in a UTF-8 file](#23-broken-characters-in-a-utf-8-file)
- **Choosing the files**
  - [24. Only recently changed files](#24-only-recently-changed-files)
  - [25. Only today's files](#25-only-todays-files)
  - [26. Today's dated log file](#26-todays-dated-log-file)
  - [27. Skip huge files](#27-skip-huge-files)
  - [28. The log folder is missing](#28-the-log-folder-is-missing)
  - [29. No file to search](#29-no-file-to-search)
- **Only new lines (incremental)**
  - [30. Report each new error once](#30-report-each-new-error-once)
  - [31. Keep the alert for a while](#31-keep-the-alert-for-a-while)
  - [32. Log emptied and written again](#32-log-emptied-and-written-again)
  - [33. Log rotated: a new file under the same name](#33-log-rotated-a-new-file-under-the-same-name)
  - [34. A line that is still being written](#34-a-line-that-is-still-being-written)
  - [35. A new daily log file](#35-a-new-daily-log-file)
- **Wrong options**
  - [36. --text is missing](#36---text-is-missing)
  - [37. -t is the timeout, -T the text](#37--t-is-the-timeout--t-the-text)
  - [38. Unknown encoding](#38-unknown-encoding)
- **Checking only at certain times**
  - [39. Not on maintenance days](#39-not-on-maintenance-days)
  - [40. Only during business hours](#40-only-during-business-hours)
- **Linux specifics**
  - [41. A log file without read permission](#41-a-log-file-without-read-permission)
  - [42. Windows line endings](#42-windows-line-endings)
  - [43. Log file behind a symbolic link](#43-log-file-behind-a-symbolic-link)

## Test data

- **logs**: a log folder with `app.log` (5 lines: one `ERROR disk full`, one `error timeout`, one
`Fatal error: crash`), `worker.log` (one `Fatal error: out of memory`, written 3 hours ago) and
`readme.txt` (contains the word "error" in a sentence, 3 days old).

## Finding error messages

### 1. Any match is critical

Without `-w`/`-c` every matching line is CRITICAL. This is the simplest form: "if this text
appears, something is wrong". The matching lines are listed below the status line as
`file:line: text`.

Test data: **logs** (see [Test data](#test-data)).

```sh
check_filecontent --path C:\omni\data --name '*.log' --text 'Fatal error'
```

```text
CRITICAL - 2 matching lines in 2 of 2 files ('Fatal error' in C:\omni\data\*.log) | 'lines'=2;;0;0 'files_matched'=2;;;0 'files_searched'=2;;;0
C:\omni\data\app.log:5: 2026-03-07 08:20:00 Fatal error: crash in module billing
C:\omni\data\worker.log:2: 2026-03-07 05:10:00 Fatal error: out of memory
```

Result: **CRITICAL** (exit code 2)

### 2. Nothing found

If no line contains the text, the check is OK.

Test data: **logs** (see [Test data](#test-data)).

```sh
check_filecontent --path C:\omni\data --name '*.log' --text 'Access violation'
```

```text
OK - 0 matching lines in 0 of 2 files ('Access violation' in C:\omni\data\*.log) | 'lines'=0;;0;0 'files_matched'=0;;;0 'files_searched'=2;;;0
```

Result: **OK** (exit code 0)

### 3. Upper and lower case do not matter

By default the search ignores case: `error` finds `ERROR`, `error` and `Fatal error`. Note that
all files are searched when `--name` is not given, so the readme counts as well.

Test data: **logs** (see [Test data](#test-data)).

```sh
check_filecontent --path C:\omni\data --text error
```

```text
CRITICAL - 5 matching lines in 3 of 3 files ('error' in C:\omni\data\*) | 'lines'=5;;0;0 'files_matched'=3;;;0 'files_searched'=3;;;0
C:\omni\data\app.log:2: 2026-03-07 08:15:12 ERROR disk full on D:
C:\omni\data\app.log:4: 2026-03-07 08:16:40 error timeout talking to db01
C:\omni\data\app.log:5: 2026-03-07 08:20:00 Fatal error: crash in module billing
C:\omni\data\readme.txt:1: In case of an error, call the hotline.
C:\omni\data\worker.log:2: 2026-03-07 05:10:00 Fatal error: out of memory
```

Result: **CRITICAL** (exit code 2)

### 4. Several texts at once

Repeat `-T` for several texts. A line matches if it contains any of them.

Test data: **logs** (see [Test data](#test-data)).

```sh
check_filecontent --path C:\omni\data --name '*.log' -T 'disk full' -T 'out of memory' -T 'Access violation'
```

```text
CRITICAL - 2 matching lines in 2 of 2 files ('disk full' or 'out of memory' or 'Access violation' in C:\omni\data\*.log) | 'lines'=2;;0;0 'files_matched'=2;;;0 'files_searched'=2;;;0
C:\omni\data\app.log:2: 2026-03-07 08:15:12 ERROR disk full on D:
C:\omni\data\worker.log:2: 2026-03-07 05:10:00 Fatal error: out of memory
```

Result: **CRITICAL** (exit code 2)

### 5. Warn at the first match, critical from many

`-w 0 -c 9`: one to nine matching lines are a WARNING, ten or more are CRITICAL. The four
matching lines in the logs lead to a WARNING.

Test data: **logs** (see [Test data](#test-data)).

```sh
check_filecontent --path C:\omni\data --name '*.log' --text error -w 0 -c 9
```

```text
WARNING - 4 matching lines in 2 of 2 files ('error' in C:\omni\data\*.log) | 'lines'=4;0;9;0 'files_matched'=2;;;0 'files_searched'=2;;;0
C:\omni\data\app.log:2: 2026-03-07 08:15:12 ERROR disk full on D:
C:\omni\data\app.log:4: 2026-03-07 08:16:40 error timeout talking to db01
C:\omni\data\app.log:5: 2026-03-07 08:20:00 Fatal error: crash in module billing
C:\omni\data\worker.log:2: 2026-03-07 05:10:00 Fatal error: out of memory
```

Result: **WARNING** (exit code 1)

### 6. Tolerate a few matches

`-w 5 -c 20`: up to five matching lines are normal, so four lines are OK.

Test data: **logs** (see [Test data](#test-data)).

```sh
check_filecontent --path C:\omni\data --name '*.log' --text error -w 5 -c 20
```

```text
OK - 4 matching lines in 2 of 2 files ('error' in C:\omni\data\*.log) | 'lines'=4;5;20;0 'files_matched'=2;;;0 'files_searched'=2;;;0
C:\omni\data\app.log:2: 2026-03-07 08:15:12 ERROR disk full on D:
C:\omni\data\app.log:4: 2026-03-07 08:16:40 error timeout talking to db01
C:\omni\data\app.log:5: 2026-03-07 08:20:00 Fatal error: crash in module billing
C:\omni\data\worker.log:2: 2026-03-07 05:10:00 Fatal error: out of memory
```

Result: **OK** (exit code 0)

### 7. Very many matches

Large files are read line by line. The output lists at most 100 matching lines, the status line
and the performance data always have the full count.

`big.log` has 5,000 lines; every 25th line contains `ERROR` (200 lines).

```sh
check_filecontent --path C:\omni\data --text ERROR -w 50 -c 150
```

```text
CRITICAL - 200 matching lines in 1 of 1 file ('ERROR' in C:\omni\data\*) | 'lines'=200;50;150;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\big.log:25: line 25 ERROR something
C:\omni\data\big.log:50: line 50 ERROR something
C:\omni\data\big.log:75: line 75 ERROR something
C:\omni\data\big.log:100: line 100 ERROR something
C:\omni\data\big.log:125: line 125 ERROR something
C:\omni\data\big.log:150: line 150 ERROR something
C:\omni\data\big.log:175: line 175 ERROR something
C:\omni\data\big.log:200: line 200 ERROR something
C:\omni\data\big.log:225: line 225 ERROR something
C:\omni\data\big.log:250: line 250 ERROR something
C:\omni\data\big.log:275: line 275 ERROR something
C:\omni\data\big.log:300: line 300 ERROR something
C:\omni\data\big.log:325: line 325 ERROR something
C:\omni\data\big.log:350: line 350 ERROR something
C:\omni\data\big.log:375: line 375 ERROR something
C:\omni\data\big.log:400: line 400 ERROR something
C:\omni\data\big.log:425: line 425 ERROR something
C:\omni\data\big.log:450: line 450 ERROR something
C:\omni\data\big.log:475: line 475 ERROR something
C:\omni\data\big.log:500: line 500 ERROR something
C:\omni\data\big.log:525: line 525 ERROR something
C:\omni\data\big.log:550: line 550 ERROR something
C:\omni\data\big.log:575: line 575 ERROR something
C:\omni\data\big.log:600: line 600 ERROR something
C:\omni\data\big.log:625: line 625 ERROR something
C:\omni\data\big.log:650: line 650 ERROR something
C:\omni\data\big.log:675: line 675 ERROR something
C:\omni\data\big.log:700: line 700 ERROR something
C:\omni\data\big.log:725: line 725 ERROR something
C:\omni\data\big.log:750: line 750 ERROR something
C:\omni\data\big.log:775: line 775 ERROR something
C:\omni\data\big.log:800: line 800 ERROR something
C:\omni\data\big.log:825: line 825 ERROR something
C:\omni\data\big.log:850: line 850 ERROR something
C:\omni\data\big.log:875: line 875 ERROR something
C:\omni\data\big.log:900: line 900 ERROR something
C:\omni\data\big.log:925: line 925 ERROR something
C:\omni\data\big.log:950: line 950 ERROR something
C:\omni\data\big.log:975: line 975 ERROR something
C:\omni\data\big.log:1000: line 1000 ERROR something
C:\omni\data\big.log:1025: line 1025 ERROR something
C:\omni\data\big.log:1050: line 1050 ERROR something
C:\omni\data\big.log:1075: line 1075 ERROR something
C:\omni\data\big.log:1100: line 1100 ERROR something
C:\omni\data\big.log:1125: line 1125 ERROR something
C:\omni\data\big.log:1150: line 1150 ERROR something
C:\omni\data\big.log:1175: line 1175 ERROR something
C:\omni\data\big.log:1200: line 1200 ERROR something
C:\omni\data\big.log:1225: line 1225 ERROR something
C:\omni\data\big.log:1250: line 1250 ERROR something
C:\omni\data\big.log:1275: line 1275 ERROR something
C:\omni\data\big.log:1300: line 1300 ERROR something
C:\omni\data\big.log:1325: line 1325 ERROR something
C:\omni\data\big.log:1350: line 1350 ERROR something
C:\omni\data\big.log:1375: line 1375 ERROR something
C:\omni\data\big.log:1400: line 1400 ERROR something
C:\omni\data\big.log:1425: line 1425 ERROR something
C:\omni\data\big.log:1450: line 1450 ERROR something
C:\omni\data\big.log:1475: line 1475 ERROR something
C:\omni\data\big.log:1500: line 1500 ERROR something
C:\omni\data\big.log:1525: line 1525 ERROR something
C:\omni\data\big.log:1550: line 1550 ERROR something
C:\omni\data\big.log:1575: line 1575 ERROR something
C:\omni\data\big.log:1600: line 1600 ERROR something
C:\omni\data\big.log:1625: line 1625 ERROR something
C:\omni\data\big.log:1650: line 1650 ERROR something
C:\omni\data\big.log:1675: line 1675 ERROR something
C:\omni\data\big.log:1700: line 1700 ERROR something
C:\omni\data\big.log:1725: line 1725 ERROR something
C:\omni\data\big.log:1750: line 1750 ERROR something
C:\omni\data\big.log:1775: line 1775 ERROR something
C:\omni\data\big.log:1800: line 1800 ERROR something
C:\omni\data\big.log:1825: line 1825 ERROR something
C:\omni\data\big.log:1850: line 1850 ERROR something
C:\omni\data\big.log:1875: line 1875 ERROR something
C:\omni\data\big.log:1900: line 1900 ERROR something
C:\omni\data\big.log:1925: line 1925 ERROR something
C:\omni\data\big.log:1950: line 1950 ERROR something
C:\omni\data\big.log:1975: line 1975 ERROR something
C:\omni\data\big.log:2000: line 2000 ERROR something
C:\omni\data\big.log:2025: line 2025 ERROR something
C:\omni\data\big.log:2050: line 2050 ERROR something
C:\omni\data\big.log:2075: line 2075 ERROR something
C:\omni\data\big.log:2100: line 2100 ERROR something
C:\omni\data\big.log:2125: line 2125 ERROR something
C:\omni\data\big.log:2150: line 2150 ERROR something
C:\omni\data\big.log:2175: line 2175 ERROR something
C:\omni\data\big.log:2200: line 2200 ERROR something
C:\omni\data\big.log:2225: line 2225 ERROR something
C:\omni\data\big.log:2250: line 2250 ERROR something
C:\omni\data\big.log:2275: line 2275 ERROR something
C:\omni\data\big.log:2300: line 2300 ERROR something
C:\omni\data\big.log:2325: line 2325 ERROR something
C:\omni\data\big.log:2350: line 2350 ERROR something
C:\omni\data\big.log:2375: line 2375 ERROR something
C:\omni\data\big.log:2400: line 2400 ERROR something
C:\omni\data\big.log:2425: line 2425 ERROR something
C:\omni\data\big.log:2450: line 2450 ERROR something
C:\omni\data\big.log:2475: line 2475 ERROR something
C:\omni\data\big.log:2500: line 2500 ERROR something
... and 100 more matching lines
```

Result: **CRITICAL** (exit code 2)

### 8. Search subfolders too

`--recursive` also searches the log files in subfolders, e.g. one folder per service.

Create `billing/app.log`:

```text
Fatal error: crash
```

Create `shipping/app.log`:

```text
all fine
```

```sh
check_filecontent --path C:\omni\data --name '*.log' --text 'Fatal error'
```

```text
OK - 0 matching lines in 0 of 0 files ('Fatal error' in C:\omni\data\*.log) | 'lines'=0;;0;0 'files_matched'=0;;;0 'files_searched'=0;;;0
```

Result: **OK** (exit code 0)

```sh
check_filecontent --path C:\omni\data --name '*.log' --recursive --text 'Fatal error'
```

```text
CRITICAL - 1 matching line in 1 of 2 files ('Fatal error' in C:\omni\data\*.log) | 'lines'=1;;0;0 'files_matched'=1;;;0 'files_searched'=2;;;0
C:\omni\data\billing\app.log:1: Fatal error: crash
```

Result: **CRITICAL** (exit code 2)

## Success messages (alive checks)

### 9. A success message must be there

`-c 1:` turns the check around: at least one matching line is required. The nightly job must
write "completed successfully". As long as it is missing, the check is CRITICAL.

Create `job.log`:

```text
22:00:00 job started
22:10:00 copying files
```

```sh
check_filecontent --path C:\omni\data --name job.log --text 'completed successfully' -c 1:
```

```text
CRITICAL - 0 matching lines in 0 of 1 file ('completed successfully' in C:\omni\data\job.log) | 'lines'=0;;1:;0 'files_matched'=0;;;0 'files_searched'=1;;;0
```

Result: **CRITICAL** (exit code 2)

The job finishes and writes its success line:

```text
22:30:00 job completed successfully
```

```sh
check_filecontent --path C:\omni\data --name job.log --text 'completed successfully' -c 1:
```

```text
OK - 1 matching line in 1 of 1 file ('completed successfully' in C:\omni\data\job.log) | 'lines'=1;;1:;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\job.log:3: 22:30:00 job completed successfully
```

Result: **OK** (exit code 0)

### 10. The job must have started exactly once

`-c 1:1` requires exactly one matching line. Two start lines mean the job ran twice.

Create `job.log`:

```text
22:00:00 job started
22:30:00 job completed successfully
23:00:00 job started
```

```sh
check_filecontent --path C:\omni\data --name job.log --text 'job started' -c 1:1
```

```text
CRITICAL - 2 matching lines in 1 of 1 file ('job started' in C:\omni\data\job.log) | 'lines'=2;;1:1;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\job.log:1: 22:00:00 job started
C:\omni\data\job.log:3: 23:00:00 job started
```

Result: **CRITICAL** (exit code 2)

### 11. The success message must be recent

`--newer-than 26h` only searches files changed in the last 26 hours. An export log that was not
written for two days does not count, even though it contains the success message.

Create `export.log`, modified 2d ago:

```text
Export finished
```

```sh
check_filecontent --path C:\omni\data --name export.log --newer-than 26h --text 'Export finished' -c 1:
```

```text
CRITICAL - 0 matching lines in 0 of 0 files ('Export finished' in C:\omni\data\export.log) | 'lines'=0;;1:;0 'files_matched'=0;;;0 'files_searched'=0;;;0
```

Result: **CRITICAL** (exit code 2)

## Exact case and regular expressions

### 12. Exact case

`--match-case` only finds `ERROR` written in capitals, not `error` or `Fatal error`.

Test data: **logs** (see [Test data](#test-data)).

```sh
check_filecontent --path C:\omni\data --name '*.log' --text ERROR --match-case
```

```text
CRITICAL - 1 matching line in 1 of 2 files ('ERROR' in C:\omni\data\*.log) | 'lines'=1;;0;0 'files_matched'=1;;;0 'files_searched'=2;;;0
C:\omni\data\app.log:2: 2026-03-07 08:15:12 ERROR disk full on D:
```

Result: **CRITICAL** (exit code 2)

### 13. Pattern at the start of a line

With `--regex` the text is a regular expression. `^ERR;\d+` finds lines that start with `ERR;`
followed by a number, but not `ERR;` somewhere in the middle.

Create `import.csv`:

```text
OK;4711;delivered
ERR;1234;customer unknown
OK;4712;delivered
note: ERR;9 was fixed
ERR;77;address missing
```

```sh
check_filecontent --path C:\omni\data --regex --text '^ERR;\d+' -w 0 -c 10
```

```text
WARNING - 2 matching lines in 1 of 1 file ('^ERR;\d+' in C:\omni\data\*) | 'lines'=2;0;10;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\import.csv:2: ERR;1234;customer unknown
C:\omni\data\import.csv:5: ERR;77;address missing
```

Result: **WARNING** (exit code 1)

### 14. HTTP server errors in an access log

`" 5\d\d ` matches a status code from 500 to 599 after the request in an access log.

Create `access.log`:

```text
10.0.0.1 - - [07/Mar/2026:10:00:01] "GET / HTTP/1.1" 200 512
10.0.0.2 - - [07/Mar/2026:10:00:02] "GET /api HTTP/1.1" 502 0
10.0.0.3 - - [07/Mar/2026:10:00:03] "POST /api HTTP/1.1" 500 0
10.0.0.4 - - [07/Mar/2026:10:00:04] "GET /missing HTTP/1.1" 404 0
```

```sh
check_filecontent --path C:\omni\data --regex --text '" 5\d\d ' -w 1 -c 10
```

```text
WARNING - 2 matching lines in 1 of 1 file ('" 5\d\d ' in C:\omni\data\*) | 'lines'=2;1;10;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\access.log:2: 10.0.0.2 - - [07/Mar/2026:10:00:02] "GET /api HTTP/1.1" 502 0
C:\omni\data\access.log:3: 10.0.0.3 - - [07/Mar/2026:10:00:03] "POST /api HTTP/1.1" 500 0
```

Result: **WARNING** (exit code 1)

### 15. Two words in any order

`(?i)` makes the expression ignore case; the two alternatives find "disk ... full" and "full ... disk".

Create `app.log`:

```text
Disk D: is full
full backup written to disk
disk check ok
```

```sh
check_filecontent --path C:\omni\data --regex --text '(?i)(disk.*full|full.*disk)'
```

```text
CRITICAL - 2 matching lines in 1 of 1 file ('(?i)(disk.*full¦full.*disk)' in C:\omni\data\*) | 'lines'=2;;0;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\app.log:1: Disk D: is full
C:\omni\data\app.log:2: full backup written to disk
```

Result: **CRITICAL** (exit code 2)

### 16. Special characters without --regex

Without `--regex` the text is searched literally, so characters like `[`, `.` or `*` need no
escaping: `[ERROR]` finds exactly that text.

Create `app.log`:

```text
[ERROR] failed
ERROR without brackets
```

```sh
check_filecontent --path C:\omni\data --text '[ERROR]'
```

```text
CRITICAL - 1 matching line in 1 of 1 file ('[ERROR]' in C:\omni\data\*) | 'lines'=1;;0;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\app.log:1: [ERROR] failed
```

Result: **CRITICAL** (exit code 2)

### 17. Invalid regular expression

An invalid expression is a configuration error and reported as UNKNOWN with the reason.

```sh
check_filecontent --path C:\omni\data --regex --text '['
```

```text
UNKNOWN - invalid regex '[': regex parse error:     [     ^ error: unclosed character class
```

Result: **UNKNOWN** (exit code 3)

## File encodings

### 18. UTF-16 log files from Windows programs

Many Windows programs write UTF-16. The check detects this from the byte order mark and finds
umlauts as well. Nothing needs to be configured.

Create `vendor.log` in UTF-16 (little endian, with byte order mark):

```text
Start
Fehler: Größe überschritten
Ende
```

```sh
check_filecontent --path C:\omni\data --text 'Größe überschritten'
```

```text
CRITICAL - 1 matching line in 1 of 1 file ('Größe überschritten' in C:\omni\data\*) | 'lines'=1;;0;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\vendor.log:2: Fehler: Größe überschritten
```

Result: **CRITICAL** (exit code 2)

### 19. UTF-16 without byte order mark

Even without a byte order mark, UTF-16 text is detected automatically.

Create `vendor.log` in UTF-16 little endian without byte order mark:

```text
Start
Fehler 42
```

```sh
check_filecontent --path C:\omni\data --text 'Fehler 42'
```

```text
CRITICAL - 1 matching line in 1 of 1 file ('Fehler 42' in C:\omni\data\*) | 'lines'=1;;0;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\vendor.log:2: Fehler 42
```

Result: **CRITICAL** (exit code 2)

### 20. UTF-16 big endian

The rarer big-endian variant is detected from its byte order mark too.

Create `vendor.log` in UTF-16 big endian with byte order mark:

```text
Start
Fehler 42
```

```sh
check_filecontent --path C:\omni\data --text 'Fehler 42'
```

```text
CRITICAL - 1 matching line in 1 of 1 file ('Fehler 42' in C:\omni\data\*) | 'lines'=1;;0;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\vendor.log:2: Fehler 42
```

Result: **CRITICAL** (exit code 2)

### 21. UTF-8 with byte order mark

A UTF-8 byte order mark at the start does not disturb the search, not even in the first line.

Create `app.log` in UTF-8 with byte order mark:

```text
Fehler beim Start
```

```sh
check_filecontent --path C:\omni\data --regex --text '^Fehler'
```

```text
CRITICAL - 1 matching line in 1 of 1 file ('^Fehler' in C:\omni\data\*) | 'lines'=1;;0;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\app.log:1: Fehler beim Start
```

Result: **CRITICAL** (exit code 2)

### 22. Old programs writing Latin-1

Older programs write Latin-1 (Windows-1252). It cannot be told apart from UTF-8 reliably, so it
has to be named with `--encoding latin1`. Without it, the umlauts are not recognized and the
text is not found.

Create `legacy.log` in Latin-1:

```text
Größe überschritten
```

```sh
check_filecontent --path C:\omni\data --text 'Größe'
```

```text
OK - 0 matching lines in 0 of 1 file ('Größe' in C:\omni\data\*) | 'lines'=0;;0;0 'files_matched'=0;;;0 'files_searched'=1;;;0
```

Result: **OK** (exit code 0)

```sh
check_filecontent --path C:\omni\data --text 'Größe' --encoding latin1
```

```text
CRITICAL - 1 matching line in 1 of 1 file ('Größe' in C:\omni\data\*) | 'lines'=1;;0;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\legacy.log:1: Größe überschritten
```

Result: **CRITICAL** (exit code 2)

### 23. Broken characters in a UTF-8 file

Invalid bytes in a UTF-8 file (for example one Latin-1 umlaut in an otherwise UTF-8 log) are
replaced and do not stop the search. The rest of the line is still found.

Create `mixed.log`:

```text
ok
```

One line is appended in Latin-1, the rest of the file is UTF-8:

```text
Fehler: Größe
```

```sh
check_filecontent --path C:\omni\data --text 'Fehler'
```

```text
CRITICAL - 1 matching line in 1 of 1 file ('Fehler' in C:\omni\data\*) | 'lines'=1;;0;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\mixed.log:2: Fehler: Gr��e
```

Result: **CRITICAL** (exit code 2)

## Choosing the files

### 24. Only recently changed files

`--newer-than 1h` skips `worker.log`, which was last written 3 hours ago.

Test data: **logs** (see [Test data](#test-data)).

```sh
check_filecontent --path C:\omni\data --name '*.log' --newer-than 1h --text 'Fatal error'
```

```text
CRITICAL - 1 matching line in 1 of 1 file ('Fatal error' in C:\omni\data\*.log) | 'lines'=1;;0;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\app.log:5: 2026-03-07 08:20:00 Fatal error: crash in module billing
```

Result: **CRITICAL** (exit code 2)

### 25. Only today's files

`--on-day` only searches files changed today. Yesterday's errors no longer count.

Create `today.log`:

```text
all fine
```

Create `yesterday.log`, modified 1d ago:

```text
Fatal error
```

```sh
check_filecontent --path C:\omni\data --on-day --text 'Fatal error'
```

```text
OK - 0 matching lines in 0 of 1 file ('Fatal error' in C:\omni\data\*) | 'lines'=0;;0;0 'files_matched'=0;;;0 'files_searched'=1;;;0
```

Result: **OK** (exit code 0)

With `--day-offset -1` the check looks at yesterday's files:

```sh
check_filecontent --path C:\omni\data --on-day --day-offset -1 --text 'Fatal error'
```

```text
CRITICAL - 1 matching line in 1 of 1 file ('Fatal error' in C:\omni\data\*) | 'lines'=1;;0;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\yesterday.log:1: Fatal error
```

Result: **CRITICAL** (exit code 2)

### 26. Today's dated log file

Date placeholders in `--name` pick exactly today's file.

Create `app_2026-12-22.log`, modified 1d ago:

```text
Fatal error
```

Create `app_2026-12-23.log`:

```text
started
```

```sh
check_filecontent --path C:\omni\data --name 'app_{yyyy-MM-dd}.log' --text 'Fatal error'
```

```text
OK - 0 matching lines in 0 of 1 file ('Fatal error' in C:\omni\data\app_2026-12-23.log) | 'lines'=0;;0;0 'files_matched'=0;;;0 'files_searched'=1;;;0
```

Result: **OK** (exit code 0)

### 27. Skip huge files

`--smaller-than 1KB` only searches files below 1,000 bytes, e.g. to skip big dumps.

Create `small.log`:

```text
segfault in worker
```

`huge.log` is about 2,000 bytes and also contains `segfault`.

```sh
check_filecontent --path C:\omni\data --smaller-than 1KB --text segfault
```

```text
CRITICAL - 1 matching line in 1 of 1 file ('segfault' in C:\omni\data\*) | 'lines'=1;;0;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\small.log:1: segfault in worker
```

Result: **CRITICAL** (exit code 2)

### 28. The log folder is missing

A missing folder is CRITICAL. With `--missing-ok` it is OK, e.g. if the application is not installed on every server.

```sh
check_filecontent --path 'C:\omni\data\gone' --text error
```

```text
CRITICAL - directory not found: C:\omni\data\gone
```

Result: **CRITICAL** (exit code 2)

```sh
check_filecontent --path 'C:\omni\data\gone' --text error --missing-ok
```

```text
OK - directory not found: C:\omni\data\gone
```

Result: **OK** (exit code 0)

### 29. No file to search

If no file matches the name pattern, nothing is found: OK, or CRITICAL with `-c 1:`.

```sh
check_filecontent --path C:\omni\data --name '*.log' --text error
```

```text
OK - 0 matching lines in 0 of 0 files ('error' in C:\omni\data\*.log) | 'lines'=0;;0;0 'files_matched'=0;;;0 'files_searched'=0;;;0
```

Result: **OK** (exit code 0)

## Only new lines (incremental)

### 30. Report each new error once

Normally an old error stays in the log and keeps the check CRITICAL until the log is rotated.
With `--incremental` the check remembers how far it has read and only counts lines added since
the last run. The first run reads everything.

Test data: **logs** (see [Test data](#test-data)).

```sh
check_filecontent --path C:\omni\data --name '*.log' --text 'Fatal error' --incremental --state-file C:\omni\state.json
```

```text
CRITICAL - 2 new matching lines in 2 of 2 files ('Fatal error' in C:\omni\data\*.log, first run) | 'lines'=2;;0;0 'new'=2;;;0 'files_matched'=2;;;0 'files_searched'=2;;;0
C:\omni\data\app.log:5: 2026-03-07 08:20:00 Fatal error: crash in module billing
C:\omni\data\worker.log:2: 2026-03-07 05:10:00 Fatal error: out of memory
```

Result: **CRITICAL** (exit code 2)

```sh
check_filecontent --path C:\omni\data --name '*.log' --text 'Fatal error' --incremental --state-file C:\omni\state.json
```

```text
OK - 0 new matching lines in 0 of 2 files ('Fatal error' in C:\omni\data\*.log, since last run) | 'lines'=0;;0;0 'new'=0;;;0 'files_matched'=0;;;0 'files_searched'=2;;;0
```

Result: **OK** (exit code 0)

A new error is written to `app.log`:

```text
2026-03-07 09:00:00 Fatal error: crash in module shipping
```

```sh
check_filecontent --path C:\omni\data --name '*.log' --text 'Fatal error' --incremental --state-file C:\omni\state.json
```

```text
CRITICAL - 1 new matching line in 1 of 2 files ('Fatal error' in C:\omni\data\*.log, since last run) | 'lines'=1;;0;0 'new'=1;;;0 'files_matched'=1;;;0 'files_searched'=2;;;0
C:\omni\data\app.log:6: 2026-03-07 09:00:00 Fatal error: crash in module shipping
```

Result: **CRITICAL** (exit code 2)

### 31. Keep the alert for a while

`--hold 10s` keeps counting matches of earlier runs for 10 seconds (in practice e.g. `1h`), so
the alert does not disappear with the next check run.

Create `app.log`:

```text
Fatal error: crash
```

```sh
check_filecontent --path C:\omni\data --text 'Fatal error' --incremental --hold 10s --state-file C:\omni\state.json
```

```text
CRITICAL - 1 matching line in the last 10s (1 new) in 1 of 1 file ('Fatal error' in C:\omni\data\*, first run) | 'lines'=1;;0;0 'new'=1;;;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\app.log:1: Fatal error: crash
```

Result: **CRITICAL** (exit code 2)

Run again right away: nothing new, but the error is still held:

```sh
check_filecontent --path C:\omni\data --text 'Fatal error' --incremental --hold 10s --state-file C:\omni\state.json
```

```text
CRITICAL - 1 matching line in the last 10s (0 new) in 0 of 1 file ('Fatal error' in C:\omni\data\*, since last run), newest: C:\omni\data\app.log:1: Fatal error: crash | 'lines'=1;;0;0 'new'=0;;;0 'files_matched'=0;;;0 'files_searched'=1;;;0
```

Result: **CRITICAL** (exit code 2)

Wait 11s

```sh
check_filecontent --path C:\omni\data --text 'Fatal error' --incremental --hold 10s --state-file C:\omni\state.json
```

```text
OK - 0 matching lines in the last 10s (0 new) in 0 of 1 file ('Fatal error' in C:\omni\data\*, since last run) | 'lines'=0;;0;0 'new'=0;;;0 'files_matched'=0;;;0 'files_searched'=1;;;0
```

Result: **OK** (exit code 0)

### 32. Log emptied and written again

Some log rotations empty the file and keep its name (`copytruncate`). If the file got smaller,
the check reads it from the start again, so new errors are not missed.

Create `app.log`:

```text
line 1
line 2
line 3
line 4
line 5
```

```sh
check_filecontent --path C:\omni\data --text 'Fatal error' --incremental --state-file C:\omni\state.json
```

```text
OK - 0 new matching lines in 0 of 1 file ('Fatal error' in C:\omni\data\*, first run) | 'lines'=0;;0;0 'new'=0;;;0 'files_matched'=0;;;0 'files_searched'=1;;;0
```

Result: **OK** (exit code 0)

The log is emptied and the application writes a new error:

```text
Fatal error
```

```sh
check_filecontent --path C:\omni\data --text 'Fatal error' --incremental --state-file C:\omni\state.json
```

```text
CRITICAL - 1 new matching line in 1 of 1 file ('Fatal error' in C:\omni\data\*, since last run) | 'lines'=1;;0;0 'new'=1;;;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\app.log:1: Fatal error
```

Result: **CRITICAL** (exit code 2)

### 33. Log rotated: a new file under the same name

If the start of the file changed (the old log was renamed and a new one created), the check
notices this from a fingerprint of the first bytes and reads the new file from the start, even
if it is already larger than the old one.

Create `app.log`:

```text
old log line 1
```

```sh
check_filecontent --path C:\omni\data --name app.log --text 'Fatal error' --incremental --state-file C:\omni\state.json
```

```text
OK - 0 new matching lines in 0 of 1 file ('Fatal error' in C:\omni\data\app.log, first run) | 'lines'=0;;0;0 'new'=0;;;0 'files_matched'=0;;;0 'files_searched'=1;;;0
```

Result: **OK** (exit code 0)

The log is rotated; the new `app.log` starts with an error:

```text
new log, first line: Fatal error
more lines in the new log
```

```sh
check_filecontent --path C:\omni\data --name app.log --text 'Fatal error' --incremental --state-file C:\omni\state.json
```

```text
CRITICAL - 1 new matching line in 1 of 1 file ('Fatal error' in C:\omni\data\app.log, since last run) | 'lines'=1;;0;0 'new'=1;;;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\app.log:1: new log, first line: Fatal error
```

Result: **CRITICAL** (exit code 2)

### 34. A line that is still being written

A last line without line break may still be incomplete. It is counted once it is complete, and
only once.

The application has written half a line so far:

```text
ok
Fatal err
```

```sh
check_filecontent --path C:\omni\data --text 'Fatal error' --incremental --state-file C:\omni\state.json
```

```text
OK - 0 new matching lines in 0 of 1 file ('Fatal error' in C:\omni\data\*, first run) | 'lines'=0;;0;0 'new'=0;;;0 'files_matched'=0;;;0 'files_searched'=1;;;0
```

Result: **OK** (exit code 0)

The line is completed:

```text
or: crash
```

```sh
check_filecontent --path C:\omni\data --text 'Fatal error' --incremental --state-file C:\omni\state.json
```

```text
CRITICAL - 1 new matching line in 1 of 1 file ('Fatal error' in C:\omni\data\*, since last run) | 'lines'=1;;0;0 'new'=1;;;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\app.log:2: Fatal error: crash
```

Result: **CRITICAL** (exit code 2)

```sh
check_filecontent --path C:\omni\data --text 'Fatal error' --incremental --state-file C:\omni\state.json
```

```text
OK - 0 new matching lines in 0 of 1 file ('Fatal error' in C:\omni\data\*, since last run) | 'lines'=0;;0;0 'new'=0;;;0 'files_matched'=0;;;0 'files_searched'=1;;;0
```

Result: **OK** (exit code 0)

### 35. A new daily log file

A file the check has not seen before is read from its start.

Create `app_1.log`:

```text
yesterday: Exception
```

```sh
check_filecontent --path C:\omni\data --text Exception --incremental --state-file C:\omni\state.json -w 0 -c 9
```

```text
WARNING - 1 new matching line in 1 of 1 file ('Exception' in C:\omni\data\*, first run) | 'lines'=1;0;9;0 'new'=1;;;0 'files_matched'=1;;;0 'files_searched'=1;;;0
C:\omni\data\app_1.log:1: yesterday: Exception
```

Result: **WARNING** (exit code 1)

The next day a new log file `app_2.log` appears:

```text
today: Exception
today: Exception again
```

```sh
check_filecontent --path C:\omni\data --text Exception --incremental --state-file C:\omni\state.json -w 0 -c 9
```

```text
WARNING - 2 new matching lines in 1 of 2 files ('Exception' in C:\omni\data\*, since last run) | 'lines'=2;0;9;0 'new'=2;;;0 'files_matched'=1;;;0 'files_searched'=2;;;0
C:\omni\data\app_2.log:1: today: Exception
C:\omni\data\app_2.log:2: today: Exception again
```

Result: **WARNING** (exit code 1)

## Wrong options

### 36. --text is missing

The check needs to know what to search for. Wrong options are UNKNOWN.

```sh
check_filecontent --path C:\omni\data
```

```text
UNKNOWN - invalid arguments: the following required arguments were not provided:
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

### 37. -t is the timeout, -T the text

Like in every check, `-t` is the timeout. `-t error` therefore does not set a search text,
and the check reports UNKNOWN because `--text` is missing. The short option for the text is `-T`.

```sh
check_filecontent --path C:\omni\data -t error
```

```text
UNKNOWN - invalid arguments: the following required arguments were not provided:
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

### 38. Unknown encoding

Valid encodings are `auto`, `utf8`, `utf16le`, `utf16be` and `latin1`.

```sh
check_filecontent --path C:\omni\data --text x --encoding cp850
```

```text
UNKNOWN - invalid arguments: invalid value 'cp850' for '--encoding <ENCODING>'
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

## Checking only at certain times

### 39. Not on maintenance days

During maintenance, "connection lost" is expected. `--skip-weekday` suppresses the check on those
days (the scenario uses the current day) and reports OK.

Create `app.log`:

```text
connection lost
```

```sh
check_filecontent --path C:\omni\data --text 'connection lost' --skip-weekday Wed
```

```text
OK - check suppressed on Wed
```

Result: **OK** (exit code 0)

### 40. Only during business hours

Outside the time window the check reports OK without searching.

Create `app.log`:

```text
Fatal error
```

```sh
check_filecontent --path C:\omni\data --text 'Fatal error' --only-between 19:57-21:57
```

```text
OK - check suppressed outside of 19:57-21:57
```

Result: **OK** (exit code 0)

## Linux specifics

### 41. A log file without read permission

*Linux only.*

Logs under `/var/log` are often readable only for root or the group `adm`. A file the check may
not read is reported, and the check is at least WARNING (`--on-error` changes that). Add the
monitoring user to the right group, e.g. `usermod -aG adm nagios`.

Create `public.log`:

```text
all fine
```

Create `secure.log`:

```text
Fatal error
```

`chmod 000 secure.log` takes away all permissions on the file.

```sh
check_filecontent --path /tmp/omni/data --text 'Fatal error'
```

```text
WARNING - 0 matching lines in 0 of 2 files ('Fatal error' in /tmp/omni/data/*), 1 unreadable entry | 'lines'=0;;0;0 'files_matched'=0;;;0 'files_searched'=2;;;0 'errors'=1;;;0
error: /tmp/omni/data/secure.log: Permission denied (os error 13)
```

Result: **WARNING** (exit code 1)

### 42. Windows line endings

*Linux only.*

Files copied from Windows have CRLF line endings. The carriage return is not part of the line,
so a regular expression anchored with `$` still matches.

Create `import.log` with Windows line endings (CRLF).

```text
job failed
job ok
```

```sh
check_filecontent --path /tmp/omni/data --regex --text 'failed$'
```

```text
CRITICAL - 1 matching line in 1 of 1 file ('failed$' in /tmp/omni/data/*) | 'lines'=1;;0;0 'files_matched'=1;;;0 'files_searched'=1;;;0
/tmp/omni/data/import.log:1: job failed
```

Result: **CRITICAL** (exit code 2)

### 43. Log file behind a symbolic link

*Linux only.*

Applications often keep `current.log` as a link to the real file. The link is followed and searched.

Create `archive/app-2026-03-07.log`:

```text
Fatal error
```

`current.log` is a symbolic link to `archive/app-2026-03-07.log`.

```sh
check_filecontent --path /tmp/omni/data --name current.log --text 'Fatal error'
```

```text
CRITICAL - 1 matching line in 1 of 1 file ('Fatal error' in /tmp/omni/data/current.log) | 'lines'=1;;0;0 'files_matched'=1;;;0 'files_searched'=1;;;0
/tmp/omni/data/current.log:1: Fatal error
```

Result: **CRITICAL** (exit code 2)

