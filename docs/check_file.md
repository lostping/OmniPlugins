# check_file

Count files, check their age or size, or the total size of a directory.
Platforms: Windows, Linux, macOS.

Tested examples with real outputs: [check_file scenarios](scenarios/check_file.md).

## Modes

| `--mode` | Value checked against `-w`/`-c` | Threshold unit |
|---|---|---|
| `count` (default) | number of matching files | plain number |
| `age` | age of the oldest file (`--newest`: of the newest) | duration (`30m`, `2h`) |
| `size` | size of the largest file | size (`500MB`, `2GiB`) |
| `dirsize` | total size of all matching files, always recursive | size |

## Options

| Option | Meaning |
|---|---|
| `-p, --path DIR` | Directory to search, date placeholders allowed (required) |
| `-n, --name GLOB` | File name pattern (`*`, `?`, `[abc]`, `{a,b}`), placeholders allowed; default `*` |
| `-r, --recursive` | Include subdirectories |
| `--max-depth N` | Limit the depth (1 = only the directory itself) |
| `--dirs` | Match directories instead of files (their size is the recursive total) |
| `--older-than DUR` / `--newer-than DUR` | Only files older / newer than this |
| `--larger-than SIZE` / `--smaller-than SIZE` | Only files larger / smaller than this |
| `--on-day` | Only files whose timestamp falls on today (shifted by `--day-offset`) |
| `--time modified\|created\|accessed` | Timestamp used for age, filters and `--on-day`; default `modified` |
| `--day-offset N` | Shift placeholders and `--on-day` by N days (`-1` = yesterday) |
| `--newest` | Mode `age`: newest instead of oldest file |
| `--if-empty STATE` | Mode `age`/`size` when nothing matches; default CRITICAL with `--newest`, else OK |
| `--missing-ok` | Missing directory is OK instead of CRITICAL |
| `--on-error STATE` | Minimum state if files could not be read; default `warning` |
| `--case-sensitive` | Case-sensitive name matching (default: case-insensitive) |
| `-l, --list` | List the matching files (oldest first, max. 100) |
| `--incremental` | Only files that did not match in the last run (see [incremental mode](incremental.md)); works in every mode |
| `--hold DURATION` | With `--incremental`, mode `count` only: new files of earlier runs within this time count too |
| `--state-file FILE` | With `--incremental`: state file instead of the default one |

