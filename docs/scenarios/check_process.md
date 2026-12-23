# check_process scenarios

`check_process` counts running processes and checks how much memory and CPU they use. See
[check_process](../check_process.md) for the full option reference.

The scenarios start small test programs (`omni-worker`, `omni-hog`, `omni-burn`) from the folder
`C:\omni\data`, so the results do not depend on what else runs on the machine. Process IDs,
memory and CPU values differ from run to run. The scenarios were run on Windows; Linux behaves
the same, the differences are shown in [Linux specifics](#linux-specifics).

Each scenario explains the situation, shows the command with its real output and the resulting state (exit code). Paths of the test data are shown as `C:\omni\data` (Windows) or `/tmp/omni/data` (Linux).

Tested with: Windows 1.1.3, Linux 1.1.3.

## Contents

- **Is a program running?**
  - [1. A program must run](#1-a-program-must-run)
  - [2. The program does not run](#2-the-program-does-not-run)
  - [3. Show the matching processes](#3-show-the-matching-processes)
  - [4. Names are compared as parts by default](#4-names-are-compared-as-parts-by-default)
  - [5. Exact name](#5-exact-name)
  - [6. A program started with a certain argument](#6-a-program-started-with-a-certain-argument)
  - [7. Exactly one instance](#7-exactly-one-instance)
  - [8. A number of workers within a band](#8-a-number-of-workers-within-a-band)
- **Something must not run**
  - [9. A program must not run at all](#9-a-program-must-not-run-at-all)
  - [10. Nothing is running, as it should be](#10-nothing-is-running-as-it-should-be)
  - [11. Not too many in parallel](#11-not-too-many-in-parallel)
- **Filtering by path, user and more**
  - [12. Only programs from a certain folder](#12-only-programs-from-a-certain-folder)
  - [13. One exact program file](#13-one-exact-program-file)
  - [14. Processes of a certain user](#14-processes-of-a-certain-user)
  - [15. Leave out some instances](#15-leave-out-some-instances)
  - [16. Regular expression on the command line](#16-regular-expression-on-the-command-line)
  - [17. Exact case](#17-exact-case)
  - [18. All filters must match](#18-all-filters-must-match)
- **Memory and CPU**
  - [19. Memory usage](#19-memory-usage)
  - [20. Memory of several processes together](#20-memory-of-several-processes-together)
  - [21. CPU usage](#21-cpu-usage)
  - [22. Longer CPU measurement](#22-longer-cpu-measurement)
  - [23. An idle program](#23-an-idle-program)
- **Overview**
  - [24. Number of all processes](#24-number-of-all-processes)
- **Wrong options**
  - [25. Unknown metric](#25-unknown-metric)
  - [26. Invalid regular expression](#26-invalid-regular-expression)
  - [27. Memory limit without a valid unit](#27-memory-limit-without-a-valid-unit)
- **Checking only at certain times**
  - [28. Not on certain days](#28-not-on-certain-days)
- **Linux specifics**
  - [29. Names longer than 15 characters](#29-names-longer-than-15-characters)
  - [30. Processes of root](#30-processes-of-root)
  - [31. Processes of other users without root](#31-processes-of-other-users-without-root)
  - [32. Program path on Linux](#32-program-path-on-linux)

## Test data

- **worker**: one running test program `omni-worker` with the command line `omni-worker helper sleep 120 --queue high`.
- **workers**: three running copies of the test program `omni-worker` (command lines with `--queue high`,
`--queue low` and `--queue test`) and one `omni-worker-2`.

## Is a program running?

### 1. A program must run

Without thresholds the check requires at least one matching process (the same as `-c 1:`). The
status line also shows the memory and CPU usage of the matching processes.

Test data: **worker** (see [Test data](#test-data)).

```sh
check_process --name omni-worker
```

```text
OK - 1 process matches name 'omni-worker' (4.14 MiB, 0% CPU) | 'count'=1;;1:;0 'memory'=4337664B;;;0 'cpu'=0%;;;0;100
```

Result: **OK** (exit code 0)

### 2. The program does not run

If no process matches, the check is CRITICAL: the program has stopped or was never started.

```sh
check_process --name omni-worker
```

```text
CRITICAL - 0 processes match name 'omni-worker' (0 B, 0% CPU) | 'count'=0;;1:;0 'memory'=0B;;;0 'cpu'=0%;;;0;100
```

Result: **CRITICAL** (exit code 2)

### 3. Show the matching processes

`--list` shows each matching process with PID, user, command line, memory and CPU.

Test data: **worker** (see [Test data](#test-data)).

```sh
check_process --name omni-worker --list
```

```text
OK - 1 process matches name 'omni-worker' (4.13 MiB, 0% CPU) | 'count'=1;;1:;0 'memory'=4333568B;;;0 'cpu'=0%;;;0;100
pid 14656 [svc_monitor] omni-worker.exe: C:\omni\data\omni-worker.exe helper sleep 120 --queue high (4.13 MiB, 0.00% CPU)
```

Result: **OK** (exit code 0)

### 4. Names are compared as parts by default

By default `--name` matches any process whose name *contains* the text. `omni-worker` therefore
finds the three `omni-worker` processes and `omni-worker-2`.

Test data: **workers** (see [Test data](#test-data)).

```sh
check_process --name omni-worker
```

```text
OK - 4 processes match name 'omni-worker' (16.54 MiB, 0% CPU) | 'count'=4;;1:;0 'memory'=17346560B;;;0 'cpu'=0%;;;0;100
```

Result: **OK** (exit code 0)

### 5. Exact name

`--match exact` requires the whole name. `.exe` is optional on Windows: `omni-worker` and
`omni-worker.exe` both find only the three `omni-worker` processes.

Test data: **workers** (see [Test data](#test-data)).

```sh
check_process --name omni-worker --match exact
```

```text
OK - 3 processes match name 'omni-worker' (12.41 MiB, 0% CPU) | 'count'=3;;1:;0 'memory'=13017088B;;;0 'cpu'=0%;;;0;100
```

Result: **OK** (exit code 0)

```sh
check_process --name omni-worker.exe --match exact
```

```text
OK - 3 processes match name 'omni-worker.exe' (12.41 MiB, 0% CPU) | 'count'=3;;1:;0 'memory'=13017088B;;;0 'cpu'=0%;;;0;100
```

Result: **OK** (exit code 0)

### 6. A program started with a certain argument

Many programs run several times with different arguments (Java applications, workers).
`--cmdline` picks the instance by its command line.

Test data: **workers** (see [Test data](#test-data)).

```sh
check_process --name omni-worker --cmdline 'queue high' --list
```

```text
OK - 1 process matches name 'omni-worker' and cmdline 'queue high' (4.14 MiB, 0% CPU) | 'count'=1;;1:;0 'memory'=4337664B;;;0 'cpu'=0%;;;0;100
pid 28452 [svc_monitor] omni-worker.exe: C:\omni\data\omni-worker.exe helper sleep 120 --queue high (4.14 MiB, 0.00% CPU)
```

Result: **OK** (exit code 0)

### 7. Exactly one instance

`-c 1:1` requires exactly one process. A second instance is CRITICAL just like none.

Test data: **worker** (see [Test data](#test-data)).

```sh
check_process --name omni-worker --match exact -c 1:1
```

```text
OK - 1 process matches name 'omni-worker' (4.14 MiB, 0% CPU) | 'count'=1;;1:1;0 'memory'=4337664B;;;0 'cpu'=0%;;;0;100
```

Result: **OK** (exit code 0)

A second instance is started:

```sh
check_process --name omni-worker --match exact -c 1:1
```

```text
CRITICAL - 2 processes match name 'omni-worker' (8.27 MiB, 0% CPU) | 'count'=2;;1:1;0 'memory'=8671232B;;;0 'cpu'=0%;;;0;100
```

Result: **CRITICAL** (exit code 2)

### 8. A number of workers within a band

`-w 4:8 -c 1:10`: 4 to 8 workers are normal; 1 to 3 or 9 to 10 are a WARNING; none or more than
10 are CRITICAL. With three workers the check warns.

Test data: **workers** (see [Test data](#test-data)).

```sh
check_process --name omni-worker --match exact -w 4:8 -c 1:10
```

```text
WARNING - 3 processes match name 'omni-worker' (12.41 MiB, 0% CPU) | 'count'=3;4:8;1:10;0 'memory'=13008896B;;;0 'cpu'=0%;;;0;100
```

Result: **WARNING** (exit code 1)

## Something must not run

### 9. A program must not run at all

`-c 0`: any matching process is CRITICAL, for example a forgotten conversion job that slows the server down.

Test data: **worker** (see [Test data](#test-data)).

```sh
check_process --name omni-worker -c 0
```

```text
CRITICAL - 1 process matches name 'omni-worker' (4.14 MiB, 0% CPU) | 'count'=1;;0;0 'memory'=4337664B;;;0 'cpu'=0%;;;0;100
```

Result: **CRITICAL** (exit code 2)

### 10. Nothing is running, as it should be

With `-c 0` and no matching process the check is OK.

```sh
check_process --name omni-worker -c 0
```

```text
OK - 0 processes match name 'omni-worker' (0 B, 0% CPU) | 'count'=0;;0;0 'memory'=0B;;;0 'cpu'=0%;;;0;100
```

Result: **OK** (exit code 0)

### 11. Not too many in parallel

`-w 1 -c 2`: one job is fine, two are a WARNING, more than two CRITICAL.

Test data: **workers** (see [Test data](#test-data)).

```sh
check_process --name omni-worker --match exact -w 1 -c 2
```

```text
CRITICAL - 3 processes match name 'omni-worker' (12.41 MiB, 0% CPU) | 'count'=3;1;2;0 'memory'=13012992B;;;0 'cpu'=0%;;;0;100
```

Result: **CRITICAL** (exit code 2)

## Filtering by path, user and more

### 12. Only programs from a certain folder

`--path` compares the full path of the program file. With `--match glob`, `*` matches anything;
a program of the same name in another folder does not count.

Test data: **worker** (see [Test data](#test-data)).

```sh
check_process --path 'C:\omni\data\*' --match glob
```

```text
OK - 1 process matches path 'C:\omni\data\*' (4.13 MiB, 0% CPU) | 'count'=1;;1:;0 'memory'=4333568B;;;0 'cpu'=0%;;;0;100
```

Result: **OK** (exit code 0)

### 13. One exact program file

With `--match exact` the full path must match exactly (case does not matter).

Test data: **worker** (see [Test data](#test-data)).

```sh
check_process --path 'C:\omni\data\OMNI-WORKER.EXE' --match exact
```

```text
OK - 1 process matches path 'C:\omni\data\OMNI-WORKER.EXE' (4.14 MiB, 0% CPU) | 'count'=1;;1:;0 'memory'=4341760B;;;0 'cpu'=0%;;;0;100
```

Result: **OK** (exit code 0)

### 14. Processes of a certain user

`--user` only counts processes of one account, for example a service account. On Windows the name
can be given with or without the domain.

Test data: **worker** (see [Test data](#test-data)).

```sh
check_process --name omni-worker --user svc_monitor
```

```text
OK - 1 process matches name 'omni-worker' and user 'svc_monitor' (4.13 MiB, 0% CPU) | 'count'=1;;1:;0 'memory'=4333568B;;;0 'cpu'=0%;;;0;100
```

Result: **OK** (exit code 0)

```sh
check_process --name omni-worker --user nobody_here
```

```text
CRITICAL - 0 processes match name 'omni-worker' and user 'nobody_here' (0 B, 0% CPU) | 'count'=0;;1:;0 'memory'=0B;;;0 'cpu'=0%;;;0;100
```

Result: **CRITICAL** (exit code 2)

### 15. Leave out some instances

`--exclude` skips processes whose name, path or command line contains the text, e.g. test
instances. Like all patterns it follows `--match`, so with `--match exact` it would have to be
the whole name; here the default (part of the text) is used.

Test data: **workers** (see [Test data](#test-data)).

```sh
check_process --cmdline queue --exclude test --list
```

```text
OK - 2 processes match cmdline 'queue' (8.26 MiB, 0% CPU) | 'count'=2;;1:;0 'memory'=8663040B;;;0 'cpu'=0%;;;0;100
pid 4824 [svc_monitor] omni-worker.exe: C:\omni\data\omni-worker.exe helper sleep 120 --queue low (4.13 MiB, 0.00% CPU)
pid 36816 [svc_monitor] omni-worker.exe: C:\omni\data\omni-worker.exe helper sleep 120 --queue high (4.13 MiB, 0.00% CPU)
```

Result: **OK** (exit code 0)

### 16. Regular expression on the command line

`--match regex` makes all patterns regular expressions: `queue (high|low)` finds two of the workers.

Test data: **workers** (see [Test data](#test-data)).

```sh
check_process --cmdline 'queue (high|low)' --match regex -w 2: -c 1:
```

```text
OK - 2 processes match cmdline 'queue (high¦low)' (8.28 MiB, 0% CPU) | 'count'=2;2:;1:;0 'memory'=8679424B;;;0 'cpu'=0%;;;0;100
```

Result: **OK** (exit code 0)

### 17. Exact case

Matching ignores case by default. With `--case-sensitive`, `OMNI-WORKER` no longer matches `omni-worker`.

Test data: **worker** (see [Test data](#test-data)).

```sh
check_process --name OMNI-WORKER
```

```text
OK - 1 process matches name 'OMNI-WORKER' (4.14 MiB, 0% CPU) | 'count'=1;;1:;0 'memory'=4337664B;;;0 'cpu'=0%;;;0;100
```

Result: **OK** (exit code 0)

```sh
check_process --name OMNI-WORKER --case-sensitive
```

```text
CRITICAL - 0 processes match name 'OMNI-WORKER' (0 B, 0% CPU) | 'count'=0;;1:;0 'memory'=0B;;;0 'cpu'=0%;;;0;100
```

Result: **CRITICAL** (exit code 2)

### 18. All filters must match

Several filters are combined: a process counts only if it matches all of them.

Test data: **workers** (see [Test data](#test-data)).

```sh
check_process --name omni-worker-2 --cmdline 'queue high'
```

```text
CRITICAL - 0 processes match name 'omni-worker-2' and cmdline 'queue high' (0 B, 0% CPU) | 'count'=0;;1:;0 'memory'=0B;;;0 'cpu'=0%;;;0;100
```

Result: **CRITICAL** (exit code 2)

## Memory and CPU

### 19. Memory usage

`--metric memory` checks the memory of all matching processes together. The test program holds
200 MiB; above 100 MB is a WARNING, above 1 GB CRITICAL.

Start `omni-hog`, which holds 200 MiB of memory.

```sh
check_process --name omni-hog --metric memory -w 100MB -c 1GB --list
```

```text
WARNING - 1 process matches name 'omni-hog' (204.14 MiB, 0% CPU) | 'count'=1;;;0 'memory'=214056960B;100000000;1000000000;0 'cpu'=0%;;;0;100
pid 16540 [svc_monitor] omni-hog.exe: C:\omni\data\omni-hog.exe helper hog 200 120 (204.14 MiB, 0.00% CPU)
```

Result: **WARNING** (exit code 1)

### 20. Memory of several processes together

The memory of all matching processes is added up, e.g. all worker processes of a web server. Binary units like `MiB` work too.

Start two copies of `omni-hog` with 100 MiB each.

```sh
check_process --name omni-hog --metric memory -w 150MiB -c 500MiB
```

```text
WARNING - 2 processes match name 'omni-hog' (208.28 MiB, 0% CPU) | 'count'=2;;;0 'memory'=218394624B;157286400;524288000;0 'cpu'=0%;;;0;100
```

Result: **WARNING** (exit code 1)

### 21. CPU usage

`--metric cpu` measures the CPU usage in percent of the **whole machine**, no matter how many
cores it has. The test program keeps one core busy; on the 12-thread test machine that is about
8 %. Above 2 % is a WARNING here, above 50 % CRITICAL.

Start `omni-burn`, which keeps one CPU core busy.

```sh
check_process --name omni-burn --metric cpu -w 2 -c 50
```

```text
WARNING - 1 process matches name 'omni-burn' (4.13 MiB, 8.33% CPU) | 'count'=1;;;0 'memory'=4333568B;;;0 'cpu'=8.33%;2;50;0;100
```

Result: **WARNING** (exit code 1)

### 22. Longer CPU measurement

CPU usage is measured over `--cpu-sample` (default 500 ms). A longer time gives a steadier value.

Start `omni-burn`, which keeps one CPU core busy.

```sh
check_process --name omni-burn --metric cpu --cpu-sample 2s -w 2 -c 50
```

```text
WARNING - 1 process matches name 'omni-burn' (4.13 MiB, 8.27% CPU) | 'count'=1;;;0 'memory'=4333568B;;;0 'cpu'=8.27%;2;50;0;100
```

Result: **WARNING** (exit code 1)

### 23. An idle program

A program that only waits uses no CPU, so the CPU check is OK.

Test data: **worker** (see [Test data](#test-data)).

```sh
check_process --name omni-worker --metric cpu -w 2 -c 50
```

```text
OK - 1 process matches name 'omni-worker' (4.13 MiB, 0% CPU) | 'count'=1;;;0 'memory'=4333568B;;;0 'cpu'=0%;2;50;0;100
```

Result: **OK** (exit code 0)

## Overview

### 24. Number of all processes

Without filters the check counts all processes of the machine. Very many processes can point to a leak.

```sh
check_process -w 5000 -c 10000
```

```text
OK - 368 processes match all processes (17.98 GiB, 5.25% CPU) | 'count'=368;5000;10000;0 'memory'=19305381888B;;;0 'cpu'=5.25%;;;0;100
```

Result: **OK** (exit code 0)

## Wrong options

### 25. Unknown metric

Only `count`, `memory` and `cpu` are valid metrics. Wrong options are UNKNOWN.

```sh
check_process --name x --metric disk
```

```text
UNKNOWN - invalid arguments: invalid value 'disk' for '--metric <METRIC>'
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

### 26. Invalid regular expression

An invalid expression with `--match regex` is UNKNOWN.

```sh
check_process --name '(' --match regex
```

```text
UNKNOWN - invalid regex '(': regex parse error:     (     ^ error: unclosed group
```

Result: **UNKNOWN** (exit code 3)

### 27. Memory limit without a valid unit

`2G` is ambiguous (GB or GiB?) and rejected.

```sh
check_process --name x --metric memory -c 2G
```

```text
UNKNOWN - invalid threshold range '2G': end '2G': invalid size unit 'G' in '2G' (ambiguous: use GB for 1000-based or GiB for 1024-based)
```

Result: **UNKNOWN** (exit code 3)

## Checking only at certain times

### 28. Not on certain days

A batch program that only runs on working days need not be checked at the weekend. The scenario skips today.

```sh
check_process --name omni-worker --skip-weekday Wed
```

```text
OK - check suppressed on Wed
```

Result: **OK** (exit code 0)

## Linux specifics

### 29. Names longer than 15 characters

*Linux only.*

The Linux kernel cuts process names to 15 characters (`omni-long-worke`). `--name` also
compares the program file name, so the full name works, even with `--match exact`.

```sh
check_process --name omni-long-worker-name --match exact
```

```text
OK - 1 process matches name 'omni-long-worker-name' (1.13 MiB, 0% CPU) | 'count'=1;;1:;0 'memory'=1187840B;;;0 'cpu'=0%;;;0;100
```

Result: **OK** (exit code 0)

### 30. Processes of root

*Linux only.*

System services run as `root`. `--user root` counts them; `systemd` (PID 1) always runs.

```sh
check_process --name systemd --user root --match exact
```

```text
OK - 1 process matches name 'systemd' and user 'root' (20.16 MiB, 0% CPU) | 'count'=1;;1:;0 'memory'=21143552B;;;0 'cpu'=0%;;;0;100
```

Result: **OK** (exit code 0)

### 31. Processes of other users without root

*Linux only.*

Without root rights, the command line of other users' processes is still visible on Linux, so
`--cmdline` works for them too. Run as an unprivileged user here.

```sh
check_process --user root --cmdline systemd --list
```

```text
OK - 9 processes match cmdline 'systemd' and user 'root' (107.02 MiB, 0% CPU) | 'count'=9;;1:;0 'memory'=112218112B;;;0 'cpu'=0%;;;0;100
pid 1 [root] systemd: /usr/lib/systemd/systemd --switched-root --system --deserialize=62 rhgb (20.16 MiB, 0.00% CPU)
pid 544 [root] systemd-journal: /usr/lib/systemd/systemd-journald (33.38 MiB, 0.00% CPU)
pid 580 [root] systemd-userdbd: /usr/lib/systemd/systemd-userdbd (4.46 MiB, 0.00% CPU)
pid 581 [root] systemd-udevd: /usr/lib/systemd/systemd-udevd (14.54 MiB, 0.00% CPU)
pid 774 [root] systemd-homed: /usr/lib/systemd/systemd-homed (7.62 MiB, 0.00% CPU)
pid 789 [root] systemd-logind: /usr/lib/systemd/systemd-logind (9.33 MiB, 0.00% CPU)
pid 83137 [root] systemd-userwor: systemd-userwork: waiting... (5.83 MiB, 0.00% CPU)
pid 83138 [root] systemd-userwor: systemd-userwork: waiting... (5.84 MiB, 0.00% CPU)
pid 83139 [root] systemd-userwor: systemd-userwork: waiting... (5.85 MiB, 0.00% CPU)
```

Result: **OK** (exit code 0)

### 32. Program path on Linux

*Linux only.*

`--path` compares the real path of the program file (`/proc/PID/exe`).

```sh
check_process --path '/tmp/omni/data/omni-worker' --match exact --list
```

```text
OK - 1 process matches path '/tmp/omni/data/omni-worker' (1.14 MiB, 0% CPU) | 'count'=1;;1:;0 'memory'=1191936B;;;0 'cpu'=0%;;;0;100
pid 89351 [svc_monitor] omni-worker: /tmp/omni/data/omni-worker helper sleep 120 (1.14 MiB, 0.00% CPU)
```

Result: **OK** (exit code 0)

