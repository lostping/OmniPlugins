# check_perfcounter

Read Windows performance counters. Platform: Windows.

Tested examples with real outputs: [check_perfcounter scenarios](scenarios/check_perfcounter.md).

Counter paths are **English** by default, so one configuration works on Windows in any
language. With `--localized` the localized names of the installation are used instead.
Rate counters (like `% Processor Time`) need two measurements; the check therefore always
waits one `--interval` before the first value.

## Options

| Option | Meaning |
|---|---|
| `-C, --counter PATH` | Counter path, e.g. `\Processor(_Total)\% Processor Time`; repeat for several (required) |
| `--localized` | Paths use the localized names (e.g. German `\Prozessor(_Total)\Prozessorzeit (%)`) |
| `--samples N` | Number of samples, default 1 (max. 600) |
| `--interval DURATION` | Time between samples, default `1s` |
| `--reduce avg\|median\|min\|max\|last` | How the samples are combined; default `avg` |
| `--aggregate none\|sum\|avg\|min\|max` | Wildcard instances: `none` (default) checks every instance, the others combine them |
| `--missing STATE` | State if a counter or instance does not exist; default `unknown` |
| `-l, --list` | List every instance value |

Plus the [shared options](options.md#options-shared-by-all-checks). All counters of
one call use the same thresholds; the worst state counts.

Find counters with the Windows tool `typeperf`:

```bat
typeperf -q                              :: all counters (localized names)
typeperf -qx "\LogicalDisk"              :: with instances
```

## Examples

### CPU and memory

```sh
# CPU over all cores: warn above 80 %, critical above 95 %
check_perfcounter --counter '\Processor(_Total)\% Processor Time' -w 80 -c 95

# average of 5 samples, one per second (like the legacy "Average")
check_perfcounter --counter '\Processor(_Total)\% Processor Time' --samples 5 -w 80 -c 95

# median of 10 samples, 500 ms apart (robust against short peaks)
check_perfcounter --counter '\Processor(_Total)\% Processor Time' --samples 10 --interval 500ms --reduce median -w 80 -c 95

# every single core
check_perfcounter --counter '\Processor(*)\% Processor Time' --samples 3 -w 90 -c 98 --list

# processor queue length
check_perfcounter --counter '\System\Processor Queue Length' --samples 5 -w 10 -c 20

# available memory: warn below 2048 MB, critical below 1024 MB
check_perfcounter --counter '\Memory\Available MBytes' -w 2048: -c 1024:

# committed memory in percent
check_perfcounter --counter '\Memory\% Committed Bytes In Use' -w 85 -c 95
```

### Disks

```sh
# free space of every logical disk: warn below 20 %, critical below 10 %
check_perfcounter --counter '\LogicalDisk(*)\% Free Space' -w 20: -c 10:

# only drive D:
check_perfcounter --counter '\LogicalDisk(D:)\% Free Space' -w 20: -c 10:

# smallest free space of all disks as one value
check_perfcounter --counter '\LogicalDisk(*)\% Free Space' --aggregate min -w 20: -c 10:

# disk latency, maximum of 5 samples
check_perfcounter --counter '\PhysicalDisk(_Total)\Avg. Disk sec/Transfer' --samples 5 --reduce max -w 0.02 -c 0.05

# queue length of every physical disk
check_perfcounter --counter '\PhysicalDisk(*)\Current Disk Queue Length' --samples 5 -w 4 -c 10
```

### Processes and applications

```sh
# working set of all w3wp processes together (bytes)
check_perfcounter --counter '\Process(w3wp*)\Working Set' --aggregate sum -w 2000000000 -c 3000000000

# biggest single w3wp process
check_perfcounter --counter '\Process(w3wp*)\Working Set' --aggregate max -c 1500000000

# handle count of one process
check_perfcounter --counter '\Process(sqlservr)\Handle Count' -w 50000 -c 100000

# SQL Server: user connections of the default instance
check_perfcounter --counter '\SQLServer:General Statistics\User Connections' -w 500 -c 1000

# SQL Server named instance; if the instance is not running → CRITICAL
check_perfcounter --counter '\MSSQL$TEST:General Statistics\User Connections' --missing critical -c 1000

# IIS: current connections of all web sites
check_perfcounter --counter '\Web Service(_Total)\Current Connections' -w 1000 -c 5000

# network traffic of every adapter, average over 5 seconds
check_perfcounter --counter '\Network Interface(*)\Bytes Total/sec' --samples 5 --list
```

### Several counters in one call

```sh
# CPU and processor queue with the same thresholds is rarely useful; typical are
# counters with the same unit, e.g. two disks
check_perfcounter --counter '\LogicalDisk(C:)\% Free Space' --counter '\LogicalDisk(D:)\% Free Space' -w 20: -c 10:

# an optional counter may be missing without an alarm
check_perfcounter --counter '\LogicalDisk(C:)\% Free Space' --counter '\LogicalDisk(E:)\% Free Space' --missing ok -c 10:
```

### Localized names (as in the legacy configuration)

```sh
check_perfcounter --localized --counter '\Prozessor(_Total)\Prozessorzeit (%)' -w 80 -c 95
check_perfcounter --localized --counter '\Arbeitsspeicher\Verfügbare MB' -c 1024:
```

### Measuring only

```sh
# no thresholds: always OK, the values go to the performance data
check_perfcounter --counter '\Processor(_Total)\% Processor Time' --counter '\Memory\Available MBytes'
```

## Performance data

One value per counter (or per instance with wildcards), labelled with the counter path
with the instance filled in, e.g. `'\LogicalDisk(C:)\% Free Space'=31.4533;20:;10:`.
With `--aggregate` the label ends with the aggregation, e.g. `... (sum)`.

## Notes

- Several instances with the same name (e.g. many `svchost` processes) are numbered like in
  Performance Monitor: `svchost`, `svchost#1`, `svchost#2`, …
- Values are not capped at 100 % (a process can use more than one core in `\Process(*)\% Processor Time`).
