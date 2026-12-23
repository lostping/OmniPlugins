# check_perfcounter scenarios

`check_perfcounter` reads Windows performance counters, the same values Performance Monitor and
`typeperf` show. See [check_perfcounter](../check_perfcounter.md) for the full option reference.

Most scenarios read the counters of small test programs (`omni-worker`, `omni-hog`, `omni-burn`)
started from `C:\omni\data`, so the values are predictable. Values of the whole machine (CPU,
memory, disks) are those of the test machine at the time of the run.

Each scenario explains the situation, shows the command with its real output and the resulting state (exit code). Paths of the test data are shown as `C:\omni\data` (Windows) or `/tmp/omni/data` (Linux).

Tested with: Windows 1.1.3.

## Contents

- **Values of the whole machine**
  - [1. Just measure](#1-just-measure)
  - [2. CPU usage of the machine](#2-cpu-usage-of-the-machine)
  - [3. Free memory must not fall too low](#3-free-memory-must-not-fall-too-low)
  - [4. Free space of one drive](#4-free-space-of-one-drive)
  - [5. All drives at once](#5-all-drives-at-once)
  - [6. The fullest drive as one value](#6-the-fullest-drive-as-one-value)
  - [7. Several counters with the same limits](#7-several-counters-with-the-same-limits)
- **Counters of processes**
  - [8. Several processes with the same name](#8-several-processes-with-the-same-name)
  - [9. Memory of all instances together](#9-memory-of-all-instances-together)
  - [10. The biggest single process](#10-the-biggest-single-process)
  - [11. CPU of one process can exceed 100 %](#11-cpu-of-one-process-can-exceed-100-)
- **Several samples**
  - [12. Average of several samples](#12-average-of-several-samples)
  - [13. Median, robust against short peaks](#13-median-robust-against-short-peaks)
  - [14. The highest of several samples](#14-the-highest-of-several-samples)
- **Missing counters**
  - [15. An instance that does not exist](#15-an-instance-that-does-not-exist)
  - [16. A missing instance is critical](#16-a-missing-instance-is-critical)
  - [17. An optional counter may be missing](#17-an-optional-counter-may-be-missing)
  - [18. A misspelled counter](#18-a-misspelled-counter)
  - [19. Not a counter path](#19-not-a-counter-path)
- **Language of the counter names**
  - [20. English names work in every language](#20-english-names-work-in-every-language)
  - [21. Localized names](#21-localized-names)
  - [22. Localized name without --localized](#22-localized-name-without---localized)
- **Wrong options**
  - [23. Unknown reduction](#23-unknown-reduction)
  - [24. Too many samples](#24-too-many-samples)
- **Checking only at certain times**
  - [25. Only outside the backup window](#25-only-outside-the-backup-window)

## Test data

- **burn**: the test program `omni-burn`, which keeps one CPU core busy.
- **hog**: the test program `omni-hog`, which holds 200 MiB (209,715,200 bytes) of memory.
- **workers**: two running copies of the test program `omni-worker`.

## Values of the whole machine

### 1. Just measure

Without thresholds the check only measures and is always OK. Every counter becomes one
performance data value, ready for graphs.

```sh
check_perfcounter --counter '\Processor(_Total)\% Processor Time' --counter '\Memory\Available MBytes'
```

```text
OK - \Processor(_Total)\% Processor Time = 5.1493, \Memory\Available MBytes = 13407 | '\Processor(_Total)\% Processor Time'=5.1493 '\Memory\Available MBytes'=13407
```

Result: **OK** (exit code 0)

### 2. CPU usage of the machine

`\Processor(_Total)\% Processor Time` is the CPU usage over all cores. It is a rate, so the
check measures twice, one `--interval` (default 1 second) apart. Above 80 % is a WARNING, above
95 % CRITICAL.

```sh
check_perfcounter --counter '\Processor(_Total)\% Processor Time' -w 80 -c 95
```

```text
OK - \Processor(_Total)\% Processor Time = 10.7207 | '\Processor(_Total)\% Processor Time'=10.7207;80;95
```

Result: **OK** (exit code 0)

### 3. Free memory must not fall too low

`\Memory\Available MBytes` with `-w 2048: -c 1024:`: below 2,048 MB available is a WARNING,
below 1,024 MB CRITICAL. The colon means "at least".

```sh
check_perfcounter --counter '\Memory\Available MBytes' -w 2048: -c 1024:
```

```text
OK - \Memory\Available MBytes = 13408 | '\Memory\Available MBytes'=13408;2048:;1024:
```

Result: **OK** (exit code 0)

### 4. Free space of one drive

`\LogicalDisk(C:)\% Free Space` with `-w 20: -c 10:`: less than 20 % free is a WARNING, less than 10 % CRITICAL.

```sh
check_perfcounter --counter '\LogicalDisk(C:)\% Free Space' -w 20: -c 10:
```

```text
OK - \LogicalDisk(C:)\% Free Space = 32.5866 | '\LogicalDisk(C:)\% Free Space'=32.5866;20:;10:
```

Result: **OK** (exit code 0)

### 5. All drives at once

`*` as the instance checks every drive on its own. `--list` shows each value with its state.
The worst state counts; on the test machine drive F: has less than 20 % free space.

```sh
check_perfcounter --counter '\LogicalDisk(*)\% Free Space' -w 20: -c 5: --list
```

```text
WARNING - \LogicalDisk(D:)\% Free Space = 18.4383, \LogicalDisk(F:)\% Free Space = 9.815, \LogicalDisk(HarddiskVolume3)\% Free Space = 10.9733 | '\LogicalDisk(C:)\% Free Space'=32.5866;20:;5: '\LogicalDisk(D:)\% Free Space'=18.4383;20:;5: '\LogicalDisk(E:)\% Free Space'=42.3367;20:;5: '\LogicalDisk(F:)\% Free Space'=9.815;20:;5: '\LogicalDisk(HarddiskVolume3)\% Free Space'=10.9733;20:;5: '\LogicalDisk(_Total)\% Free Space'=20.645;20:;5:
[OK] \LogicalDisk(C:)\% Free Space = 32.5866
[WARNING] \LogicalDisk(D:)\% Free Space = 18.4383
[OK] \LogicalDisk(E:)\% Free Space = 42.3367
[WARNING] \LogicalDisk(F:)\% Free Space = 9.815
[WARNING] \LogicalDisk(HarddiskVolume3)\% Free Space = 10.9733
[OK] \LogicalDisk(_Total)\% Free Space = 20.645
```

Result: **WARNING** (exit code 1)

### 6. The fullest drive as one value

`--aggregate min` combines all instances into one value: the smallest free space of all drives (and `_Total`).

```sh
check_perfcounter --counter '\LogicalDisk(*)\% Free Space' --aggregate min -w 20: -c 5:
```

```text
WARNING - \LogicalDisk(*)\% Free Space (min) = 9.815 | '\LogicalDisk(*)\% Free Space (min)'=9.815;20:;5:
```

Result: **WARNING** (exit code 1)

### 7. Several counters with the same limits

All counters of one call share the thresholds, so this suits counters with the same unit, e.g. two drives.

```sh
check_perfcounter --counter '\LogicalDisk(C:)\% Free Space' --counter '\LogicalDisk(D:)\% Free Space' -w 10: -c 5:
```

```text
OK - \LogicalDisk(C:)\% Free Space = 32.5866, \LogicalDisk(D:)\% Free Space = 18.4383 | '\LogicalDisk(C:)\% Free Space'=32.5866;10:;5: '\LogicalDisk(D:)\% Free Space'=18.4383;10:;5:
```

Result: **OK** (exit code 0)

## Counters of processes

### 8. Several processes with the same name

Processes with the same name are numbered like in Performance Monitor: `omni-worker`,
`omni-worker#1`, … With `omni-worker*` all of them are checked.

Test data: **workers** (see [Test data](#test-data)).

```sh
check_perfcounter --counter '\Process(omni-worker*)\Handle Count' -w 5000 -c 10000 --list
```

```text
OK - \Process(omni-worker)\Handle Count = 62, \Process(omni-worker#1)\Handle Count = 62 | '\Process(omni-worker)\Handle Count'=62;5000;10000 '\Process(omni-worker#1)\Handle Count'=62;5000;10000
[OK] \Process(omni-worker)\Handle Count = 62
[OK] \Process(omni-worker#1)\Handle Count = 62
```

Result: **OK** (exit code 0)

### 9. Memory of all instances together

`--aggregate sum` adds the values of all instances. The working set (memory) of the test program
is 200 MiB, so more than 100 MB is a WARNING here. The value is in bytes.

Test data: **hog** (see [Test data](#test-data)).

```sh
check_perfcounter --counter '\Process(omni-hog*)\Working Set' --aggregate sum -w 100000000 -c 1000000000
```

```text
WARNING - \Process(omni-hog*)\Working Set (sum) = 214056960 | '\Process(omni-hog*)\Working Set (sum)'=214056960;100000000;1000000000
```

Result: **WARNING** (exit code 1)

### 10. The biggest single process

`--aggregate max` checks the largest instance, e.g. the biggest of many worker processes.

Test data: **workers** (see [Test data](#test-data)).

```sh
check_perfcounter --counter '\Process(omni-worker*)\Working Set' --aggregate max -c 100000000
```

```text
OK - \Process(omni-worker*)\Working Set (max) = 4337664 | '\Process(omni-worker*)\Working Set (max)'=4337664;;100000000
```

Result: **OK** (exit code 0)

### 11. CPU of one process can exceed 100 %

`\Process(...)\% Processor Time` counts per core: a program that keeps one core busy shows about
100 %, one that keeps two cores busy about 200 %. The values are not capped.

Test data: **burn** (see [Test data](#test-data)).

```sh
check_perfcounter --counter '\Process(omni-burn)\% Processor Time' -w 50 -c 150
```

```text
WARNING - \Process(omni-burn)\% Processor Time = 99.637 | '\Process(omni-burn)\% Processor Time'=99.637;50;150
```

Result: **WARNING** (exit code 1)

## Several samples

### 12. Average of several samples

`--samples 3` takes three values one second apart and checks their average (default `--reduce avg`).

Test data: **burn** (see [Test data](#test-data)).

```sh
check_perfcounter --counter '\Process(omni-burn)\% Processor Time' --samples 3 -w 50 -c 150
```

```text
WARNING - \Process(omni-burn)\% Processor Time = 99.6084 | '\Process(omni-burn)\% Processor Time'=99.6084;50;150
```

Result: **WARNING** (exit code 1)

### 13. Median, robust against short peaks

`--reduce median` with 5 samples 500 ms apart ignores single outliers.

```sh
check_perfcounter --counter '\Processor(_Total)\% Processor Time' --samples 5 --interval 500ms --reduce median -w 80 -c 95
```

```text
OK - \Processor(_Total)\% Processor Time = 7.1693 | '\Processor(_Total)\% Processor Time'=7.1693;80;95
```

Result: **OK** (exit code 0)

### 14. The highest of several samples

`--reduce max` alerts if any of the samples is above the limit; `min` and `last` work the same way.

Test data: **burn** (see [Test data](#test-data)).

```sh
check_perfcounter --counter '\Process(omni-burn)\% Processor Time' --samples 3 --interval 500ms --reduce max -w 50 -c 150
```

```text
WARNING - \Process(omni-burn)\% Processor Time = 99.2211 | '\Process(omni-burn)\% Processor Time'=99.2211;50;150
```

Result: **WARNING** (exit code 1)

```sh
check_perfcounter --counter '\Process(omni-burn)\% Processor Time' --samples 3 --interval 500ms --reduce min -w 50 -c 150
```

```text
WARNING - \Process(omni-burn)\% Processor Time = 77.4061 | '\Process(omni-burn)\% Processor Time'=77.4061;50;150
```

Result: **WARNING** (exit code 1)

## Missing counters

### 15. An instance that does not exist

If a counter or instance does not exist, the check reports UNKNOWN by default: the value cannot
be measured. A stopped process has no instance, for example.

```sh
check_perfcounter --counter '\Process(omni-worker)\Handle Count' -c 10000
```

```text
UNKNOWN - missing: \Process(omni-worker)\Handle Count: instance not found
[MISSING] \Process(omni-worker)\Handle Count: instance not found
```

Result: **UNKNOWN** (exit code 3)

### 16. A missing instance is critical

`--missing critical` turns a missing instance into CRITICAL, for example the counters of a SQL
Server instance that is not running.

```sh
check_perfcounter --counter '\Process(omni-worker)\Handle Count' --missing critical -c 10000
```

```text
CRITICAL - missing: \Process(omni-worker)\Handle Count: instance not found
[MISSING] \Process(omni-worker)\Handle Count: instance not found
```

Result: **CRITICAL** (exit code 2)

### 17. An optional counter may be missing

With `--missing ok` a missing counter is only listed; the other counters decide the state.

```sh
check_perfcounter --counter '\LogicalDisk(C:)\% Free Space' --counter '\LogicalDisk(Q:)\% Free Space' --missing ok -c 5:
```

```text
OK - missing: \LogicalDisk(Q:)\% Free Space: instance not found, \LogicalDisk(C:)\% Free Space = 32.586 | '\LogicalDisk(C:)\% Free Space'=32.586;;5:
[MISSING] \LogicalDisk(Q:)\% Free Space: instance not found
```

Result: **OK** (exit code 0)

### 18. A misspelled counter

A counter object that does not exist (typo, software not installed) is reported in the same way.

```sh
check_perfcounter --counter '\Procesor(_Total)\% Processor Time'
```

```text
UNKNOWN - missing: \Procesor(_Total)\% Processor Time: object not found
[MISSING] \Procesor(_Total)\% Processor Time: object not found
```

Result: **UNKNOWN** (exit code 3)

### 19. Not a counter path

A counter path has the form `\Object(Instance)\Counter`. Anything else is an invalid path.

```sh
check_perfcounter --counter Processor
```

```text
UNKNOWN - missing: Processor: invalid counter path
[MISSING] Processor: invalid counter path
```

Result: **UNKNOWN** (exit code 3)

## Language of the counter names

### 20. English names work in every language

By default the paths are English, so one configuration works on a German, French or English
Windows. The test machine runs a German Windows.

```sh
check_perfcounter --counter '\Processor(_Total)\% Processor Time'
```

```text
OK - \Processor(_Total)\% Processor Time = 10.6535 | '\Processor(_Total)\% Processor Time'=10.6535
```

Result: **OK** (exit code 0)

### 21. Localized names

With `--localized` the names of the installed language are used, as Performance Monitor shows
them, e.g. for configurations taken over from older tools. These names only work on a Windows in
that language.

```sh
check_perfcounter --localized --counter '\Prozessor(_Total)\Prozessorzeit (%)' -w 80 -c 95
```

```text
OK - \Prozessor(_Total)\Prozessorzeit (%) = 5.851 | '\Prozessor(_Total)\Prozessorzeit (%)'=5.851;80;95
```

Result: **OK** (exit code 0)

```sh
check_perfcounter --localized --counter '\Arbeitsspeicher\Verfügbare MB' -c 1024:
```

```text
OK - \Arbeitsspeicher\Verfügbare MB = 13002 | '\Arbeitsspeicher\Verfügbare MB'=13002;;1024:
```

Result: **OK** (exit code 0)

### 22. Localized name without --localized

A German path without `--localized` is not found, because the check expects English names.

```sh
check_perfcounter --counter '\Prozessor(_Total)\Prozessorzeit (%)'
```

```text
UNKNOWN - missing: \Prozessor(_Total)\Prozessorzeit (%): object not found
[MISSING] \Prozessor(_Total)\Prozessorzeit (%): object not found
```

Result: **UNKNOWN** (exit code 3)

## Wrong options

### 23. Unknown reduction

Valid values for `--reduce` are `avg`, `median`, `min`, `max` and `last`.

```sh
check_perfcounter --counter '\Memory\Available MBytes' --reduce mean
```

```text
UNKNOWN - invalid arguments: invalid value 'mean' for '--reduce <REDUCE>'
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

### 24. Too many samples

At most 600 samples are allowed.

```sh
check_perfcounter --counter '\Memory\Available MBytes' --samples 1000
```

```text
UNKNOWN - invalid arguments: invalid value '1000' for '--samples <SAMPLES>': 1000 is not in 1..=600
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

## Checking only at certain times

### 25. Only outside the backup window

Outside the time window the check reports OK without measuring.

```sh
check_perfcounter --counter '\Processor(_Total)\% Processor Time' -c 0 --only-between 19:58-21:58
```

```text
OK - check suppressed outside of 19:58-21:58
```

Result: **OK** (exit code 0)

