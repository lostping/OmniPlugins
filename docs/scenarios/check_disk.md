# check_disk scenarios

`check_disk` checks the used or free space of local disks. Every disk is evaluated on its own
and the worst state counts. See [check_disk](../check_disk.md) for the full option reference.

The scenarios were run on a Windows test machine with the drives C: to F:, so the numbers are
those of that machine. To show every state there, some thresholds are chosen deliberately low
or high. Linux behaves the same; the differences are shown in [Linux specifics](#linux-specifics).

Each scenario explains the situation, shows the command with its real output and the resulting state (exit code). Paths of the test data are shown as `C:\omni\data` (Windows) or `/tmp/omni/data` (Linux).

Tested with: Windows 1.1.3, Linux 1.1.3.

## Contents

- **Used space**
  - [1. Measure all local disks](#1-measure-all-local-disks)
  - [2. One disk within the limits](#2-one-disk-within-the-limits)
  - [3. Disk fuller than the warning limit](#3-disk-fuller-than-the-warning-limit)
  - [4. Disk fuller than the critical limit](#4-disk-fuller-than-the-critical-limit)
  - [5. Several disks: the worst one counts](#5-several-disks-the-worst-one-counts)
  - [6. Writing drive letters](#6-writing-drive-letters)
  - [7. Several named disks](#7-several-named-disks)
  - [8. Used space as a size](#8-used-space-as-a-size)
  - [9. Forgotten percent sign](#9-forgotten-percent-sign)
  - [10. Percent and size mixed](#10-percent-and-size-mixed)
- **Free space**
  - [11. Free space in percent](#11-free-space-in-percent)
  - [12. Free space as a size](#12-free-space-as-a-size)
  - [13. Not enough free space](#13-not-enough-free-space)
  - [14. Binary units](#14-binary-units)
  - [15. Forgotten colon with --free](#15-forgotten-colon-with---free)
- **Selecting disks**
  - [16. All disks except some](#16-all-disks-except-some)
  - [17. Disks by regular expression](#17-disks-by-regular-expression)
  - [18. Disks by wildcard](#18-disks-by-wildcard)
  - [19. Disks by part of the name](#19-disks-by-part-of-the-name)
  - [20. Only certain filesystem types](#20-only-certain-filesystem-types)
  - [21. Include network and removable drives](#21-include-network-and-removable-drives)
  - [22. A disk that does not exist](#22-a-disk-that-does-not-exist)
- **Checking only at certain times**
  - [23. No alerts during the backup window](#23-no-alerts-during-the-backup-window)
- **Linux specifics**
  - [24. Mount points instead of drive letters](#24-mount-points-instead-of-drive-letters)
  - [25. Pseudo filesystems are skipped](#25-pseudo-filesystems-are-skipped)
  - [26. A tmpfs must be named](#26-a-tmpfs-must-be-named)
  - [27. Only XFS filesystems](#27-only-xfs-filesystems)
  - [28. All disks below a folder](#28-all-disks-below-a-folder)

## Used space

### 1. Measure all local disks

Without options the check measures every local disk and is always OK. The long output shows
each disk with used, free and total size; the performance data can be graphed.

```sh
check_disk
```

```text
OK - F:\ 90.19% used, E:\ 57.66% used, D:\ 81.56% used, C:\ 67.41% used | 'F:\ used'=1804044226560B;;;0;2000381014016 'F:\ used_pct'=90.19%;;;0;100 'E:\ used'=288368648192B;;;0;500090007552 'E:\ used_pct'=57.66%;;;0;100 'D:\ used'=407894953984B;;;0;500105736192 'D:\ used_pct'=81.56%;;;0;100 'C:\ used'=673501270016B;;;0;999085305856 'C:\ used_pct'=67.41%;;;0;100
OK: F:\ (ntfs): 1.64 TiB used, 182.85 GiB free of 1.82 TiB (90.19% used)
OK: E:\ (ntfs): 268.56 GiB used, 197.18 GiB free of 465.75 GiB (57.66% used)
OK: D:\ (ntfs): 379.88 GiB used, 85.88 GiB free of 465.76 GiB (81.56% used)
OK: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (67.41% used)
```

Result: **OK** (exit code 0)

### 2. One disk within the limits

`-w 95% -c 98%`: above 95 % used is a WARNING, above 98 % CRITICAL. Drive C: is well below that.

```sh
check_disk --disk C: -w 95% -c 98%
```

```text
OK - C:\ 67.41% used | 'C:\ used'=673501270016B;;;0;999085305856 'C:\ used_pct'=67.41%;95;98;0;100
OK: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (67.41% used)
```

Result: **OK** (exit code 0)

### 3. Disk fuller than the warning limit

With the warning limit at 10 % (much lower than usual, to show the state) the disk is a WARNING.

```sh
check_disk --disk C: -w 10% -c 99%
```

```text
WARNING - C:\ 67.41% used | 'C:\ used'=673501270016B;;;0;999085305856 'C:\ used_pct'=67.41%;10;99;0;100
WARNING: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (67.41% used)
```

Result: **WARNING** (exit code 1)

### 4. Disk fuller than the critical limit

Above the critical limit the disk is CRITICAL. CRITICAL wins over WARNING.

```sh
check_disk --disk C: -w 5% -c 10%
```

```text
CRITICAL - C:\ 67.41% used | 'C:\ used'=673501270016B;;;0;999085305856 'C:\ used_pct'=67.41%;5;10;0;100
CRITICAL: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (67.41% used)
```

Result: **CRITICAL** (exit code 2)

### 5. Several disks: the worst one counts

All disks are checked with the same limits, but each on its own. The overall state is the
worst single state, and the long output shows which disk caused it.

```sh
check_disk -w 70% -c 99%
```

```text
WARNING - F:\ 90.19% used, D:\ 81.56% used, E:\ 57.66% used, C:\ 67.41% used | 'F:\ used'=1804044226560B;;;0;2000381014016 'F:\ used_pct'=90.19%;70;99;0;100 'D:\ used'=407894953984B;;;0;500105736192 'D:\ used_pct'=81.56%;70;99;0;100 'E:\ used'=288368648192B;;;0;500090007552 'E:\ used_pct'=57.66%;70;99;0;100 'C:\ used'=673501270016B;;;0;999085305856 'C:\ used_pct'=67.41%;70;99;0;100
WARNING: F:\ (ntfs): 1.64 TiB used, 182.85 GiB free of 1.82 TiB (90.19% used)
WARNING: D:\ (ntfs): 379.88 GiB used, 85.88 GiB free of 465.76 GiB (81.56% used)
OK: E:\ (ntfs): 268.56 GiB used, 197.18 GiB free of 465.75 GiB (57.66% used)
OK: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (67.41% used)
```

Result: **WARNING** (exit code 1)

### 6. Writing drive letters

`C:`, `c` and `C:\` all mean the same drive.

```sh
check_disk --disk c
```

```text
OK - C:\ 67.41% used | 'C:\ used'=673501274112B;;;0;999085305856 'C:\ used_pct'=67.41%;;;0;100
OK: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (67.41% used)
```

Result: **OK** (exit code 0)

```sh
check_disk --disk 'C:\'
```

```text
OK - C:\ 67.41% used | 'C:\ used'=673501274112B;;;0;999085305856 'C:\ used_pct'=67.41%;;;0;100
OK: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (67.41% used)
```

Result: **OK** (exit code 0)

### 7. Several named disks

Repeat `--disk` to check several disks with the same limits.

```sh
check_disk --disk C: --disk D: -w 95% -c 98%
```

```text
OK - D:\ 81.56% used, C:\ 67.41% used | 'D:\ used'=407894953984B;;;0;500105736192 'D:\ used_pct'=81.56%;95;98;0;100 'C:\ used'=673501274112B;;;0;999085305856 'C:\ used_pct'=67.41%;95;98;0;100
OK: D:\ (ntfs): 379.88 GiB used, 85.88 GiB free of 465.76 GiB (81.56% used)
OK: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (67.41% used)
```

Result: **OK** (exit code 0)

### 8. Used space as a size

Thresholds without `%` are sizes. `-w 100GB -c 100TB`: more than 100 GB used is a WARNING,
more than 100 TB CRITICAL.

```sh
check_disk --disk C: -w 100GB -c 100TB
```

```text
WARNING - C:\ 67.41% used | 'C:\ used'=673501282304B;100000000000;100000000000000;0;999085305856 'C:\ used_pct'=67.41%;;;0;100
WARNING: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (67.41% used)
```

Result: **WARNING** (exit code 1)

### 9. Forgotten percent sign

`-w 80 -c 90` without `%` means 80 and 90 **bytes**, so every disk is CRITICAL. Always write
`80%` for percentages.

```sh
check_disk --disk C: -w 80 -c 90
```

```text
CRITICAL - C:\ 67.41% used | 'C:\ used'=673501270016B;80;90;0;999085305856 'C:\ used_pct'=67.41%;;;0;100
CRITICAL: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (67.41% used)
```

Result: **CRITICAL** (exit code 2)

### 10. Percent and size mixed

Warning and critical limit must both be percentages or both be sizes. Mixing them is UNKNOWN.

```sh
check_disk --disk C: -w 80% -c 50GB
```

```text
UNKNOWN - invalid threshold range '50GB': end '50GB': '50GB' must also be a percentage (do not mix % and sizes)
```

Result: **UNKNOWN** (exit code 3)

## Free space

### 11. Free space in percent

With `--free` the limits refer to free space. `-w 20%: -c 10%:` means: less than 20 % free is a
WARNING, less than 10 % CRITICAL. The colon after the number means "at least".

```sh
check_disk --disk C: --free -w 20%: -c 10%:
```

```text
OK - C:\ 32.59% free | 'C:\ free'=325584035840B;;;0;999085305856 'C:\ free_pct'=32.59%;20:;10:;0;100
OK: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (32.59% free)
```

Result: **OK** (exit code 0)

### 12. Free space as a size

`--free -w 10GB: -c 1GB:`: less than 10 GB free is a WARNING, less than 1 GB CRITICAL.

```sh
check_disk --disk C: --free -w 10GB: -c 1GB:
```

```text
OK - C:\ 32.59% free | 'C:\ free'=325584035840B;10000000000:;1000000000:;0;999085305856 'C:\ free_pct'=32.59%;;;0;100
OK: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (32.59% free)
```

Result: **OK** (exit code 0)

### 13. Not enough free space

Here at least 100 TB must be free, which no disk of the test machine has: CRITICAL.

```sh
check_disk --disk C: --free -c 100TB:
```

```text
CRITICAL - C:\ 32.59% free | 'C:\ free'=325584035840B;;100000000000000:;0;999085305856 'C:\ free_pct'=32.59%;;;0;100
CRITICAL: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (32.59% free)
```

Result: **CRITICAL** (exit code 2)

### 14. Binary units

`GiB` is 1024³ bytes, `GB` 1000³ bytes. 5 GiB are 5,368,709,120 bytes.

```sh
check_disk --disk C: --free -w 20GiB: -c 5GiB:
```

```text
OK - C:\ 32.59% free | 'C:\ free'=325584035840B;21474836480:;5368709120:;0;999085305856 'C:\ free_pct'=32.59%;;;0;100
OK: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (32.59% free)
```

Result: **OK** (exit code 0)

### 15. Forgotten colon with --free

`--free -c 10%` (without colon) means "at most 10 % free", so a disk with plenty of free space
becomes CRITICAL. For free space the limits almost always need the colon: `10%:`.

```sh
check_disk --disk C: --free -c 10%
```

```text
CRITICAL - C:\ 32.59% free | 'C:\ free'=325584035840B;;;0;999085305856 'C:\ free_pct'=32.59%;;10;0;100
CRITICAL: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (32.59% free)
```

Result: **CRITICAL** (exit code 2)

## Selecting disks

### 16. All disks except some

`--exclude` (`-x`) skips disks; repeat it for several.

```sh
check_disk -x C: -x D:
```

```text
OK - F:\ 90.19% used, E:\ 57.66% used | 'F:\ used'=1804044226560B;;;0;2000381014016 'F:\ used_pct'=90.19%;;;0;100 'E:\ used'=288368648192B;;;0;500090007552 'E:\ used_pct'=57.66%;;;0;100
OK: F:\ (ntfs): 1.64 TiB used, 182.85 GiB free of 1.82 TiB (90.19% used)
OK: E:\ (ntfs): 268.56 GiB used, 197.18 GiB free of 465.75 GiB (57.66% used)
```

Result: **OK** (exit code 0)

### 17. Disks by regular expression

`--match regex` treats `--disk` as a regular expression: `^[C-D]:` selects C: and D:.

```sh
check_disk --disk '^[C-D]:' --match regex
```

```text
OK - D:\ 81.56% used, C:\ 67.41% used | 'D:\ used'=407894953984B;;;0;500105736192 'D:\ used_pct'=81.56%;;;0;100 'C:\ used'=673502089216B;;;0;999085305856 'C:\ used_pct'=67.41%;;;0;100
OK: D:\ (ntfs): 379.88 GiB used, 85.88 GiB free of 465.76 GiB (81.56% used)
OK: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (67.41% used)
```

Result: **OK** (exit code 0)

### 18. Disks by wildcard

`--match glob` allows `*` and `?`: `[EF]*` selects E: and F:.

```sh
check_disk --disk '[EF]*' --match glob
```

```text
OK - F:\ 90.19% used, E:\ 57.66% used | 'F:\ used'=1804044226560B;;;0;2000381014016 'F:\ used_pct'=90.19%;;;0;100 'E:\ used'=288368648192B;;;0;500090007552 'E:\ used_pct'=57.66%;;;0;100
OK: F:\ (ntfs): 1.64 TiB used, 182.85 GiB free of 1.82 TiB (90.19% used)
OK: E:\ (ntfs): 268.56 GiB used, 197.18 GiB free of 465.75 GiB (57.66% used)
```

Result: **OK** (exit code 0)

### 19. Disks by part of the name

`--match substring` selects every disk whose mount point contains the text.

```sh
check_disk --disk D --match substring
```

```text
OK - D:\ 81.56% used | 'D:\ used'=407894953984B;;;0;500105736192 'D:\ used_pct'=81.56%;;;0;100
OK: D:\ (ntfs): 379.88 GiB used, 85.88 GiB free of 465.76 GiB (81.56% used)
```

Result: **OK** (exit code 0)

### 20. Only certain filesystem types

`--fs-type` limits the check to filesystem types. On Windows the local disks use `ntfs`; if no
disk has the type, the selection is empty and the check reports UNKNOWN.

```sh
check_disk --fs-type ntfs
```

```text
OK - F:\ 90.19% used, E:\ 57.66% used, D:\ 81.56% used, C:\ 67.41% used | 'F:\ used'=1804044226560B;;;0;2000381014016 'F:\ used_pct'=90.19%;;;0;100 'E:\ used'=288368648192B;;;0;500090007552 'E:\ used_pct'=57.66%;;;0;100 'D:\ used'=407894953984B;;;0;500105736192 'D:\ used_pct'=81.56%;;;0;100 'C:\ used'=673502089216B;;;0;999085305856 'C:\ used_pct'=67.41%;;;0;100
OK: F:\ (ntfs): 1.64 TiB used, 182.85 GiB free of 1.82 TiB (90.19% used)
OK: E:\ (ntfs): 268.56 GiB used, 197.18 GiB free of 465.75 GiB (57.66% used)
OK: D:\ (ntfs): 379.88 GiB used, 85.88 GiB free of 465.76 GiB (81.56% used)
OK: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (67.41% used)
```

Result: **OK** (exit code 0)

```sh
check_disk --fs-type ext4
```

```text
UNKNOWN - no disks match the selection
```

Result: **UNKNOWN** (exit code 3)

### 21. Include network and removable drives

By default network drives, removable media and pseudo filesystems are skipped. `--all-fs`
includes them (on the test machine there are none, so the result is the same).

```sh
check_disk --all-fs
```

```text
OK - F:\ 90.19% used, E:\ 57.66% used, D:\ 81.56% used, C:\ 67.41% used | 'F:\ used'=1804044226560B;;;0;2000381014016 'F:\ used_pct'=90.19%;;;0;100 'E:\ used'=288368648192B;;;0;500090007552 'E:\ used_pct'=57.66%;;;0;100 'D:\ used'=407894953984B;;;0;500105736192 'D:\ used_pct'=81.56%;;;0;100 'C:\ used'=673502089216B;;;0;999085305856 'C:\ used_pct'=67.41%;;;0;100
OK: F:\ (ntfs): 1.64 TiB used, 182.85 GiB free of 1.82 TiB (90.19% used)
OK: E:\ (ntfs): 268.56 GiB used, 197.18 GiB free of 465.75 GiB (57.66% used)
OK: D:\ (ntfs): 379.88 GiB used, 85.88 GiB free of 465.76 GiB (81.56% used)
OK: C:\ (ntfs): 627.25 GiB used, 303.22 GiB free of 930.47 GiB (67.41% used)
```

Result: **OK** (exit code 0)

### 22. A disk that does not exist

A named disk that is not there is CRITICAL: a drive is missing that should be there.

```sh
check_disk --disk Q: -w 80% -c 90%
```

```text
CRITICAL - disk not found: Q:
```

Result: **CRITICAL** (exit code 2)

## Checking only at certain times

### 23. No alerts during the backup window

While a backup fills the disk, an alert is expected. `--only-between` limits the check to a
time window; outside it the check reports OK without measuring.

```sh
check_disk --disk C: -c 10% --only-between 19:57-21:57
```

```text
OK - check suppressed outside of 19:57-21:57
```

Result: **OK** (exit code 0)

## Linux specifics

### 24. Mount points instead of drive letters

*Linux only.*

On Linux, disks are named by their mount point: `/`, `/home`, `/var`. The numbers match `df`:
space reserved for root counts neither as used nor as free.

```sh
check_disk --disk / --disk /home -w 90% -c 95%
```

```text
OK - / 6.54% used, /home 15.42% used | '/ used'=7013437440B;;;0;107307073536 '/ used_pct'=6.54%;90;95;0;100 '/home used'=137248493568B;;;0;890242330624 '/home used_pct'=15.42%;90;95;0;100
OK: / (xfs): 6.53 GiB used, 93.41 GiB free of 99.94 GiB (6.54% used)
OK: /home (xfs): 127.82 GiB used, 701.28 GiB free of 829.10 GiB (15.42% used)
```

Result: **OK** (exit code 0)

### 25. Pseudo filesystems are skipped

*Linux only.*

Without `--disk` only real local filesystems are checked. `tmpfs`, `overlay`, `proc` and the like
are skipped, so `/tmp` (a tmpfs here) and `/dev/shm` do not appear.

```sh
check_disk
```

```text
OK - / 6.54% used, /boot 28.94% used, /home 15.42% used | '/ used'=7013437440B;;;0;107307073536 '/ used_pct'=6.54%;;;0;100 '/boot used'=602001408B;;;0;2080374784 '/boot used_pct'=28.94%;;;0;100 '/home used'=137248493568B;;;0;890242330624 '/home used_pct'=15.42%;;;0;100
OK: / (xfs): 6.53 GiB used, 93.41 GiB free of 99.94 GiB (6.54% used)
OK: /boot (xfs): 574.11 MiB used, 1.38 GiB free of 1.94 GiB (28.94% used)
OK: /home (xfs): 127.82 GiB used, 701.28 GiB free of 829.10 GiB (15.42% used)
```

Result: **OK** (exit code 0)

### 26. A tmpfs must be named

*Linux only.*

A pseudo filesystem like `/dev/shm` can still be checked when it is named with `--disk`.

```sh
check_disk --disk /dev/shm -w 50% -c 80%
```

```text
OK - /dev/shm 0% used | '/dev/shm used'=86016B;;;0;8221061120 '/dev/shm used_pct'=0%;50;80;0;100
OK: /dev/shm (tmpfs): 84.00 KiB used, 7.66 GiB free of 7.66 GiB (0% used)
```

Result: **OK** (exit code 0)

### 27. Only XFS filesystems

*Linux only.*

`--fs-type xfs,ext4` limits the check to these types.

```sh
check_disk --fs-type xfs,ext4 -w 90% -c 95%
```

```text
OK - / 6.54% used, /boot 28.94% used, /home 15.42% used | '/ used'=7013437440B;;;0;107307073536 '/ used_pct'=6.54%;90;95;0;100 '/boot used'=602001408B;;;0;2080374784 '/boot used_pct'=28.94%;90;95;0;100 '/home used'=137248522240B;;;0;890242330624 '/home used_pct'=15.42%;90;95;0;100
OK: / (xfs): 6.53 GiB used, 93.41 GiB free of 99.94 GiB (6.54% used)
OK: /boot (xfs): 574.11 MiB used, 1.38 GiB free of 1.94 GiB (28.94% used)
OK: /home (xfs): 127.82 GiB used, 701.28 GiB free of 829.10 GiB (15.42% used)
```

Result: **OK** (exit code 0)

### 28. All disks below a folder

*Linux only.*

`--match glob` with `/boot*` selects `/boot` and, if present, `/boot/efi`.

```sh
check_disk --disk '/boot*' --match glob -w 80% -c 90%
```

```text
OK - /boot 28.94% used | '/boot used'=602001408B;;;0;2080374784 '/boot used_pct'=28.94%;80;90;0;100
OK: /boot (xfs): 574.11 MiB used, 1.38 GiB free of 1.94 GiB (28.94% used)
```

Result: **OK** (exit code 0)

