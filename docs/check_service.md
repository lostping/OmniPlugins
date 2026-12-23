# check_service

State of services. Platforms: Windows (Service Control Manager) and Linux (systemd, read over
D-Bus without special permissions).

Tested examples with real outputs: [check_service scenarios](scenarios/check_service.md).

`--name` matches the service name **or** the display name. On Linux these are the unit name
(`sshd.service`, also without `.service`: `sshd`) and the unit description. With several
matches every service must be in the expected state. The state of each service:

| Service state | `--expect running` (default) | `--expect stopped` |
|---|---|---|
| running | OK | CRITICAL |
| stopped | CRITICAL | OK |
| start/stop/continue/pause pending, paused | WARNING | WARNING |
| failed (systemd) | CRITICAL | CRITICAL |
| reloading, maintenance (systemd) | WARNING | WARNING |
| finished, skipped, waiting for activation (systemd, see [below](#linux-systemd)) | OK | OK |

A `--name` that matches no service is CRITICAL. The check has no thresholds; `-w`/`-c` are
rejected.

## Options

| Option | Meaning |
|---|---|
| `-N, --name NAME` | Service name or display name; repeat for several |
| `-a, --auto` | Windows: all services with start type *automatic* (also delayed), **without** trigger-start services. Linux: all services with unit file state `enabled` or `enabled-runtime` |
| `-x, --exclude NAME` | Skip these services; repeat for several |
| `--match exact\|substring\|regex\|glob` | How `--name`/`--exclude` are matched; default `exact` (case-insensitive) |
| `-e, --expect running\|stopped` | Expected state; default `running` |
| `-l, --list` | List every checked service, not only the problems |

`--name` or `--auto` is required. Plus `-t --skip-weekday --only-between -v` from the
[shared options](options.md#options-shared-by-all-checks).

## Examples

### Single services

```sh
# the print spooler must run (service name)
check_service --name Spooler

# the same by display name (case does not matter)
check_service --name 'Druckwarteschlange'

# several services, all must run
check_service --name W32Time --name Dnscache --name LanmanServer

# a service must be stopped
check_service --name wuauserv --expect stopped

# show the start type of the checked services
check_service --name Spooler --name W32Time --list
```

### Patterns

```sh
# all SQL Server instances (MSSQLSERVER, MSSQL$TEST, ...)
check_service --name 'MSSQL*' --match glob

# every service whose display name contains "Veeam"
check_service --name veeam --match substring --list

# regular expression: SQL Server agent of every instance
check_service --name '^SQLAgent\$' --match regex
check_service --name '^SQL(Server)?Agent' --match regex

# all Exchange services except the POP3/IMAP ones
check_service --name 'MSExchange*' --match glob --exclude 'MSExchangePOP3*' --exclude 'MSExchangeIMAP4*'
```

### All automatic services

```sh
# every automatic service must run
check_service --auto

# with known exceptions
check_service --auto --exclude gupdate --exclude gupdatem --exclude sppsvc --exclude MapsBroker

# exceptions as patterns
check_service --auto --match glob --exclude 'GoogleUpdater*' --exclude 'edgeupdate*'

# full list of all automatic services with their state
check_service --auto --list
```

### Linux (systemd)

```sh
# the SSH daemon must run (unit name with or without .service)
check_service --name sshd
check_service --name sshd.service

# several services, all must run
check_service --name nginx --name php-fpm --name mariadb

# an alias or a template instance works too
check_service --name dbus
check_service --name 'getty@tty1'

# all PostgreSQL clusters (postgresql@16-main, ...), with their start type
check_service --name 'postgresql@*' --match glob --list

# every enabled service must run, with known exceptions
check_service --auto --exclude qemu-guest-agent --exclude 'vmtoolsd'

# a service must stay off
check_service --name cups --expect stopped
```

### Time restrictions

```sh
# not during the Sunday maintenance window
check_service --name MyAppService --skip-weekday Sun

# only during production hours
check_service --name BatchScheduler --only-between 06:00-22:00
```

## Output

```text
CRITICAL - 2 of 86 not running: gupdate (stopped), MapsBroker (stopped) | 'services'=86;;;0 'problems'=2;;;0
[CRITICAL] gupdate (Google Update): stopped, start auto (delayed)
[CRITICAL] MapsBroker (Manager für heruntergeladene Karten): stopped, start auto (delayed)
```

At most 5 problem services are named in the status line, all in the long output.

## Performance data

`services` (checked services) and `problems` (services not in the expected state).

## Linux (systemd)

systemd states are mapped like this:

| systemd | Reported as |
|---|---|
| `active` (also `active (exited)` of oneshot services) | running |
| `inactive` | stopped, except for the three cases below |
| `inactive`, a start condition (`ConditionPathExists=`, `ConditionVirtualization=` …) was not met | skipped (condition not met) |
| `inactive`, oneshot service whose last run succeeded | finished |
| `inactive`, started on demand by an **active** socket, timer or path unit, or by D-Bus (`dbus-org.*` alias) | waiting for activation |
| `failed` | failed |
| `activating` / `deactivating` | start pending / stop pending |
| `reloading`, `refreshing` / `maintenance` | reloading / maintenance |

So `--auto` does not alert for enabled services that only run on some machines (a
`ConditionVirtualization=` that is false), for setup scripts that ran at boot, or for
socket-activated daemons that have not been needed yet. A service that was never started
for another reason, e.g. because the device it binds to is missing, is reported as stopped;
exclude it with `--exclude`.

```text
CRITICAL - 2 of 45 not running: intel_lpmd.service (stopped), qemu-guest-agent.service (stopped) | 'services'=45;;;0 'problems'=2;;;0
[CRITICAL] intel_lpmd.service (Intel Linux Energy Optimizer (lpmd) Service): stopped, start enabled
[CRITICAL] qemu-guest-agent.service (QEMU Guest Agent): stopped, start enabled
```

- Only system services are checked (no `systemctl --user` services).
- Exact `--name` values are loaded directly and are fast (about 0.1 s). Patterns
  (`--match glob|substring|regex`) and `--auto` make systemd scan all unit files, which takes
  about 0.5–1 s.
- With an exact `--name` the description only matches services that are loaded (active or
  recently used). Use the unit name for the others.
- Templates (`getty@.service`) are skipped; their instances (`getty@tty1.service`) are checked.

## Notes (Windows)

- Trigger-start services (e.g. many Windows components) start on demand and are often stopped;
  `--auto` ignores them. Name them with `--name` to check them anyway.
- Per-user service templates (e.g. `OneSyncSvc` without suffix) never run themselves and are skipped.
- Drivers are not listed.