Plus the [shared options](options.md#options-shared-by-all-checks) `-w -c -t
--skip-weekday --only-between -v`. Without `-w`/`-c` the check only measures and is OK.

### Date placeholders

Inside `{…}` in `--path` and `--name` (case-sensitive):

| Token | Example | Token | Example |
|---|---|---|---|
| `yyyy` / `yy` | 2026 / 26 | `HH` / `H` | 09 / 9 |
| `MM` / `M` | 03 / 3 | `hh` / `h` | 09 / 9 (12-hour clock) |
| `MMM` / `MMMM` | Mar / March | `mm` / `m` | 05 / 5 |
| `dd` / `d` | 07 / 7 | `ss` / `s` | 08 / 8 |
| `ddd` / `dddd` | Sat / Saturday | `KW` | ISO calendar week, 2 digits |

Tokens can be combined with `.`, `-` and `_`: `{yyyy-MM-dd}`, `{dd.MM.yy}`.
`[S]` stands for a space. Unknown placeholders are an error (UNKNOWN).

## Examples

### Count files

```sh
# measure only: how many files are in the directory?
check_file --path /var/spool/in

# at most 50 files waiting: warn above 20, critical above 50
check_file --path /var/spool/in -w 20 -c 50

# at least one export file must exist
check_file --path 'D:\export' --name '*.csv' -c 1:

# exactly one lock file
check_file --path /run/myapp --name '*.lock' -c 1:1

# no file may be there at all (error drop folder)
check_file --path 'D:\app\error' -c 0

# several extensions, also in subdirectories, at most 3 levels deep
check_file --path /data/incoming --name '*.{xml,json}' --recursive --max-depth 3 -w 100 -c 500

# case-sensitive name matching
check_file --path /data --name 'README*' --case-sensitive -c 1:
```

### Only new files (incremental)

```sh
# alert once for every new crash dump ...
check_file --path /var/crash --name '*.dmp' --incremental -c 0

# ... and keep the service CRITICAL for an hour
check_file --path 'D:\dumps' --name '*.dmp' --incremental --hold 1h -c 0 --list

# report every stuck file once, when it turns 30 minutes old
check_file --path /var/spool/in --older-than 30m --incremental -c 0 --list

# first run: only files of the last day count as new, not the whole archive
check_file --path /data/inbox --newer-than 24h --incremental -w 50 -c 200

# largest file that arrived since the last run
check_file --path 'D:\upload' --mode size --incremental -w 500MB -c 1GB
```

### Old or stuck files (former FileAge)

```sh
# no file may be older than 30 minutes
check_file --path /var/spool/in --older-than 30m -c 0

# warn at one stuck file, critical from five, and list them
check_file --path 'D:\queue' --older-than 1h -w 0 -c 4 --list

# age of the oldest file directly: warn after 30 minutes, critical after 1 hour
check_file --path /var/spool/in --mode age -w 30m -c 1h

# same with the creation time instead of the modification time (Windows, macOS)
check_file --path 'D:\queue' --mode age --time created -w 30m -c 1h

# empty directory is fine (default), but report it as WARNING instead
check_file --path /var/spool/in --mode age -w 30m -c 1h --if-empty warning
```

### Is a log or export still written?

```sh
# the newest log file must not be older than 15 minutes
check_file --path /var/log/myapp --name '*.log' --mode age --newest -w 15m -c 1h

# today's log file (dated name) must exist and be younger than 10 minutes
check_file --path 'D:\logs' --name 'app_{yyyy-MM-dd}.log' --mode age --newest -w 10m -c 30m

# yesterday's backup must exist (dated folder)
check_file --path '/backup/{yyyy}/{MM}' --name 'db_{yyyy-MM-dd}.dump' --day-offset -1 -c 1:

# calendar week folders, spaces in names via [S]
check_file --path 'E:\Reports\KW{KW}' --name 'Weekly[S]Report*.pdf' -c 1:

# files modified today (local date)
check_file --path /data/export --on-day -c 1:

# files modified yesterday
check_file --path /data/export --on-day --day-offset -1 -c 1:

# at least one file from the last 24 hours
check_file --path /data/export --newer-than 24h -c 1:
```

### File sizes

```sh
# largest file: warn above 1 GB, critical above 2 GB
check_file --path /var/log --name '*.log' --mode size -w 1GB -c 2GB --list

# a file must not be empty (smaller than 1 byte) – count empty ones
check_file --path /data/export --name '*.csv' --smaller-than 1B -c 0

# count big files only
check_file --path 'D:\upload' --larger-than 100MiB -w 5 -c 10

# small files written today (e.g. truncated exports)
check_file --path /data/export --on-day --smaller-than 10KB -c 0
```

### Directory size (former DiskSpace)

```sh
# total size of a directory tree
check_file --path 'C:\Windows\Temp' --mode dirsize -w 2GB -c 5GB

# only one level deep
check_file --path /var/cache --mode dirsize --max-depth 1 -w 500MiB -c 1GiB

# only log files
check_file --path /var/log --name '*.log' --mode dirsize -w 10GB -c 20GB

# minimum size: the data directory must contain at least 1 GB
check_file --path /srv/data --mode dirsize -c 1GB:
```

### Directories instead of files

```sh
# number of subdirectories (e.g. one per job)
check_file --path /srv/jobs --dirs -w 50 -c 100

# no job directory older than 2 hours
check_file --path /srv/jobs --dirs --older-than 2h -c 0

# largest subdirectory (recursive size)
check_file --path /home --dirs --mode size -w 20GB -c 50GB --list
```

### Missing directories, read errors

```sh
# the directory may be missing (created only when needed)
check_file --path /var/spool/optional --missing-ok -c 0

# unreadable subdirectories are only reported, the state stays as measured
check_file --path / --name '*.core' --recursive --on-error ok -c 0

# unreadable entries make the check CRITICAL
check_file --path /data --recursive --on-error critical -w 1000
```

### Time restrictions

```sh
# only check during office hours on working days
check_file --path 'D:\queue' --older-than 30m -c 0 --skip-weekday Sat,Sun --only-between 07:00-19:00

# nightly import window, crossing midnight
check_file --path /data/import --mode age --newest -c 2h --only-between 22:00-06:00

# shorter timeout for a large tree
check_file --path /srv/archive --mode dirsize -c 2TB --timeout 2m
```

## Performance data

| Label | Unit | Modes |
|---|---|---|
| `count` | – | all (with thresholds in mode `count`); with `--incremental` the new files, in mode `count` plus held ones |
| `new` | – | only with `--incremental`: files new in this run |
| `age` | s | `age` |
| `size` | B | `size`, `dirsize` |
| `errors` | – | only if entries could not be read |

## Notes

- A missing directory is CRITICAL (an expected folder is gone), a path that is a file is UNKNOWN.
- The creation time (`--time created`) is read on Linux with `statx` (kernel 4.11 or newer). Filesystems
  without creation times (FAT, many network filesystems) report UNKNOWN.
- File times in the future count as age 0.
- With `--incremental` a file counts as new when its path matches all filters now but did not
  in the last run. A file that was there before but only now passes a filter (`--older-than`,
  `--larger-than`, …) is new as well; a file replaced under the same name is not. A file that
  is deleted and created again counts again. The state file holds a 64-bit hash per matching
  path (about 2 MB for 100,000 files). The first run counts all matching files; limit it with
  `--newer-than` if needed. While a subdirectory cannot be read, the paths remembered from it
  are kept, so its files do not all count as new once it is readable again.
