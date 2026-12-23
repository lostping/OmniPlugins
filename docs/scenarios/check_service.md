# check_service scenarios

`check_service` checks the state of services: on Windows through the Service Control Manager,
on Linux through systemd. See [check_service](../check_service.md) for the full option reference.

The Windows scenarios use services every Windows has (the display names appear in the language
of the system, German on the test machine). The Linux scenarios run in a Fedora container with
systemd and create their own test units `shop-*.service`.

Each scenario explains the situation, shows the command with its real output and the resulting state (exit code). Paths of the test data are shown as `C:\omni\data` (Windows) or `/tmp/omni/data` (Linux).

Tested with: Windows 1.1.3, Linux 1.1.3.

## Contents

- **Windows: single services**
  - [1. A service must run](#1-a-service-must-run)
  - [2. By display name, in any case](#2-by-display-name-in-any-case)
  - [3. Several services, all must run](#3-several-services-all-must-run)
  - [4. One of several services is stopped](#4-one-of-several-services-is-stopped)
  - [5. Show every checked service](#5-show-every-checked-service)
  - [6. A service must be stopped](#6-a-service-must-be-stopped)
  - [7. A service that should be stopped is running](#7-a-service-that-should-be-stopped-is-running)
  - [8. A service that does not exist](#8-a-service-that-does-not-exist)
  - [9. A service that is starting or stopping](#9-a-service-that-is-starting-or-stopping)
- **Windows: patterns**
  - [10. All services with a name pattern](#10-all-services-with-a-name-pattern)
  - [11. Patterns with exceptions](#11-patterns-with-exceptions)
  - [12. Part of the display name](#12-part-of-the-display-name)
  - [13. Regular expression](#13-regular-expression)
- **Windows: all automatic services**
  - [14. Every automatic service must run](#14-every-automatic-service-must-run)
  - [15. Automatic services with known exceptions](#15-automatic-services-with-known-exceptions)
- **Wrong options**
  - [16. Thresholds are not used](#16-thresholds-are-not-used)
  - [17. Neither --name nor --auto](#17-neither---name-nor---auto)
- **Checking only at certain times**
  - [18. Not during the maintenance window](#18-not-during-the-maintenance-window)
- **Linux (systemd)**
  - [19. A service must run](#19-a-service-must-run)
  - [20. By description](#20-by-description)
  - [21. A stopped service](#21-a-stopped-service)
  - [22. A failed service](#22-a-failed-service)
  - [23. A setup script that ran successfully](#23-a-setup-script-that-ran-successfully)
  - [24. A finished script that nothing refers to](#24-a-finished-script-that-nothing-refers-to)
  - [25. A oneshot service that stays active](#25-a-oneshot-service-that-stays-active)
  - [26. A start condition that is not met](#26-a-start-condition-that-is-not-met)
  - [27. A service started on demand by a socket](#27-a-service-started-on-demand-by-a-socket)
  - [28. A service that does not finish starting](#28-a-service-that-does-not-finish-starting)
  - [29. A service that does not finish stopping](#29-a-service-that-does-not-finish-stopping)
  - [30. A service that is reloading](#30-a-service-that-is-reloading)
  - [31. A service by its alias](#31-a-service-by-its-alias)
  - [32. Instances of a template](#32-instances-of-a-template)
  - [33. Patterns on Linux](#33-patterns-on-linux)
  - [34. A unit that does not exist](#34-a-unit-that-does-not-exist)
  - [35. Every enabled service must run](#35-every-enabled-service-must-run)

## Windows: single services

### 1. A service must run

`--name` takes the service name. The print spooler runs, so the check is OK.

```sh
check_service --name Spooler
```

```text
OK - Spooler (Druckwarteschlange) is running | 'services'=1;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

### 2. By display name, in any case

`--name` also matches the display name shown in the Services console, and case does not matter.
`druckwarteschlange` finds the print spooler.

```sh
check_service --name druckwarteschlange
```

```text
OK - Spooler (Druckwarteschlange) is running | 'services'=1;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

### 3. Several services, all must run

Repeat `--name`. The check is OK only if every service runs.

```sh
check_service --name EventLog --name RpcSs --name Dnscache
```

```text
OK - all 3 services are running | 'services'=3;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

### 4. One of several services is stopped

If one service is not running, the check is CRITICAL and names it. The remote registry is
disabled and stopped on the test machine.

```sh
check_service --name EventLog --name RemoteRegistry
```

```text
CRITICAL - 1 of 2 not running: RemoteRegistry (stopped) | 'services'=2;;;0 'problems'=1;;;0
[CRITICAL] RemoteRegistry (Remoteregistrierung): stopped, start disabled
```

Result: **CRITICAL** (exit code 2)

### 5. Show every checked service

`--list` shows every checked service with its state and start type, not only the problems.

```sh
check_service --name Spooler --name W32Time --name RemoteRegistry --list
```

```text
CRITICAL - 1 of 3 not running: RemoteRegistry (stopped) | 'services'=3;;;0 'problems'=1;;;0
[CRITICAL] RemoteRegistry (Remoteregistrierung): stopped, start disabled
[OK] Spooler (Druckwarteschlange): running, start auto
[OK] W32Time (Windows-Zeitgeber): running, start auto (delayed, trigger)
```

Result: **CRITICAL** (exit code 2)

### 6. A service must be stopped

`--expect stopped` turns it around: the remote registry must stay off for security reasons.

```sh
check_service --name RemoteRegistry --expect stopped
```

```text
OK - RemoteRegistry (Remoteregistrierung) is stopped | 'services'=1;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

### 7. A service that should be stopped is running

With `--expect stopped` a running service is CRITICAL.

```sh
check_service --name Spooler --expect stopped
```

```text
CRITICAL - 1 of 1 not stopped: Spooler (running) | 'services'=1;;;0 'problems'=1;;;0
[CRITICAL] Spooler (Druckwarteschlange): running, start auto
```

Result: **CRITICAL** (exit code 2)

### 8. A service that does not exist

A name that matches no service is CRITICAL: the software may have been uninstalled, or the name is wrong.

```sh
check_service --name MyAppService
```

```text
CRITICAL - service not found: MyAppService | 'services'=0;;;0 'problems'=0;;;0
```

Result: **CRITICAL** (exit code 2)

### 9. A service that is starting or stopping

While a service is starting, stopping or paused, the check reports WARNING: it is neither clearly
running nor clearly stopped. If it stays like that, the service hangs.

> **Not tested automatically:** starting and stopping services needs administrator rights, and the pending state only lasts a moment.

```sh
check_service --name MyAppService
```

Result: **WARNING** (exit code 1)

## Windows: patterns

### 10. All services with a name pattern

`--match glob` allows `*`, e.g. `MSSQL*` for all SQL Server instances. Here `Rpc*` finds three
services; the RPC locator is a manual service and stopped, so the check is CRITICAL.

```sh
check_service --name 'Rpc*' --match glob --list
```

```text
CRITICAL - 1 of 3 not running: RpcLocator (stopped) | 'services'=3;;;0 'problems'=1;;;0
[OK] RpcEptMapper (RPC-Endpunktzuordnung): running, start auto
[CRITICAL] RpcLocator (RPC-Locator): stopped, start manual
[OK] RpcSs (Remoteprozeduraufruf (RPC)): running, start auto
```

Result: **CRITICAL** (exit code 2)

### 11. Patterns with exceptions

`--exclude` leaves out services that are allowed to be stopped.

```sh
check_service --name 'Rpc*' --match glob --exclude RpcLocator
```

```text
OK - all 2 services are running | 'services'=2;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

### 12. Part of the display name

`--match substring` finds every service whose name or display name contains the text, e.g. a vendor name.

```sh
check_service --name Ereignisprotokoll --match substring --list
```

```text
OK - EventLog (Windows-Ereignisprotokoll) is running | 'services'=1;;;0 'problems'=0;;;0
[OK] EventLog (Windows-Ereignisprotokoll): running, start auto
```

Result: **OK** (exit code 0)

### 13. Regular expression

`--match regex`: `^(EventLog|RpcSs)$` selects exactly these two services.

```sh
check_service --name '^(EventLog|RpcSs)$' --match regex
```

```text
OK - all 2 services are running | 'services'=2;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

## Windows: all automatic services

### 14. Every automatic service must run

`--auto` checks all services with start type *automatic* (also delayed), but not trigger-start
services, which start on demand. On the test machine some updater services are stopped by design.
At most five problems are named in the status line, all of them in the long output.

```sh
check_service --auto
```

```text
CRITICAL - 4 of 85 not running: GoogleUpdaterInternalService160.0.8193.0 (stopped), GoogleUpdaterService160.0.8193.0 (stopped), Intel(R) TPM Provisioning Service (stopped), MapsBroker (stopped) | 'services'=85;;;0 'problems'=4;;;0
[CRITICAL] GoogleUpdaterInternalService160.0.8193.0 (Google Updater Internal Service (GoogleUpdaterInternalService160.0.8193.0)): stopped, start auto
[CRITICAL] GoogleUpdaterService160.0.8193.0 (Google Updater Service (GoogleUpdaterService160.0.8193.0)): stopped, start auto
[CRITICAL] Intel(R) TPM Provisioning Service (Intel(R) TPM Provisioning Service): stopped, start auto
[CRITICAL] MapsBroker (Manager für heruntergeladene Karten): stopped, start auto (delayed)
```

Result: **CRITICAL** (exit code 2)

### 15. Automatic services with known exceptions

Services that are allowed to be stopped are excluded, here with patterns because their names
contain version numbers. Now every remaining automatic service runs.

```sh
check_service --auto --match glob --exclude 'GoogleUpdater*' --exclude 'Intel(R) TPM*' --exclude MapsBroker
```

```text
OK - all 81 automatic services are running | 'services'=81;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

## Wrong options

### 16. Thresholds are not used

A service is either in the expected state or not; there is nothing to count. `-w`/`-c` are rejected, see `--expect`.

```sh
check_service --name Spooler -w 1
```

```text
UNKNOWN - check_service has no thresholds; -w/-c are not used (see --expect)
```

Result: **UNKNOWN** (exit code 3)

### 17. Neither --name nor --auto

The check must know which services to check.

```sh
check_service
```

```text
UNKNOWN - invalid arguments: the following required arguments were not provided:
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

## Checking only at certain times

### 18. Not during the maintenance window

During maintenance a stopped service is expected. On skipped days the check reports OK (the scenario skips today).

```sh
check_service --name RemoteRegistry --skip-weekday Wed
```

```text
OK - check suppressed on Wed
```

Result: **OK** (exit code 0)

## Linux (systemd)

### 19. A service must run

*Linux only.*

On Linux `--name` is the unit name, with or without `.service`. The test unit `shop-web` is a
simple long-running service.

Create `/etc/systemd/system/shop-web.service`:

```text
[Unit]
Description=Shop web server

[Service]
ExecStart=/bin/sleep infinity
```

Start it with `systemctl start shop-web`.

```sh
check_service --name shop-web
```

```text
OK - shop-web.service (Shop web server) is running | 'services'=1;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

```sh
check_service --name shop-web.service
```

```text
OK - shop-web.service (Shop web server) is running | 'services'=1;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

### 20. By description

*Linux only.*

The description of a loaded unit works as well, like the display name on Windows.

Create `/etc/systemd/system/shop-web.service`:

```text
[Unit]
Description=Shop web server

[Service]
ExecStart=/bin/sleep infinity
```

Start it with `systemctl start shop-web`.

```sh
check_service --name 'shop web server'
```

```text
OK - shop-web.service (Shop web server) is running | 'services'=1;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

### 21. A stopped service

*Linux only.*

A service that was stopped normally is *stopped*: CRITICAL with the default `--expect running`, OK with `--expect stopped`.

Create `/etc/systemd/system/shop-web.service`:

```text
[Unit]
Description=Shop web server

[Service]
ExecStart=/bin/sleep infinity
```

The service is stopped: `systemctl stop shop-web`.

```sh
check_service --name shop-web
```

```text
CRITICAL - 1 of 1 not running: shop-web.service (stopped) | 'services'=1;;;0 'problems'=1;;;0
[CRITICAL] shop-web.service (Shop web server): stopped, start static
```

Result: **CRITICAL** (exit code 2)

```sh
check_service --name shop-web --expect stopped
```

```text
OK - shop-web.service (Shop web server) is stopped | 'services'=1;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

### 22. A failed service

*Linux only.*

A service whose program exited with an error is *failed*. That is always CRITICAL, even with
`--expect stopped`: a crash is never the expected state.

Create `/etc/systemd/system/shop-db.service`:

```text
[Unit]
Description=Shop database

[Service]
ExecStart=/bin/sh -c 'echo "cannot open data directory"; exit 1'
```

Try to start it: `systemctl start shop-db` (the program exits with code 1).

```sh
check_service --name shop-db
```

```text
CRITICAL - 1 of 1 not running: shop-db.service (failed) | 'services'=1;;;0 'problems'=1;;;0
[CRITICAL] shop-db.service (Shop database): failed, start static
```

Result: **CRITICAL** (exit code 2)

```sh
check_service --name shop-db --expect stopped
```

```text
CRITICAL - 1 of 1 not stopped: shop-db.service (failed) | 'services'=1;;;0 'problems'=1;;;0
[CRITICAL] shop-db.service (Shop database): failed, start static
```

Result: **CRITICAL** (exit code 2)

### 23. A setup script that ran successfully

*Linux only.*

A oneshot service does its job and ends. If its last run was successful, it is *finished*, which
counts as OK. That is why `--auto` does not alert for setup scripts that ran at boot.

Create `/etc/systemd/system/shop-setup.service`:

```text
[Unit]
Description=Shop setup

[Service]
Type=oneshot
ExecStart=/bin/true

[Install]
WantedBy=multi-user.target
```

Enable it and run it once: `systemctl enable shop-setup && systemctl start shop-setup` (at boot this happens by itself).

```sh
check_service --name shop-setup
```

```text
OK - shop-setup.service (Shop setup) is finished | 'services'=1;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

### 24. A finished script that nothing refers to

*Linux only.*

systemd removes inactive units from memory when nothing refers to them, and forgets their last
result. A oneshot service that is not enabled and was started by hand is then just *stopped*:
CRITICAL. Enable such services (as setup scripts usually are), or check them with
`--expect stopped`.

Create `/etc/systemd/system/shop-cleanup.service`:

```text
[Unit]
Description=Shop cleanup

[Service]
Type=oneshot
ExecStart=/bin/true
```

Run it once by hand: `systemctl start shop-cleanup`.

```sh
check_service --name shop-cleanup
```

```text
CRITICAL - 1 of 1 not running: shop-cleanup.service (stopped) | 'services'=1;;;0 'problems'=1;;;0
[CRITICAL] shop-cleanup.service (Shop cleanup): stopped, start static
```

Result: **CRITICAL** (exit code 2)

```sh
check_service --name shop-cleanup --expect stopped
```

```text
OK - shop-cleanup.service (Shop cleanup) is stopped | 'services'=1;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

### 25. A oneshot service that stays active

*Linux only.*

With `RemainAfterExit=yes` a oneshot service stays *active (exited)* after its run; that counts as running.

Create `/etc/systemd/system/shop-firewall.service`:

```text
[Unit]
Description=Shop firewall rules

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/bin/true
```

Run it: `systemctl start shop-firewall`.

```sh
check_service --name shop-firewall
```

```text
OK - shop-firewall.service (Shop firewall rules) is running | 'services'=1;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

### 26. A start condition that is not met

*Linux only.*

A unit with a condition (`ConditionPathExists=`, `ConditionVirtualization=`, …) is skipped on
machines where the condition is false. That is *skipped*, which counts as OK.

Create `/etc/systemd/system/shop-gpu.service`:

```text
[Unit]
Description=Shop GPU worker
ConditionPathExists=/dev/nvidia0

[Service]
ExecStart=/bin/sleep infinity

[Install]
WantedBy=multi-user.target
```

Enable and start it: `systemctl enable --now shop-gpu` (there is no GPU, so systemd skips it).

```sh
check_service --name shop-gpu
```

```text
OK - shop-gpu.service (Shop GPU worker) is skipped (condition not met) | 'services'=1;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

### 27. A service started on demand by a socket

*Linux only.*

A socket-activated daemon only starts when the first connection arrives. While its socket unit
is active, the stopped service is *waiting for activation*, which counts as OK.

Create `/etc/systemd/system/shop-echo.socket`:

```text
[Unit]
Description=Shop echo socket

[Socket]
ListenStream=127.0.0.1:7777
Accept=no
```

Create `/etc/systemd/system/shop-echo.service`:

```text
[Unit]
Description=Shop echo daemon

[Service]
ExecStart=/bin/sleep infinity
```

Start only the socket: `systemctl start shop-echo.socket`.

```sh
check_service --name shop-echo
```

```text
OK - shop-echo.service (Shop echo daemon) is waiting for activation | 'services'=1;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

### 28. A service that does not finish starting

*Linux only.*

While a service is starting (*activating*), the check reports WARNING (start pending). If it
stays like that, the service hangs during start.

Create `/etc/systemd/system/shop-slow.service`:

```text
[Unit]
Description=Shop slow starter

[Service]
ExecStartPre=/bin/sleep 120
ExecStart=/bin/sleep infinity
```

Start it: `systemctl start --no-block shop-slow` (its start takes 2 minutes).

```sh
check_service --name shop-slow
```

```text
WARNING - 1 of 1 not running: shop-slow.service (start pending) | 'services'=1;;;0 'problems'=1;;;0
[WARNING] shop-slow.service (Shop slow starter): start pending, start static
```

Result: **WARNING** (exit code 1)

### 29. A service that does not finish stopping

*Linux only.*

While a service is stopping (*deactivating*), the check reports WARNING (stop pending).

Create `/etc/systemd/system/shop-sticky.service`:

```text
[Unit]
Description=Shop sticky service

[Service]
ExecStart=/bin/sleep infinity
ExecStop=/bin/sleep 120
```

Start it and then stop it: `systemctl stop --no-block shop-sticky` (stopping takes 2 minutes).

```sh
check_service --name shop-sticky
```

```text
WARNING - 1 of 1 not running: shop-sticky.service (stop pending) | 'services'=1;;;0 'problems'=1;;;0
[WARNING] shop-sticky.service (Shop sticky service): stop pending, start static
```

Result: **WARNING** (exit code 1)

### 30. A service that is reloading

*Linux only.*

While a service reloads its configuration, the check reports WARNING (reloading).

Create `/etc/systemd/system/shop-proxy.service`:

```text
[Unit]
Description=Shop proxy

[Service]
ExecStart=/bin/sleep infinity
ExecReload=/bin/sleep 120
```

Start it and reload it: `systemctl reload --no-block shop-proxy` (the reload takes 2 minutes).

```sh
check_service --name shop-proxy
```

```text
WARNING - 1 of 1 not running: shop-proxy.service (reloading) | 'services'=1;;;0 'problems'=1;;;0
[WARNING] shop-proxy.service (Shop proxy): reloading, start static
```

Result: **WARNING** (exit code 1)

### 31. A service by its alias

*Linux only.*

An alias (`Alias=` in the unit, created by `systemctl enable`) leads to the real unit.

Create `/etc/systemd/system/shop-web.service`:

```text
[Unit]
Description=Shop web server

[Service]
ExecStart=/bin/sleep infinity

[Install]
Alias=www.service
```

Enable and start it: `systemctl enable --now shop-web`.

```sh
check_service --name www
```

```text
OK - www.service (Shop web server) is running | 'services'=1;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

### 32. Instances of a template

*Linux only.*

Template units (`shop-worker@.service`) run as instances like `shop-worker@orders`. A single
instance can be named directly; `--match glob` finds all of them. The template itself is skipped.

Create `/etc/systemd/system/shop-worker@.service`:

```text
[Unit]
Description=Shop worker for queue %i

[Service]
ExecStart=/bin/sleep infinity
```

Start two instances: `systemctl start shop-worker@orders shop-worker@mails`.

```sh
check_service --name shop-worker@orders
```

```text
OK - shop-worker@orders.service (Shop worker for queue orders) is running | 'services'=1;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

```sh
check_service --name 'shop-worker@*' --match glob --list
```

```text
OK - all 2 services are running | 'services'=2;;;0 'problems'=0;;;0
[OK] shop-worker@mails.service (Shop worker for queue mails): running, start static
[OK] shop-worker@orders.service (Shop worker for queue orders): running, start static
```

Result: **OK** (exit code 0)

### 33. Patterns on Linux

*Linux only.*

`--match substring`, `glob` and `regex` work like on Windows and compare unit names and descriptions.

Create `/etc/systemd/system/shop-web.service`:

```text
[Unit]
Description=Shop web server

[Service]
ExecStart=/bin/sleep infinity
```

Start `shop-web`.

```sh
check_service --name '^shop-(web|www)\.service$' --match regex --list
```

```text
OK - shop-web.service (Shop web server) is running | 'services'=1;;;0 'problems'=0;;;0
[OK] shop-web.service (Shop web server): running, start static
```

Result: **OK** (exit code 0)

### 34. A unit that does not exist

*Linux only.*

A unit that systemd does not know is CRITICAL.

```sh
check_service --name shop-mail
```

```text
CRITICAL - service not found: shop-mail | 'services'=0;;;0 'problems'=0;;;0
```

Result: **CRITICAL** (exit code 2)

### 35. Every enabled service must run

*Linux only.*

`--auto` on Linux checks all services whose unit file is `enabled`. Finished oneshot services,
skipped ones and socket-activated ones count as OK. In the container `systemd-oomd` and
`systemd-resolved` cannot start (missing privileges) and are excluded; the enabled but failed
`shop-db` is reported.

Create `/etc/systemd/system/shop-db.service`:

```text
[Unit]
Description=Shop database

[Service]
ExecStart=/bin/sh -c 'echo "cannot open data directory"; exit 1'

[Install]
WantedBy=multi-user.target
```

`shop-db` is enabled (`systemctl enable shop-db`) but fails to start.

```sh
check_service --auto --exclude systemd-oomd --exclude systemd-resolved
```

```text
CRITICAL - 1 of 16 not running: shop-db.service (failed) | 'services'=16;;;0 'problems'=1;;;0
[CRITICAL] shop-db.service (Shop database): failed, start enabled
```

Result: **CRITICAL** (exit code 2)

With `shop-db` excluded as well, every enabled service is fine:

```sh
check_service --auto --exclude systemd-oomd --exclude systemd-resolved --exclude shop-db
```

```text
OK - all 15 automatic services ok: 6 running, 9 inactive as intended | 'services'=15;;;0 'problems'=0;;;0
```

Result: **OK** (exit code 0)

