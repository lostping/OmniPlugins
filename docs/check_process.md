# check_process

Count running processes and check their memory and CPU usage.
Platforms: Windows, Linux, macOS.

Tested examples with real outputs: [check_process scenarios](scenarios/check_process.md).

All given filters must match (AND). **Without `-w`/`-c` and with `--metric count` at least
one process must run** (same as `-c 1:`). The check excludes itself and wrappers that
started it (e.g. `sh -c "check_process ..."`), but not the monitoring agent.

## Options

| Option | Meaning |
|---|---|
| `-N, --name NAME` | Process name or executable file name; `.exe` is optional |
| `--path PATH` | Full path of the executable |
| `--cmdline TEXT` | Command line (program and arguments) |
| `-u, --user USER` | User the process runs as |
| `-x, --exclude PATTERN` | Skip processes whose name, path or command line matches; repeat for several |
| `--match substring\|exact\|regex\|glob` | How the patterns are matched; default `substring` |
| `--case-sensitive` | Case-sensitive matching (default: case-insensitive) |
| `-m, --metric count\|memory\|cpu` | What `-w`/`-c` refer to; default `count` |
| `--cpu-sample DURATION` | Measuring time for CPU usage, default `500ms` (min. 200 ms) |
| `-l, --list` | List the matching processes (max. 100) |

Plus the [shared options](options.md#options-shared-by-all-checks).

| `--metric` | Value | Threshold unit |
|---|---|---|
| `count` | number of matching processes | plain number |
| `memory` | sum of the resident memory (RSS / working set) | size (`2GB`) |
| `cpu` | sum of the CPU usage in percent of the **whole machine** (0–100, independent of the core count) | percent (`80` or `80%`) |

## Examples

### Is a program running?

```sh
# at least one process named sqlservr (default -c 1:)
check_process --name sqlservr

# exact name instead of substring (sqlservr, not sqlservr-helper)
check_process --name sqlservr --match exact

# the same with the Windows file name
check_process --name sqlservr.exe --match exact

# Linux: names longer than 15 characters work too (matched via the executable)
check_process --name postgres_exporter --match exact

# a program started with a specific argument
check_process --name java --cmdline app.jar

# exactly one instance
check_process --name java --cmdline app.jar -c 1:1

# between 2 and 8 worker processes
check_process --name php-fpm -w 2:8 -c 1:10
```

### Something must NOT run

```sh
# no running ffmpeg at all
check_process --name ffmpeg -c 0

# at most 2 parallel backup jobs: warn at 2, critical above 2
check_process --cmdline backup.sh -w 1 -c 2

# no PowerShell started by a certain script
check_process --name powershell --cmdline 'cleanup.ps1' -c 0
```

### Filter by path, user, excludes

```sh
# only the executable from a certain directory
check_process --path '/opt/myapp/bin/*' --match glob -c 1:

# Windows path
check_process --path 'C:\Program Files\Vendor\service.exe' --match exact

# processes of a service account
check_process --name java --user svc_app -c 1:

# all java processes except test instances
check_process --name java --exclude test --exclude junit

# regular expression on the command line
check_process --cmdline 'worker --queue (high|low)' --match regex -w 2: -c 1:

# case-sensitive
check_process --name MyApp --case-sensitive -c 1:
```

### Memory and CPU

```sh
# all w3wp processes together: warn above 2 GB, critical above 3 GB
check_process --name w3wp --metric memory -w 2GB -c 3GB

# memory of one Java application, binary units
check_process --name java --cmdline app.jar --metric memory -w 6GiB -c 7GiB --list

# CPU of all matching processes in percent of the machine
check_process --name ffmpeg --metric cpu -w 50 -c 80

# longer CPU measurement for a steadier value
check_process --name sqlservr --metric cpu --cpu-sample 3s -w 70 -c 90

# all processes of a user: count and memory are always in the perfdata
check_process --user svc_batch --metric memory -c 8GB
```

### Overview

```sh
# total number of processes on the host
check_process -w 500 -c 1000

# list every process of a program with PID, user, memory and CPU
check_process --name chrome --list
```

## Performance data

| Label | Unit | Meaning |
|---|---|---|
| `count` | – | matching processes |
| `memory` | B | sum of resident memory |
| `cpu` | % | sum of CPU usage, 0–100 |

The thresholds are attached to the value selected with `--metric`.

## Notes

- Without administrator / root rights, memory and command line of processes of other users
  may not be readable (they then count as 0 / empty). The Icinga agent as LocalSystem or root can read them.
- On Linux the process name is limited to 15 characters by the kernel; `--name` also compares
  with the executable file name, so the full name works.
