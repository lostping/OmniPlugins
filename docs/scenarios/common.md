# Shared options: thresholds, timeout, time windows

Every check understands the same thresholds, the timeout, the weekday and time-window options
and `-v`, `--help`, `--version`. See [Output, exit codes and shared options](../options.md) for
the reference. The scenarios use `check_file` on a folder with five files, because counting
files gives exact, predictable numbers; the options work the same in every check.

Each scenario explains the situation, shows the command with its real output and the resulting state (exit code). Paths of the test data are shown as `C:\omni\data` (Windows) or `/tmp/omni/data` (Linux).

Tested with: Windows 1.1.3.

## Contents

- **Threshold ranges**
  - [1. At most a number: 10](#1-at-most-a-number-10)
  - [2. At least a number: 10:](#2-at-least-a-number-10)
  - [3. Between two numbers: 10:20](#3-between-two-numbers-1020)
  - [4. Alert inside a range: @10:20](#4-alert-inside-a-range-1020)
  - [5. No lower bound: ~:10](#5-no-lower-bound-10)
  - [6. Nothing may be found: 0](#6-nothing-may-be-found-0)
  - [7. WARNING and CRITICAL together](#7-warning-and-critical-together)
  - [8. Lower limits: warn below, critical further below](#8-lower-limits-warn-below-critical-further-below)
  - [9. Invalid ranges](#9-invalid-ranges)
- **Durations and sizes**
  - [10. Durations can be combined](#10-durations-can-be-combined)
  - [11. Size units](#11-size-units)
  - [12. Ambiguous units](#12-ambiguous-units)
- **Timeout**
  - [13. A check that takes too long](#13-a-check-that-takes-too-long)
  - [14. Invalid timeout](#14-invalid-timeout)
- **Weekdays and time windows**
  - [15. Skip a weekday](#15-skip-a-weekday)
  - [16. A range of weekdays, also across the weekend](#16-a-range-of-weekdays-also-across-the-weekend)
  - [17. Check only inside a time window](#17-check-only-inside-a-time-window)
  - [18. Several time windows](#18-several-time-windows)
  - [19. Invalid weekday or time](#19-invalid-weekday-or-time)
- **Help, version and diagnostics**
  - [20. Diagnostics with -v](#20-diagnostics-with--v)
  - [21. Version](#21-version)
  - [22. Help](#22-help)

## Test data

- **five**: a folder with five files `a.txt` to `e.txt` (100 bytes each).

## Threshold ranges

### 1. At most a number: 10

A plain number means "from 0 to this number is fine". `-c 4` alerts above 4, so five files are
CRITICAL; `-c 5` allows exactly five.

Test data: **five** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -c 4
```

```text
CRITICAL - 5 files match '*' in C:\omni\data | 'count'=5;;4;0
```

Result: **CRITICAL** (exit code 2)

```sh
check_file --path C:\omni\data -c 5
```

```text
OK - 5 files match '*' in C:\omni\data | 'count'=5;;5;0
```

Result: **OK** (exit code 0)

### 2. At least a number: 10:

A colon after the number means "at least": `-c 6:` alerts below 6, `-c 5:` is fine with five.

Test data: **five** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -c 6:
```

```text
CRITICAL - 5 files match '*' in C:\omni\data | 'count'=5;;6:;0
```

Result: **CRITICAL** (exit code 2)

```sh
check_file --path C:\omni\data -c 5:
```

```text
OK - 5 files match '*' in C:\omni\data | 'count'=5;;5:;0
```

Result: **OK** (exit code 0)

### 3. Between two numbers: 10:20

`-c 2:4` alerts below 2 and above 4. Both bounds are included.

Test data: **five** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -c 2:4
```

```text
CRITICAL - 5 files match '*' in C:\omni\data | 'count'=5;;2:4;0
```

Result: **CRITICAL** (exit code 2)

```sh
check_file --path C:\omni\data -c 5:9
```

```text
OK - 5 files match '*' in C:\omni\data | 'count'=5;;5:9;0
```

Result: **OK** (exit code 0)

### 4. Alert inside a range: @10:20

With `@` the range says what is bad: `-c @3:7` alerts if the value is from 3 to 7.

Test data: **five** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -c @3:7
```

```text
CRITICAL - 5 files match '*' in C:\omni\data | 'count'=5;;@3:7;0
```

Result: **CRITICAL** (exit code 2)

```sh
check_file --path C:\omni\data -c @6:9
```

```text
OK - 5 files match '*' in C:\omni\data | 'count'=5;;@6:9;0
```

Result: **OK** (exit code 0)

### 5. No lower bound: ~:10

`~` stands for minus infinity: `~:4` alerts only above 4 (negative values would be fine too).

Test data: **five** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -c '~:4'
```

```text
CRITICAL - 5 files match '*' in C:\omni\data | 'count'=5;;~:4;0
```

Result: **CRITICAL** (exit code 2)

### 6. Nothing may be found: 0

`-c 0` alerts as soon as there is anything at all; `-c 1:` as long as there is nothing.

```sh
check_file --path C:\omni\data -c 0
```

```text
OK - 0 files match '*' in C:\omni\data | 'count'=0;;0;0
```

Result: **OK** (exit code 0)

```sh
check_file --path C:\omni\data -c 1:
```

```text
CRITICAL - 0 files match '*' in C:\omni\data | 'count'=0;;1:;0
```

Result: **CRITICAL** (exit code 2)

### 7. WARNING and CRITICAL together

With both thresholds the more severe state wins: five files are above the warning limit 2 and
above the critical limit 4, so the result is CRITICAL, not WARNING.

Test data: **five** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -w 2 -c 4
```

```text
CRITICAL - 5 files match '*' in C:\omni\data | 'count'=5;2;4;0
```

Result: **CRITICAL** (exit code 2)

```sh
check_file --path C:\omni\data -w 2 -c 9
```

```text
WARNING - 5 files match '*' in C:\omni\data | 'count'=5;2;9;0
```

Result: **WARNING** (exit code 1)

### 8. Lower limits: warn below, critical further below

`-w 8: -c 3:` warns below 8 and is critical below 3, the usual form for "there should be enough".

Test data: **five** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -w 8: -c 3:
```

```text
WARNING - 5 files match '*' in C:\omni\data | 'count'=5;8:;3:;0
```

Result: **WARNING** (exit code 1)

### 9. Invalid ranges

Wrong ranges are UNKNOWN with the reason. Wrong options never lead to CRITICAL.

```sh
check_file --path C:\omni\data -c 9:2
```

```text
UNKNOWN - invalid threshold range '9:2': start is greater than end
```

Result: **UNKNOWN** (exit code 3)

```sh
check_file --path C:\omni\data -c ten
```

```text
UNKNOWN - invalid threshold range 'ten': end 'ten': invalid float literal
```

Result: **UNKNOWN** (exit code 3)

## Durations and sizes

### 10. Durations can be combined

Durations know `ms`, `s`, `m`, `h`, `d`, `w`, can be combined (`1h30m`) and have decimals
(`1.5h`). Both mean 90 minutes, so a file that is 2 hours old is older and a file that is
1 hour old is not.

Create `two-hours.txt` (1 bytes, modified 2h ago)

Create `one-hour.txt` (1 bytes, modified 1h ago)

```sh
check_file --path C:\omni\data --older-than 1h30m
```

```text
OK - 1 file matches '*' in C:\omni\data | 'count'=1;;;0
```

Result: **OK** (exit code 0)

```sh
check_file --path C:\omni\data --older-than 1.5h
```

```text
OK - 1 file matches '*' in C:\omni\data | 'count'=1;;;0
```

Result: **OK** (exit code 0)

```sh
check_file --path C:\omni\data --older-than 90m
```

```text
OK - 1 file matches '*' in C:\omni\data | 'count'=1;;;0
```

Result: **OK** (exit code 0)

### 11. Size units

`KB`, `MB`, `GB` are multiples of 1000, `KiB`, `MiB`, `GiB` of 1024; case does not matter and
decimals are allowed. Performance data always reports bytes: `0.25KiB` is 256 bytes.

Test data: **five** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data --mode dirsize -w 0.25KiB -c 1kb
```

```text
WARNING - total size 500 B of 5 files matching '*' in C:\omni\data | 'size'=500B;256;1000;0 'count'=5;;;0
```

Result: **WARNING** (exit code 1)

### 12. Ambiguous units

`10G` could mean GB or GiB and is rejected. A wrong duration unit is rejected as well.

```sh
check_file --path C:\omni\data --mode dirsize -c 10G
```

```text
UNKNOWN - invalid threshold range '10G': end '10G': invalid size unit 'G' in '10G' (ambiguous: use GB for 1000-based or GiB for 1024-based)
```

Result: **UNKNOWN** (exit code 3)

```sh
check_file --path C:\omni\data --older-than 5x
```

```text
UNKNOWN - invalid --older-than: invalid duration unit 'x' in '5x' (use ms, s, m, h, d, w)
```

Result: **UNKNOWN** (exit code 3)

## Timeout

### 13. A check that takes too long

`-t` (`--timeout`, default `30s`) limits the run time. A check that does not finish in time
reports UNKNOWN instead of hanging the monitoring. Here `check_perfcounter` would need 10 seconds
for its samples, but may take only 2.

```sh
check_perfcounter --counter '\Memory\Available MBytes' --samples 10 --timeout 2s
```

```text
UNKNOWN - check timed out after 2s
```

Result: **UNKNOWN** (exit code 3)

### 14. Invalid timeout

The timeout is a duration like `30s` or `2m`.

```sh
check_file --path C:\omni\data -t 30x
```

```text
UNKNOWN - invalid --timeout: invalid duration unit 'x' in '30x' (use ms, s, m, h, d, w)
```

Result: **UNKNOWN** (exit code 3)

## Weekdays and time windows

### 15. Skip a weekday

`--skip-weekday` names days without checks; the check then reports OK without running. The
scenario uses the current weekday; on any other day the check runs normally.

Test data: **five** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -c 0 --skip-weekday Wed
```

```text
OK - check suppressed on Wed
```

Result: **OK** (exit code 0)

With tomorrow's weekday the check runs today:

```sh
check_file --path C:\omni\data -c 0 --skip-weekday Thu
```

```text
CRITICAL - 5 files match '*' in C:\omni\data | 'count'=5;;0;0
```

Result: **CRITICAL** (exit code 2)

### 16. A range of weekdays, also across the weekend

Ranges like `Sat-Sun` or `Fri-Mon` are possible and may wrap around the end of the week. Skipping all seven days is rejected.

Test data: **five** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -c 0 --skip-weekday Wed-Wed
```

```text
OK - check suppressed on Wed
```

Result: **OK** (exit code 0)

```sh
check_file --path C:\omni\data -c 0 --skip-weekday Mon-Sun
```

```text
UNKNOWN - all weekdays are skipped; the check would never run
```

Result: **UNKNOWN** (exit code 3)

### 17. Check only inside a time window

`--only-between` limits the check to local time windows; outside it reports OK. A window includes
its start and excludes its end and may cross midnight. The scenario uses windows relative to the
current time.

Test data: **five** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -c 0 --only-between 20:00-22:00
```

```text
OK - check suppressed outside of 20:00-22:00
```

Result: **OK** (exit code 0)

Inside the window the check runs:

```sh
check_file --path C:\omni\data -c 0 --only-between 22:00-00:00
```

```text
CRITICAL - 5 files match '*' in C:\omni\data | 'count'=5;;0;0
```

Result: **CRITICAL** (exit code 2)

### 18. Several time windows

Several windows are separated by commas; the check runs if the current time is in any of them.

Test data: **five** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -c 0 --only-between 18:00-19:00,22:00-00:00
```

```text
CRITICAL - 5 files match '*' in C:\omni\data | 'count'=5;;0;0
```

Result: **CRITICAL** (exit code 2)

### 19. Invalid weekday or time

Weekdays are written `Mon` … `Sun`, times `HH:MM` from `00:00` to `24:00`.

```sh
check_file --path C:\omni\data --skip-weekday Mo
```

```text
UNKNOWN - invalid weekday 'Mo': use Mon..Sun
```

Result: **UNKNOWN** (exit code 3)

```sh
check_file --path C:\omni\data --only-between 25:00-26:00
```

```text
UNKNOWN - time window '25:00-26:00': invalid hour in '25:00'
```

Result: **UNKNOWN** (exit code 3)

## Help, version and diagnostics

### 20. Diagnostics with -v

`-v` writes diagnostics to stderr (`-vv` for more), the normal output on stdout stays unchanged,
so the check can be debugged on the command line without changing what Icinga sees.

Test data: **five** (see [Test data](#test-data)).

```sh
check_file --path C:\omni\data -c 9 -v
```

```text
OK - 5 files match '*' in C:\omni\data | 'count'=5;;9;0
[debug] timeout 30s
[debug] path 'C:\omni\data', name '*'
```

Result: **OK** (exit code 0)

### 21. Version

`--version` (`-V`) prints the version.

```sh
check_file --version
```

```text
check_file 1.1.3
```

Result: **OK** (exit code 0)

### 22. Help

`--help` (`-h`) lists all options with examples. (The full text is not shown here.)

```sh
check_file --help
```

Result: **OK** (exit code 0)

