# check_file scenarios

`check_file` looks at the files in a directory: how many there are, how old the oldest or
newest one is, how big the largest one is, or how much space they take together. See
[check_file](../check_file.md) for the full option reference.

The scenarios were run on Windows. Linux behaves the same; the differences are shown in
[Linux specifics](#linux-specifics).

Each scenario explains the situation, shows the command with its real output and the resulting state (exit code). Paths of the test data are shown as `C:\omni\data` (Windows) or `/tmp/omni/data` (Linux).

Tested with: Windows 1.1.3, Linux 1.1.3.

## Contents

- **Counting files**
  - [1. Just count the files](#1-just-count-the-files)
  - [2. Warn when too many files are waiting](#2-warn-when-too-many-files-are-waiting)
  - [3. Critical when far too many files are waiting](#3-critical-when-far-too-many-files-are-waiting)
  - [4. Everything below the limits](#4-everything-below-the-limits)
  - [5. At least one file must exist](#5-at-least-one-file-must-exist)
  - [6. Exactly one file](#6-exactly-one-file)
  - [7. No file may be there at all](#7-no-file-may-be-there-at-all)
  - [8. Alert inside a range with @](#8-alert-inside-a-range-with-)
  - [9. The number must be within a band](#9-the-number-must-be-within-a-band)
  - [10. Only files with a certain name](#10-only-files-with-a-certain-name)
  - [11. Several extensions at once](#11-several-extensions-at-once)
  - [12. Single-character wildcards](#12-single-character-wildcards)
  - [13. Upper and lower case in names](#13-upper-and-lower-case-in-names)
  - [14. Include subfolders](#14-include-subfolders)
  - [15. Limit how deep subfolders are searched](#15-limit-how-deep-subfolders-are-searched)
  - [16. An empty folder](#16-an-empty-folder)
- **Filtering by age and size**
  - [17. Files stuck for too long](#17-files-stuck-for-too-long)
  - [18. Warn at the first stuck file, critical from several](#18-warn-at-the-first-stuck-file-critical-from-several)
  - [19. Fresh files must arrive](#19-fresh-files-must-arrive)
  - [20. Files of a certain age band](#20-files-of-a-certain-age-band)
  - [21. Count only big files](#21-count-only-big-files)
  - [22. Find empty files](#22-find-empty-files)
  - [23. Files of a certain size band](#23-files-of-a-certain-size-band)
  - [24. Files from today](#24-files-from-today)
  - [25. Files from yesterday](#25-files-from-yesterday)
  - [26. Use the creation time instead of the modification time](#26-use-the-creation-time-instead-of-the-modification-time)
  - [27. Files nobody has read for a long time](#27-files-nobody-has-read-for-a-long-time)
- **Age of the oldest or newest file**
  - [28. Age of the oldest file](#28-age-of-the-oldest-file)
  - [29. Oldest file only slightly too old](#29-oldest-file-only-slightly-too-old)
  - [30. Empty folder in age mode](#30-empty-folder-in-age-mode)
  - [31. Treat an empty folder as a problem](#31-treat-an-empty-folder-as-a-problem)
  - [32. Is the log file still written?](#32-is-the-log-file-still-written)
  - [33. No log file at all](#33-no-log-file-at-all)
  - [34. List the files with their age](#34-list-the-files-with-their-age)
  - [35. File time in the future](#35-file-time-in-the-future)
- **Size of the largest file**
  - [36. Size of the largest file](#36-size-of-the-largest-file)
  - [37. List all files with their sizes](#37-list-all-files-with-their-sizes)
  - [38. Decimal and binary units](#38-decimal-and-binary-units)
  - [39. Ambiguous size unit](#39-ambiguous-size-unit)
  - [40. No file to measure](#40-no-file-to-measure)
- **Total size of a folder**
  - [41. Total size of a folder tree](#41-total-size-of-a-folder-tree)
  - [42. Only the top level](#42-only-the-top-level)
  - [43. Only certain files](#43-only-certain-files)
  - [44. A folder must contain at least a certain amount](#44-a-folder-must-contain-at-least-a-certain-amount)
- **Folders instead of files**
  - [45. Count subfolders](#45-count-subfolders)
  - [46. Job folders that are too old](#46-job-folders-that-are-too-old)
  - [47. Largest subfolder](#47-largest-subfolder)
- **File names with dates**
  - [48. Today's log file must exist and be current](#48-todays-log-file-must-exist-and-be-current)
  - [49. Today's file is missing](#49-todays-file-is-missing)
  - [50. Yesterday's backup in a dated folder](#50-yesterdays-backup-in-a-dated-folder)
  - [51. Calendar week and spaces](#51-calendar-week-and-spaces)
  - [52. Month and day names](#52-month-and-day-names)
  - [53. Unknown placeholder](#53-unknown-placeholder)
- **Only new files (incremental)**
  - [54. Report each new crash dump once](#54-report-each-new-crash-dump-once)
  - [55. Deleted and created again](#55-deleted-and-created-again)
  - [56. Keep the alert for a while](#56-keep-the-alert-for-a-while)
  - [57. Report each stuck file once](#57-report-each-stuck-file-once)
  - [58. Do not report the whole archive on the first run](#58-do-not-report-the-whole-archive-on-the-first-run)
  - [59. Age of the new files](#59-age-of-the-new-files)
  - [60. Largest of the new files](#60-largest-of-the-new-files)
  - [61. --hold only works when counting](#61---hold-only-works-when-counting)
- **Missing folders and read errors**
  - [62. The folder does not exist](#62-the-folder-does-not-exist)
  - [63. The folder may be missing](#63-the-folder-may-be-missing)
  - [64. The path is a file, not a folder](#64-the-path-is-a-file-not-a-folder)
  - [65. A subfolder cannot be read](#65-a-subfolder-cannot-be-read)
  - [66. Ignore unreadable subfolders](#66-ignore-unreadable-subfolders)
  - [67. Unreadable subfolders are critical](#67-unreadable-subfolders-are-critical)
- **Wrong options**
  - [68. --path is missing](#68---path-is-missing)
  - [69. Invalid duration](#69-invalid-duration)
  - [70. Invalid threshold range](#70-invalid-threshold-range)
  - [71. Unknown mode](#71-unknown-mode)
- **Checking only at certain times**
  - [72. Do not check on certain weekdays](#72-do-not-check-on-certain-weekdays)
  - [73. Check only during a time window](#73-check-only-during-a-time-window)
- **Linux specifics**
  - [74. Hidden files](#74-hidden-files)
  - [75. Folder without read permission](#75-folder-without-read-permission)
  - [76. Creation time on Linux](#76-creation-time-on-linux)
  - [77. Symbolic links](#77-symbolic-links)
  - [78. Upper and lower case on Linux](#78-upper-and-lower-case-on-linux)

## Test data

- **jobs**: a job folder with three job directories: `job-17` (10 minutes old, one 2,000-byte file),
`job-18` (3 hours old, two files with 5,000 bytes together) and `job-19` (empty, 4 hours old).
- **spool**: an import folder with four files directly inside and two more in subfolders:
`invoice-001.xml` (5 minutes old, 1,200 bytes), `invoice-002.xml` (45 minutes, 800 bytes),
`invoice-003.json` (2 hours, 15,000 bytes), `notes.txt` (3 days, 40 bytes),
`archive\invoice-000.xml` (1 day, 900 bytes) and `archive\2025\old.xml` (30 days, 500 bytes).

## Counting files

### 1. Just count the files

Without `-w`/`-c` the check only measures. It is always OK and reports the number of files
as performance data, which is handy for graphs. Only files directly in the folder count;
the subfolder `archive` is not a file.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data
```

```text
OK - 4 files match '*' in C:\omni\data | 'count'=4;;;0
```

Result: **OK** (exit code 0)

### 2. Warn when too many files are waiting

`-w 2 -c 5` means: up to 2 files are fine, 3 to 5 files are a WARNING, more than 5 files are
CRITICAL. With 4 files waiting the check warns.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -w 2 -c 5
```

```text
WARNING - 4 files match '*' in C:\omni\data | 'count'=4;2;5;0
```

Result: **WARNING** (exit code 1)

### 3. Critical when far too many files are waiting

The same folder with lower limits: more than 3 files is CRITICAL. CRITICAL always wins over WARNING.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -w 1 -c 3
```

```text
CRITICAL - 4 files match '*' in C:\omni\data | 'count'=4;1;3;0
```

Result: **CRITICAL** (exit code 2)

### 4. Everything below the limits

With 4 files and limits of 10 and 20 the check is OK.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -w 10 -c 20
```

```text
OK - 4 files match '*' in C:\omni\data | 'count'=4;10;20;0
```

Result: **OK** (exit code 0)

### 5. At least one file must exist

`-c 1:` means "at least 1". An export job should leave a `.csv` file; as long as there is none
the check is CRITICAL. After the export has run it is OK.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --name '*.csv' -c 1:
```

```text
CRITICAL - 0 files match '*.csv' in C:\omni\data | 'count'=0;;1:;0
```

Result: **CRITICAL** (exit code 2)

The export job writes `export.csv`:

```text
id;amount
1;100
```

```sh
check_file --path C:\omni\data --name '*.csv' -c 1:
```

```text
OK - 1 file matches '*.csv' in C:\omni\data | 'count'=1;;1:;0
```

Result: **OK** (exit code 0)

### 6. Exactly one file

`-c 1:1` alerts unless there is exactly one file, for example a lock file of an application
that must run exactly once. Two lock files mean something went wrong.

Create `app.lock`:

```text
4711
```

```sh
check_file --path C:\omni\data --name '*.lock' -c 1:1
```

```text
OK - 1 file matches '*.lock' in C:\omni\data | 'count'=1;;1:1;0
```

Result: **OK** (exit code 0)

A second instance leaves another lock file `app-2.lock`:

```text
4712
```

```sh
check_file --path C:\omni\data --name '*.lock' -c 1:1
```

```text
CRITICAL - 2 files match '*.lock' in C:\omni\data | 'count'=2;;1:1;0
```

Result: **CRITICAL** (exit code 2)

### 7. No file may be there at all

`-c 0` means "at most 0": any file is CRITICAL. Typical for an error folder that should
always be empty. `--list` shows which files are there.

```sh
check_file --path C:\omni\data -c 0
```

```text
OK - 0 files match '*' in C:\omni\data | 'count'=0;;0;0
```

Result: **OK** (exit code 0)

An order could not be processed and lands in the error folder:

```text
<order id="4711"/>
```

```sh
check_file --path C:\omni\data -c 0 --list
```

```text
CRITICAL - 1 file matches '*' in C:\omni\data | 'count'=1;;0;0
C:\omni\data\failed-order-4711.xml (11ms old)
```

Result: **CRITICAL** (exit code 2)

### 8. Alert inside a range with @

Normally a range says what is fine. With `@` it says what is bad: `-w @3:5` warns if there
are 3 to 5 files and is OK with fewer or more. This is rarely needed, but possible.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -w @3:5
```

```text
WARNING - 4 files match '*' in C:\omni\data | 'count'=4;@3:5;;0
```

Result: **WARNING** (exit code 1)

```sh
check_file --path C:\omni\data -w @5:9
```

```text
OK - 4 files match '*' in C:\omni\data | 'count'=4;@5:9;;0
```

Result: **OK** (exit code 0)

### 9. The number must be within a band

`-w 2:3 -c 1:6` means: 2 or 3 files are fine; 1, or 4 to 6 files are a WARNING; none or more
than 6 files are CRITICAL.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -w 2:3 -c 1:6
```

```text
WARNING - 4 files match '*' in C:\omni\data | 'count'=4;2:3;1:6;0
```

Result: **WARNING** (exit code 1)

### 10. Only files with a certain name

`--name '*.xml'` only counts XML files. `notes.txt` and the JSON file are ignored.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --name '*.xml' --list
```

```text
OK - 2 files match '*.xml' in C:\omni\data | 'count'=2;;;0
C:\omni\data\invoice-002.xml (45m old)
C:\omni\data\invoice-001.xml (5m old)
```

Result: **OK** (exit code 0)

### 11. Several extensions at once

Curly braces list alternatives: `*.{xml,json}` matches XML and JSON files.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --name '*.{xml,json}'
```

```text
OK - 3 files match '*.{xml,json}' in C:\omni\data | 'count'=3;;;0
```

Result: **OK** (exit code 0)

### 12. Single-character wildcards

`?` stands for exactly one character, `[12]` for one of the listed characters.
`invoice-00[12].xml` matches the first two invoices, not the third one.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --name 'invoice-00[12].xml' --list
```

```text
OK - 2 files match 'invoice-00[12].xml' in C:\omni\data | 'count'=2;;;0
C:\omni\data\invoice-002.xml (45m old)
C:\omni\data\invoice-001.xml (5m old)
```

Result: **OK** (exit code 0)

```sh
check_file --path C:\omni\data --name 'invoice-00?.*'
```

```text
OK - 3 files match 'invoice-00?.*' in C:\omni\data | 'count'=3;;;0
```

Result: **OK** (exit code 0)

### 13. Upper and lower case in names

Names are compared without regard to case by default, so `*.XML` also finds `invoice-001.xml`.
With `--case-sensitive` the case must match exactly.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --name '*.XML'
```

```text
OK - 2 files match '*.XML' in C:\omni\data | 'count'=2;;;0
```

Result: **OK** (exit code 0)

```sh
check_file --path C:\omni\data --name '*.XML' --case-sensitive
```

```text
OK - 0 files match '*.XML' in C:\omni\data | 'count'=0;;;0
```

Result: **OK** (exit code 0)

### 14. Include subfolders

`--recursive` also searches all subfolders. Now the two files in `archive` and
`archive\2025` count too.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --name '*.xml' --recursive --list
```

```text
OK - 4 files match '*.xml' in C:\omni\data | 'count'=4;;;0
C:\omni\data\archive\2025\old.xml (30d old)
C:\omni\data\archive\invoice-000.xml (1d old)
C:\omni\data\invoice-002.xml (45m old)
C:\omni\data\invoice-001.xml (5m old)
```

Result: **OK** (exit code 0)

### 15. Limit how deep subfolders are searched

`--max-depth 2` searches the folder itself (level 1) and its direct subfolders (level 2), but
not deeper. `archive\2025\old.xml` on level 3 is left out.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --name '*.xml' --recursive --max-depth 2 --list
```

```text
OK - 3 files match '*.xml' in C:\omni\data | 'count'=3;;;0
C:\omni\data\archive\invoice-000.xml (1d old)
C:\omni\data\invoice-002.xml (45m old)
C:\omni\data\invoice-001.xml (5m old)
```

Result: **OK** (exit code 0)

### 16. An empty folder

An empty folder is simply 0 files. With `-c 0` that is OK.

```sh
check_file --path C:\omni\data -c 0
```

```text
OK - 0 files match '*' in C:\omni\data | 'count'=0;;0;0
```

Result: **OK** (exit code 0)

## Filtering by age and size

### 17. Files stuck for too long

`--older-than 30m` only counts files older than 30 minutes. Together with `-c 0` this reports
files that have been waiting too long: new files are fine, stuck ones are not.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --older-than 30m -c 0 --list
```

```text
CRITICAL - 3 files match '*' in C:\omni\data | 'count'=3;;0;0
C:\omni\data\notes.txt (3d old)
C:\omni\data\invoice-003.json (2h old)
C:\omni\data\invoice-002.xml (45m old)
```

Result: **CRITICAL** (exit code 2)

### 18. Warn at the first stuck file, critical from several

`--older-than 1h -w 0 -c 1`: one stuck file is a WARNING, two or more are CRITICAL.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --name '*.xml' --older-than 30m -w 0 -c 1
```

```text
WARNING - 1 file matches '*.xml' in C:\omni\data | 'count'=1;0;1;0
```

Result: **WARNING** (exit code 1)

```sh
check_file --path C:\omni\data --older-than 1h -w 0 -c 1
```

```text
CRITICAL - 2 files match '*' in C:\omni\data | 'count'=2;0;1;0
```

Result: **CRITICAL** (exit code 2)

### 19. Fresh files must arrive

`--newer-than 1h -c 1:` only counts files from the last hour and requires at least one. This
shows that a supplier still delivers. In the second run nothing new arrived within 1 minute.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --newer-than 1h -c 1:
```

```text
OK - 2 files match '*' in C:\omni\data | 'count'=2;;1:;0
```

Result: **OK** (exit code 0)

```sh
check_file --path C:\omni\data --newer-than 1m -c 1:
```

```text
CRITICAL - 0 files match '*' in C:\omni\data | 'count'=0;;1:;0
```

Result: **CRITICAL** (exit code 2)

### 20. Files of a certain age band

Both filters together: older than 30 minutes but newer than 1 day. Only the 45-minute and the 2-hour file are in this band.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --older-than 30m --newer-than 1d --list
```

```text
OK - 2 files match '*' in C:\omni\data | 'count'=2;;;0
C:\omni\data\invoice-003.json (2h old)
C:\omni\data\invoice-002.xml (45m old)
```

Result: **OK** (exit code 0)

### 21. Count only big files

`--larger-than 1KB` only counts files bigger than 1,000 bytes.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --larger-than 1KB -w 0 --list
```

```text
WARNING - 2 files match '*' in C:\omni\data | 'count'=2;0;;0
C:\omni\data\invoice-003.json (2h old)
C:\omni\data\invoice-001.xml (5m old)
```

Result: **WARNING** (exit code 1)

### 22. Find empty files

`--smaller-than 1B` counts files with 0 bytes. An export that writes an empty file has failed,
even though the file exists.

Create `export-1.csv`:

```text
id;amount
1;100
```

Create the empty file `C:\omni\data\export-2.csv`

```sh
check_file --path C:\omni\data --name '*.csv' --smaller-than 1B -c 0 --list
```

```text
CRITICAL - 1 file matches '*.csv' in C:\omni\data | 'count'=1;;0;0
C:\omni\data\export-2.csv (11ms old)
```

Result: **CRITICAL** (exit code 2)

### 23. Files of a certain size band

`--larger-than 500B --smaller-than 1000B` counts files between 500 and 1,000 bytes.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --recursive --larger-than 500B --smaller-than 1000B --list
```

```text
OK - 2 files match '*' in C:\omni\data | 'count'=2;;;0
C:\omni\data\archive\invoice-000.xml (1d old)
C:\omni\data\invoice-002.xml (45m old)
```

Result: **OK** (exit code 0)

### 24. Files from today

`--on-day` only counts files whose time is today (local date), no matter how many hours ago.
The 3-day-old `notes.txt` does not count.

Create `today.csv`:

```text
written today
```

Create `notes.txt`, modified 3d ago:

```text
old
```

```sh
check_file --path C:\omni\data --on-day -c 1: --list
```

```text
OK - 1 file matches '*' in C:\omni\data | 'count'=1;;1:;0
C:\omni\data\today.csv (11ms old)
```

Result: **OK** (exit code 0)

### 25. Files from yesterday

`--day-offset -1` shifts `--on-day` to yesterday. The file written exactly one day ago counts,
today's file does not.

Create `today.csv`:

```text
today
```

Create `yesterday.csv`, modified 1d ago:

```text
yesterday
```

```sh
check_file --path C:\omni\data --on-day --day-offset -1 -c 1: --list
```

```text
OK - 1 file matches '*' in C:\omni\data | 'count'=1;;1:;0
C:\omni\data\yesterday.csv (1d old)
```

Result: **OK** (exit code 0)

### 26. Use the creation time instead of the modification time

A file that was created 3 hours ago but changed a minute ago is old by creation time and new by
modification time. `--time created` uses the creation time.

Create `report.txt`:

```text
updated
```

Its creation time is set to 3 hours ago (the modification time stays at now).

```sh
check_file --path C:\omni\data --older-than 1h
```

```text
OK - 0 files match '*' in C:\omni\data | 'count'=0;;;0
```

Result: **OK** (exit code 0)

```sh
check_file --path C:\omni\data --older-than 1h --time created
```

```text
OK - 1 file matches '*' in C:\omni\data | 'count'=1;;;0
```

Result: **OK** (exit code 0)

### 27. Files nobody has read for a long time

`--time accessed` uses the last access time, for example to find files nobody has opened for
a week. (Windows only updates access times if this is enabled; the scenario sets the time
explicitly.)

Create `used.txt`:

```text
read every day
```

Create `forgotten.txt`:

```text
nobody reads this
```

The last access of `forgotten.txt` is set to 10 days ago.

```sh
check_file --path C:\omni\data --older-than 7d --time accessed -w 0 --list
```

```text
WARNING - 1 file matches '*' in C:\omni\data | 'count'=1;0;;0
C:\omni\data\forgotten.txt (10d old)
```

Result: **WARNING** (exit code 1)

## Age of the oldest or newest file

### 28. Age of the oldest file

`--mode age` checks the age of the oldest file directly: warn after 30 minutes, critical after
1 hour. The 2-hour-old JSON file makes it CRITICAL.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --name 'invoice*' --mode age -w 30m -c 1h
```

```text
CRITICAL - oldest of 3 files is 2h old: C:\omni\data\invoice-003.json | 'age'=7200.017s;1800;3600;0 'count'=3;;;0
```

Result: **CRITICAL** (exit code 2)

### 29. Oldest file only slightly too old

Only the XML files: the oldest is 45 minutes old, which is above 30 minutes (WARNING) but below 1 hour.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --name '*.xml' --mode age -w 30m -c 1h
```

```text
WARNING - oldest of 2 files is 45m old: C:\omni\data\invoice-002.xml | 'age'=2700.017s;1800;3600;0 'count'=2;;;0
```

Result: **WARNING** (exit code 1)

### 30. Empty folder in age mode

If nothing matches there is no oldest file. By default that is OK: an empty queue has no stuck
files.

```sh
check_file --path C:\omni\data --mode age -w 30m -c 1h
```

```text
OK - no files match '*' in C:\omni\data | 'count'=0;;;0
```

Result: **OK** (exit code 0)

### 31. Treat an empty folder as a problem

`--if-empty warning` turns "nothing found" into a WARNING (also possible: `ok`, `critical`, `unknown`).

```sh
check_file --path C:\omni\data --mode age -w 30m -c 1h --if-empty warning
```

```text
WARNING - no files match '*' in C:\omni\data | 'count'=0;;;0
```

Result: **WARNING** (exit code 1)

### 32. Is the log file still written?

`--newest` checks the newest file instead of the oldest. If the newest log file is older than
15 minutes, the application has probably stopped writing.

Create `app-1.log`, modified 2d ago:

```text
old log
```

Create `app-2.log`, modified 20m ago:

```text
current log
```

```sh
check_file --path C:\omni\data --name '*.log' --mode age --newest -w 15m -c 1h
```

```text
WARNING - newest of 2 files is 20m old: C:\omni\data\app-2.log | 'age'=1200.01s;900;3600;0 'count'=2;;;0
```

Result: **WARNING** (exit code 1)

The application writes a new line to `app-2.log`:

```text

new line
```

```sh
check_file --path C:\omni\data --name '*.log' --mode age --newest -w 15m -c 1h
```

```text
OK - newest of 2 files is 12ms old: C:\omni\data\app-2.log | 'age'=0.012s;900;3600;0 'count'=2;;;0
```

Result: **OK** (exit code 0)

### 33. No log file at all

With `--newest`, nothing found is CRITICAL by default: if there should be a recent file and
there is none at all, something is wrong. `--if-empty ok` changes that.

```sh
check_file --path C:\omni\data --name '*.log' --mode age --newest -c 1h
```

```text
CRITICAL - no files match '*.log' in C:\omni\data | 'count'=0;;;0
```

Result: **CRITICAL** (exit code 2)

```sh
check_file --path C:\omni\data --name '*.log' --mode age --newest -c 1h --if-empty ok
```

```text
OK - no files match '*.log' in C:\omni\data | 'count'=0;;;0
```

Result: **OK** (exit code 0)

### 34. List the files with their age

`--list` shows the matching files, oldest first, with their age.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --mode age -w 1d -c 7d --list
```

```text
WARNING - oldest of 4 files is 3d old: C:\omni\data\notes.txt | 'age'=259200.013s;86400;604800;0 'count'=4;;;0
C:\omni\data\notes.txt (3d old)
C:\omni\data\invoice-003.json (2h old)
C:\omni\data\invoice-002.xml (45m old)
C:\omni\data\invoice-001.xml (5m old)
```

Result: **WARNING** (exit code 1)

### 35. File time in the future

A file whose time lies in the future (wrong clock on the sender) counts as age 0, it does not
lead to a negative age.

Create `future.txt`:

```text
from the future
```

Its modification time is set to 5 hours in the future.

```sh
check_file --path C:\omni\data --mode age -c 1h
```

```text
OK - oldest of 1 file is 0s old: C:\omni\data\future.txt | 'age'=0s;;3600;0 'count'=1;;;0
```

Result: **OK** (exit code 0)

## Size of the largest file

### 36. Size of the largest file

`--mode size` checks the size of the largest file: warn above 10 KB, critical above 1 MB. The
15,000-byte JSON file is above 10 KB.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --mode size -w 10KB -c 1MB
```

```text
WARNING - largest of 4 files is 14.65 KiB: C:\omni\data\invoice-003.json | 'size'=15000B;10000;1000000;0 'count'=4;;;0
```

Result: **WARNING** (exit code 1)

### 37. List all files with their sizes

`--list` shows the files with age and size, oldest first.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --name '*.xml' --mode size -c 1MB --list
```

```text
OK - largest of 2 files is 1.17 KiB: C:\omni\data\invoice-001.xml | 'size'=1200B;;1000000;0 'count'=2;;;0
C:\omni\data\invoice-002.xml (45m old, 800 B)
C:\omni\data\invoice-001.xml (5m old, 1.17 KiB)
```

Result: **OK** (exit code 0)

### 38. Decimal and binary units

`KB`, `MB`, `GB` are multiples of 1000, `KiB`, `MiB`, `GiB` multiples of 1024. 15,000 bytes
are more than 14KiB (14,336 bytes) but less than 15KB (15,000 bytes is not above the limit).

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --mode size -c 14KiB
```

```text
CRITICAL - largest of 4 files is 14.65 KiB: C:\omni\data\invoice-003.json | 'size'=15000B;;14336;0 'count'=4;;;0
```

Result: **CRITICAL** (exit code 2)

```sh
check_file --path C:\omni\data --mode size -c 15KB
```

```text
OK - largest of 4 files is 14.65 KiB: C:\omni\data\invoice-003.json | 'size'=15000B;;15000;0 'count'=4;;;0
```

Result: **OK** (exit code 0)

### 39. Ambiguous size unit

`10G` could mean 10 GB or 10 GiB, so it is rejected with UNKNOWN instead of guessing. Write
`10GB` or `10GiB`.

```sh
check_file --path C:\omni\data --mode size -c 10G
```

```text
UNKNOWN - invalid threshold range '10G': end '10G': invalid size unit 'G' in '10G' (ambiguous: use GB for 1000-based or GiB for 1024-based)
```

Result: **UNKNOWN** (exit code 3)

### 40. No file to measure

If nothing matches in size mode, the check is OK by default (`--if-empty` changes it).

```sh
check_file --path C:\omni\data --mode size -c 1MB
```

```text
OK - no files match '*' in C:\omni\data | 'count'=0;;;0
```

Result: **OK** (exit code 0)

```sh
check_file --path C:\omni\data --mode size -c 1MB --if-empty critical
```

```text
CRITICAL - no files match '*' in C:\omni\data | 'count'=0;;;0
```

Result: **CRITICAL** (exit code 2)

## Total size of a folder

### 41. Total size of a folder tree

`--mode dirsize` adds up the sizes of all files, always including subfolders. The six files
take 18,440 bytes.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --mode dirsize -w 10KB -c 100KB
```

```text
WARNING - total size 18.01 KiB of 6 files matching '*' in C:\omni\data | 'size'=18440B;10000;100000;0 'count'=6;;;0
```

Result: **WARNING** (exit code 1)

### 42. Only the top level

`--max-depth 1` only adds up the files directly in the folder.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --mode dirsize --max-depth 1
```

```text
OK - total size 16.64 KiB of 4 files matching '*' in C:\omni\data | 'size'=17040B;;;0 'count'=4;;;0
```

Result: **OK** (exit code 0)

### 43. Only certain files

With `--name '*.xml'` only XML files are added up, in all subfolders.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --name '*.xml' --mode dirsize
```

```text
OK - total size 3.32 KiB of 4 files matching '*.xml' in C:\omni\data | 'size'=3400B;;;0 'count'=4;;;0
```

Result: **OK** (exit code 0)

### 44. A folder must contain at least a certain amount

`-c 1MB:` means "at least 1 MB". A data folder that suddenly holds almost nothing points to a
failed copy job.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --mode dirsize -c 1MB:
```

```text
CRITICAL - total size 18.01 KiB of 6 files matching '*' in C:\omni\data | 'size'=18440B;;1000000:;0 'count'=6;;;0
```

Result: **CRITICAL** (exit code 2)

## Folders instead of files

### 45. Count subfolders

`--dirs` counts folders instead of files, for example one folder per running job.

Test data: **jobs** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --dirs -w 2 -c 10
```

```text
WARNING - 3 directories match '*' in C:\omni\data | 'count'=3;2;10;0
```

Result: **WARNING** (exit code 1)

### 46. Job folders that are too old

With `--older-than 2h` only job folders older than 2 hours count: `job-18` and `job-19`.

Test data: **jobs** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --dirs --older-than 2h -c 0 --list
```

```text
CRITICAL - 2 directories match '*' in C:\omni\data | 'count'=2;;0;0
C:\omni\data\job-19 (4h old)
C:\omni\data\job-18 (3h old)
```

Result: **CRITICAL** (exit code 2)

### 47. Largest subfolder

In size mode the size of a folder is the total of all files inside it. `job-18` holds 5,000 bytes.

Test data: **jobs** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --dirs --mode size -w 4KB --list
```

```text
WARNING - largest of 3 directories is 4.88 KiB: C:\omni\data\job-18 | 'size'=5000B;4000;;0 'count'=3;;;0
C:\omni\data\job-19 (4h old, 0 B)
C:\omni\data\job-18 (3h old, 4.88 KiB)
C:\omni\data\job-17 (10m old, 1.95 KiB)
```

Result: **WARNING** (exit code 1)

## File names with dates

### 48. Today's log file must exist and be current

`{yyyy-MM-dd}` in the name is replaced by today's date. The check looks for exactly today's
file and checks how old it is.

Create `app_2026-12-22.log`, modified 1d ago:

```text
yesterday
```

Create `app_2026-12-23.log`, modified 5m ago:

```text
today
```

```sh
check_file --path C:\omni\data --name 'app_{yyyy-MM-dd}.log' --mode age --newest -w 10m -c 30m
```

```text
OK - newest of 1 file is 5m old: C:\omni\data\app_2026-12-23.log | 'age'=300.01s;600;1800;0 'count'=1;;;0
```

Result: **OK** (exit code 0)

### 49. Today's file is missing

Only yesterday's file exists. Today's file is not there, so the check is CRITICAL.

Create `app_2026-12-22.log`, modified 1d ago:

```text
yesterday
```

```sh
check_file --path C:\omni\data --name 'app_{yyyy-MM-dd}.log' -c 1:
```

```text
CRITICAL - 0 files match 'app_2026-12-23.log' in C:\omni\data | 'count'=0;;1:;0
```

Result: **CRITICAL** (exit code 2)

### 50. Yesterday's backup in a dated folder

Placeholders also work in the path. `--day-offset -1` uses yesterday's date for all
placeholders: the backup of yesterday must be in the folder of yesterday's month.

Create `2026/12/db_2026-12-22.dump` (4096 bytes)

```sh
check_file --path 'C:\omni\data\{yyyy}\{MM}' --name 'db_{yyyy-MM-dd}.dump' --day-offset -1 -c 1:
```

```text
OK - 1 file matches 'db_2026-12-22.dump' in C:\omni\data\2026\12 | 'count'=1;;1:;0
```

Result: **OK** (exit code 0)

### 51. Calendar week and spaces

`{KW}` is the ISO calendar week with two digits. `[S]` stands for a space, so the pattern can be
written without quoting problems.

Create `KW52/Weekly Report Sales.pdf` (2048 bytes)

```sh
check_file --path 'C:\omni\data\KW{KW}' --name 'Weekly[S]Report*.pdf' -c 1:
```

```text
OK - 1 file matches 'Weekly Report*.pdf' in C:\omni\data\KW52 | 'count'=1;;1:;0
```

Result: **OK** (exit code 0)

### 52. Month and day names

`{MMM}` is the short month name (`Mar`), `{ddd}` the short day name (`Sat`), always in English.

Create `sales-Dec-Wed.csv`:

```text
1;2;3
```

```sh
check_file --path C:\omni\data --name 'sales-{MMM}-{ddd}.csv' -c 1:
```

```text
OK - 1 file matches 'sales-Dec-Wed.csv' in C:\omni\data | 'count'=1;;1:;0
```

Result: **OK** (exit code 0)

### 53. Unknown placeholder

A typo in a placeholder is a configuration error and reported as UNKNOWN, with the list of valid tokens.

```sh
check_file --path C:\omni\data --name 'app_{yyyy-MM-tt}.log'
```

```text
UNKNOWN - placeholder '{yyyy-MM-tt}' in 'app_{yyyy-MM-tt}.log': unknown token 'tt' (use yyyy, yy, MMMM, MMM, MM, M, dddd, ddd, dd, d, HH, H, hh, h, mm, m, ss, s or KW)
```

Result: **UNKNOWN** (exit code 3)

## Only new files (incremental)

### 54. Report each new crash dump once

`--incremental` only counts files that were not there in the last run. The check remembers the
files in a state file (`--state-file`; without it a default location is used). The first run
counts every file; the second run finds nothing new and is OK again.

Create `crash-1.dmp` (100 bytes)

```sh
check_file --path C:\omni\data --name '*.dmp' --incremental --state-file C:\omni\state.json -c 0
```

```text
CRITICAL - 1 new matching file ('*.dmp' in C:\omni\data, first run) | 'count'=1;;0;0 'new'=1;;;0
```

Result: **CRITICAL** (exit code 2)

```sh
check_file --path C:\omni\data --name '*.dmp' --incremental --state-file C:\omni\state.json -c 0
```

```text
OK - 0 new matching files ('*.dmp' in C:\omni\data, since last run) | 'count'=0;;0;0 'new'=0;;;0
```

Result: **OK** (exit code 0)

The application crashes again and writes `crash-2.dmp`:

```sh
check_file --path C:\omni\data --name '*.dmp' --incremental --state-file C:\omni\state.json -c 0 --list
```

```text
CRITICAL - 1 new matching file ('*.dmp' in C:\omni\data, since last run) | 'count'=1;;0;0 'new'=1;;;0
C:\omni\data\crash-2.dmp (10ms old)
```

Result: **CRITICAL** (exit code 2)

### 55. Deleted and created again

A file that disappears and comes back counts as new again. A file that is only overwritten
under the same name does not.

Create `upload.zip` (10 bytes)

```sh
check_file --path C:\omni\data --incremental --state-file C:\omni\state.json
```

```text
OK - 1 new matching file ('*' in C:\omni\data, first run) | 'count'=1;;;0 'new'=1;;;0
```

Result: **OK** (exit code 0)

`upload.zip` is overwritten with new content:

```sh
check_file --path C:\omni\data --incremental --state-file C:\omni\state.json
```

```text
OK - 0 new matching files ('*' in C:\omni\data, since last run) | 'count'=0;;;0 'new'=0;;;0
```

Result: **OK** (exit code 0)

Delete `upload.zip`

```sh
check_file --path C:\omni\data --incremental --state-file C:\omni\state.json
```

```text
OK - 0 new matching files ('*' in C:\omni\data, since last run) | 'count'=0;;;0 'new'=0;;;0
```

Result: **OK** (exit code 0)

`upload.zip` is uploaded again:

```sh
check_file --path C:\omni\data --incremental --state-file C:\omni\state.json
```

```text
OK - 1 new matching file ('*' in C:\omni\data, since last run) | 'count'=1;;;0 'new'=1;;;0
```

Result: **OK** (exit code 0)

### 56. Keep the alert for a while

If a check runs every minute, a single alert is easy to miss. `--hold 10s` keeps counting new
files of earlier runs for 10 seconds (in practice e.g. `--hold 1h`). The status line names the
newest file's age. After the hold time the check is OK again.

Create `crash-1.dmp` (100 bytes)

```sh
check_file --path C:\omni\data --name '*.dmp' --incremental --hold 10s --state-file C:\omni\state.json -c 0
```

```text
CRITICAL - 1 matching file in the last 10s (1 new) ('*.dmp' in C:\omni\data, first run) | 'count'=1;;0;0 'new'=1;;;0
```

Result: **CRITICAL** (exit code 2)

Run again right away: nothing new, but the file from the last run is still held:

```sh
check_file --path C:\omni\data --name '*.dmp' --incremental --hold 10s --state-file C:\omni\state.json -c 0
```

```text
CRITICAL - 1 matching file in the last 10s (0 new) ('*.dmp' in C:\omni\data, since last run), newest: C:\omni\data\crash-1.dmp | 'count'=1;;0;0 'new'=0;;;0
```

Result: **CRITICAL** (exit code 2)

Wait 11s

```sh
check_file --path C:\omni\data --name '*.dmp' --incremental --hold 10s --state-file C:\omni\state.json -c 0
```

```text
OK - 0 matching files in the last 10s (0 new) ('*.dmp' in C:\omni\data, since last run) | 'count'=0;;0;0 'new'=0;;;0
```

Result: **OK** (exit code 0)

### 57. Report each stuck file once

With a filter, "new" means "newly matching". `--older-than 2s` plus `--incremental` reports every
file once, at the moment it becomes too old (in practice e.g. `--older-than 30m`).

Create `order.xml`:

```text
<order/>
```

```sh
check_file --path C:\omni\data --older-than 2s --incremental --state-file C:\omni\state.json -c 0
```

```text
OK - 0 new matching files ('*' in C:\omni\data, first run) | 'count'=0;;0;0 'new'=0;;;0
```

Result: **OK** (exit code 0)

Wait 3s

```sh
check_file --path C:\omni\data --older-than 2s --incremental --state-file C:\omni\state.json -c 0 --list
```

```text
CRITICAL - 1 new matching file ('*' in C:\omni\data, since last run) | 'count'=1;;0;0 'new'=1;;;0
C:\omni\data\order.xml (3s old)
```

Result: **CRITICAL** (exit code 2)

```sh
check_file --path C:\omni\data --older-than 2s --incremental --state-file C:\omni\state.json -c 0
```

```text
OK - 0 new matching files ('*' in C:\omni\data, since last run) | 'count'=0;;0;0 'new'=0;;;0
```

Result: **OK** (exit code 0)

### 58. Do not report the whole archive on the first run

The first run counts every matching file. Together with `--newer-than 1h` only recent files
count as new, so a folder with years of old files does not raise one huge alert.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --recursive --newer-than 1h --incremental --state-file C:\omni\state.json -c 10
```

```text
OK - 2 new matching files ('*' in C:\omni\data, first run) | 'count'=2;;10;0 'new'=2;;;0
```

Result: **OK** (exit code 0)

### 59. Age of the new files

`--incremental` works in every mode. In age mode it checks the oldest of the files that are new
since the last run, e.g. files that arrive already too old (copied from a backlog).

Create `a.xml`:

```text
<a/>
```

```sh
check_file --path C:\omni\data --mode age --incremental --state-file C:\omni\state.json -c 1h
```

```text
OK - oldest of 1 new file is 11ms old: C:\omni\data\a.xml (first run) | 'age'=0.012s;;3600;0 'count'=1;;;0 'new'=1;;;0
```

Result: **OK** (exit code 0)

A file arrives that was written 3 hours ago:

```text
<late/>
```

```sh
check_file --path C:\omni\data --mode age --incremental --state-file C:\omni\state.json -c 1h
```

```text
CRITICAL - oldest of 1 new file is 3h old: C:\omni\data\late.xml (since last run) | 'age'=10800.011s;;3600;0 'count'=1;;;0 'new'=1;;;0
```

Result: **CRITICAL** (exit code 2)

### 60. Largest of the new files

In size mode the check looks at the largest file that arrived since the last run.

Create `small.bin` (100 bytes)

```sh
check_file --path C:\omni\data --mode size --incremental --state-file C:\omni\state.json -c 1KB
```

```text
OK - largest of 1 new file is 100 B: C:\omni\data\small.bin (first run) | 'size'=100B;;1000;0 'count'=1;;;0 'new'=1;;;0
```

Result: **OK** (exit code 0)

A 5,000-byte file is uploaded:

```sh
check_file --path C:\omni\data --mode size --incremental --state-file C:\omni\state.json -c 1KB
```

```text
CRITICAL - largest of 1 new file is 4.88 KiB: C:\omni\data\huge.bin (since last run) | 'size'=5000B;;1000;0 'count'=1;;;0 'new'=1;;;0
```

Result: **CRITICAL** (exit code 2)

### 61. --hold only works when counting

`--hold` keeps counting earlier new files, which only makes sense in count mode. Elsewhere it is UNKNOWN.

```sh
check_file --path C:\omni\data --mode age --incremental --hold 1h --state-file C:\omni\state.json
```

```text
UNKNOWN - --hold is only valid with --mode count
```

Result: **UNKNOWN** (exit code 3)

## Missing folders and read errors

### 62. The folder does not exist

A missing folder is CRITICAL: something that should be there is gone (a drive is not mounted, a share is missing).

```sh
check_file --path 'C:\omni\data\gone' -c 0
```

```text
CRITICAL - directory not found: C:\omni\data\gone
```

Result: **CRITICAL** (exit code 2)

### 63. The folder may be missing

Some folders are only created when needed. `--missing-ok` treats a missing folder as empty.

```sh
check_file --path 'C:\omni\data\gone' -c 0 --missing-ok
```

```text
OK - directory not found: C:\omni\data\gone
```

Result: **OK** (exit code 0)

### 64. The path is a file, not a folder

`--path` must be a folder. A file there is a configuration error, so the check reports UNKNOWN.

Create `notes.txt`:

```text
text
```

```sh
check_file --path 'C:\omni\data\notes.txt'
```

```text
UNKNOWN - 'C:\omni\data\notes.txt' is not a directory
```

Result: **UNKNOWN** (exit code 3)

### 65. A subfolder cannot be read

If a subfolder cannot be read (no permission), the result might be incomplete. By default the
check is then at least WARNING and names the problem. The `errors` performance value counts
the entries that could not be read.

Create `ok.txt`:

```text
readable
```

Create `locked/secret.txt`:

```text
hidden
```

Reading the folder `locked` is denied for the user running the check.

```sh
check_file --path C:\omni\data --recursive -c 10
```

```text
WARNING - 1 file matches '*' in C:\omni\data, 1 unreadable entry | 'count'=1;;10;0 'errors'=1;;;0
error: C:\omni\data\locked: Zugriff verweigert (os error 5)
```

Result: **WARNING** (exit code 1)

### 66. Ignore unreadable subfolders

`--on-error ok` only reports read errors in the output; the state is decided by the thresholds alone.

Create `ok.txt`:

```text
readable
```

Create `locked/secret.txt`:

```text
hidden
```

Reading the folder `locked` is denied for the user running the check.

```sh
check_file --path C:\omni\data --recursive -c 10 --on-error ok
```

```text
OK - 1 file matches '*' in C:\omni\data, 1 unreadable entry | 'count'=1;;10;0 'errors'=1;;;0
error: C:\omni\data\locked: Zugriff verweigert (os error 5)
```

Result: **OK** (exit code 0)

### 67. Unreadable subfolders are critical

`--on-error critical` makes every read error CRITICAL, for cases where a complete result is essential.

Create `locked/secret.txt`:

```text
hidden
```

Reading the folder `locked` is denied for the user running the check.

```sh
check_file --path C:\omni\data --recursive -c 10 --on-error critical
```

```text
CRITICAL - 0 files match '*' in C:\omni\data, 1 unreadable entry | 'count'=0;;10;0 'errors'=1;;;0
error: C:\omni\data\locked: Zugriff verweigert (os error 5)
```

Result: **CRITICAL** (exit code 2)

## Wrong options

### 68. --path is missing

Without `--path` the check does not know where to look. Wrong options are always UNKNOWN, never CRITICAL.

```sh
check_file -c 0
```

```text
UNKNOWN - invalid arguments: the following required arguments were not provided:
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

### 69. Invalid duration

`30x` is not a duration. Valid units are `ms`, `s`, `m`, `h`, `d`, `w`.

```sh
check_file --path C:\omni\data --older-than 30x
```

```text
UNKNOWN - invalid --older-than: invalid duration unit 'x' in '30x' (use ms, s, m, h, d, w)
```

Result: **UNKNOWN** (exit code 3)

### 70. Invalid threshold range

In `5:2` the start is larger than the end. The check reports this instead of guessing.

```sh
check_file --path C:\omni\data -w 5:2
```

```text
UNKNOWN - invalid threshold range '5:2': start is greater than end
```

Result: **UNKNOWN** (exit code 3)

### 71. Unknown mode

Only `count`, `age`, `size` and `dirsize` are valid modes.

```sh
check_file --path C:\omni\data --mode biggest
```

```text
UNKNOWN - invalid arguments: invalid value 'biggest' for '--mode <MODE>'
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

## Checking only at certain times

### 72. Do not check on certain weekdays

`--skip-weekday` names days on which the check does not run and simply reports OK. In this
example today is skipped, so the stuck files are not reported. (The scenario always uses the
current weekday.)

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --older-than 30m -c 0 --skip-weekday Wed
```

```text
OK - check suppressed on Wed
```

Result: **OK** (exit code 0)

### 73. Check only during a time window

`--only-between` limits the check to time windows. Outside of them it reports OK without
checking. The first command uses a window that ended an hour ago, the second one a window
around the current time, so the check really runs.

Test data: **spool** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --older-than 30m -c 0 --only-between 19:57-21:57
```

```text
OK - check suppressed outside of 19:57-21:57
```

Result: **OK** (exit code 0)

```sh
check_file --path C:\omni\data --older-than 30m -c 0 --only-between 21:57-23:57
```

```text
CRITICAL - 3 files match '*' in C:\omni\data | 'count'=3;;0;0
```

Result: **CRITICAL** (exit code 2)

## Linux specifics

### 74. Hidden files

*Linux only.*

On Linux, files starting with a dot are "hidden". `check_file` counts them like any other file;
`*` matches them too.

Create `.cache-entry`:

```text
x
```

Create `visible.txt`:

```text
x
```

```sh
check_file --path /tmp/omni/data --list
```

```text
OK - 2 files match '*' in /tmp/omni/data | 'count'=2;;;0
/tmp/omni/data/.cache-entry (9ms old)
/tmp/omni/data/visible.txt (9ms old)
```

Result: **OK** (exit code 0)

### 75. Folder without read permission

*Linux only.*

A folder with mode `000` cannot be read by a normal user. The check counts what it can read
and reports WARNING by default.

Create `ok.txt`:

```text
readable
```

Create `locked/secret.txt`:

```text
hidden
```

`chmod 000 locked` takes away all permissions on the folder.

```sh
check_file --path /tmp/omni/data --recursive -c 10
```

```text
WARNING - 1 file matches '*' in /tmp/omni/data, 1 unreadable entry | 'count'=1;;10;0 'errors'=1;;;0
error: /tmp/omni/data/locked: Permission denied (os error 13)
```

Result: **WARNING** (exit code 1)

### 76. Creation time on Linux

*Linux only.*

Linux stores the creation time ("birth time") on most filesystems (ext4, XFS, Btrfs, tmpfs),
and the check reads it with `statx` (kernel 4.11 or newer). Unlike on Windows it cannot be
changed afterwards, so the example goes the other way: a file created just now whose
modification time is 3 hours old. On a filesystem without creation times (FAT, many network
filesystems) `--time created` reports UNKNOWN.

The file is created now, its modification time is set to 3 hours ago.

```text
just created
```

```sh
check_file --path /tmp/omni/data --older-than 1h
```

```text
OK - 1 file matches '*' in /tmp/omni/data | 'count'=1;;;0
```

Result: **OK** (exit code 0)

```sh
check_file --path /tmp/omni/data --time created --newer-than 1h -c 1:
```

```text
OK - 1 file matches '*' in /tmp/omni/data | 'count'=1;;1:;0
```

Result: **OK** (exit code 0)

### 77. Symbolic links

*Linux only.*

A symbolic link to a file counts as a file. Its age and size are those of the target. A link to
a folder is not followed when searching recursively, so a link loop cannot hang the check.

Create `data/real.txt` (300 bytes)

`link.txt` points to `data/real.txt`, `data/loop` points back to the parent folder.

```sh
check_file --path /tmp/omni/data --recursive --list
```

```text
OK - 3 files match '*' in /tmp/omni/data | 'count'=3;;;0
/tmp/omni/data/data/real.txt (32ms old)
/tmp/omni/data/link.txt (28ms old)
/tmp/omni/data/data/loop (27ms old)
```

Result: **OK** (exit code 0)

### 78. Upper and lower case on Linux

*Linux only.*

Linux filesystems distinguish `Report.PDF` and `report.pdf` as two files. The name pattern is
still case-insensitive by default, so `*.pdf` finds both; `--case-sensitive` only the lower-case one.

Create `Report.PDF` (10 bytes)

Create `report.pdf` (10 bytes)

```sh
check_file --path /tmp/omni/data --name '*.pdf'
```

```text
OK - 2 files match '*.pdf' in /tmp/omni/data | 'count'=2;;;0
```

Result: **OK** (exit code 0)

```sh
check_file --path /tmp/omni/data --name '*.pdf' --case-sensitive
```

```text
OK - 1 file matches '*.pdf' in /tmp/omni/data | 'count'=1;;;0
```

Result: **OK** (exit code 0)

