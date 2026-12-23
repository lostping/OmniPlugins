# check_disk

Used or free space of local disks.
Platforms: Windows, Linux, macOS.

Tested examples with real outputs: [check_disk scenarios](scenarios/check_disk.md).

Without `--disk` all local filesystems are checked; pseudo filesystems (tmpfs, overlay,
squashfs, proc, …), network filesystems (NFS, SMB, …) and removable media are skipped.
Every disk is evaluated on its own, the worst state counts. On Linux and macOS the numbers
match `df` (space reserved for root counts neither as used nor as free).

## Options

| Option | Meaning |
|---|---|
| `-d, --disk DISK` | Mount point or drive letter; repeat for several. `C:`, `c`, `C:\` are the same |
| `-x, --exclude DISK` | Skip these disks; repeat for several |
| `--match exact\|substring\|regex\|glob` | How `--disk`/`--exclude` are compared; default `exact` |
| `--fs-type TYPES` | Only these filesystem types, comma separated (`ext4,xfs`, `ntfs`) |
| `--all-fs` | Without `--disk`: include pseudo, network and removable filesystems |
| `--free` | Thresholds refer to free space instead of used space |

Plus the [shared options](options.md#options-shared-by-all-checks).

**Thresholds** ending in `%` are percentages, all others are sizes (`50GB`, `2TiB`).
Percentages and sizes cannot be mixed. A `--disk` that does not exist is CRITICAL.

## Examples

### Used space in percent

```sh
# all local disks: warn above 80 %, critical above 90 %
check_disk -w 80% -c 90%

# one drive
check_disk --disk C: -w 85% -c 95%

# several drives with the same thresholds
check_disk --disk C: --disk D: --disk E: -w 85% -c 95%

# Linux: root and /var
check_disk --disk / --disk /var -w 80% -c 90%
```

### Free space

```sh
# free space in percent: warn below 20 %, critical below 10 %
check_disk --free -w 20%: -c 10%:

# free space absolute: warn below 50 GB, critical below 10 GB
check_disk --disk D: --free -w 50GB: -c 10GB:

# binary units
check_disk --disk /var --free -w 20GiB: -c 5GiB:
```

### Used space absolute

```sh
# more than 400 GB used is a warning, more than 450 GB critical
check_disk --disk /data -w 400GB -c 450GB
```

### Selecting disks

```sh
# everything except the boot partitions
check_disk --exclude /boot --exclude /boot/efi -w 80% -c 90%

# all disks below /mnt (glob)
check_disk --disk '/mnt/*' --match glob -w 90% -c 95%

# all drive letters D: to F: (regex)
check_disk --disk '^[D-F]:' --match regex -w 85% -c 95%

# only XFS and ext4 filesystems
check_disk --fs-type xfs,ext4 -w 80% -c 90%

# include network and removable filesystems as well
check_disk --all-fs -w 90% -c 95%

# a network share or tmpfs must be named explicitly
check_disk --disk /mnt/nas --free -c 100GB:
check_disk --disk /dev/shm -w 50% -c 80%
```

### Time restrictions

```sh
# do not alert during the nightly backup window
check_disk --disk /backup -w 90% -c 98% --only-between 07:00-23:00
```

## Performance data

Per disk two values; the thresholds are attached to the one that matches the threshold unit:

| Label | Unit | Meaning |
|---|---|---|
| `<disk> used` / `<disk> free` | B | used (or with `--free` free) bytes, max = total size |
| `<disk> used_pct` / `<disk> free_pct` | % | the same in percent |

Example: `'/var used'=22918369280B;;;0;51536461824 '/var used_pct'=44.47%;80;90;0;100`.

## Notes

- A disk with size 0 (e.g. empty card reader) is UNKNOWN when named explicitly.
- The long output lists every checked disk with used, free and total size.
