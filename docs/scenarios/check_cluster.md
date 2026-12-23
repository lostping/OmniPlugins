# check_cluster scenarios

`check_cluster` evaluates one service on several hosts through the Icinga 2 REST API: it counts
how many of them are OK, e.g. "at least one node of the failover pair must run SQL Server". It
does not test the hosts itself. See [check_cluster](../check_cluster.md) for the full option
reference.

The scenarios run against a real Icinga 2 in a test container with the objects from
`tests/scenarios/icinga/omni-cluster.conf` (in the source repository):
the hosts `web1`–`web3` (host group `webservers`, service `apache2`), `sql1`/`sql2` (service
`mssql`) and `app1`/`app2` (services `scheduler-active` and `reporting`). Their states are set
with `tests/scenarios/helpers/icinga.sh`. The API host is shown as `icinga.example.com`, the
password is passed in the environment variable `ICINGA_API_PASSWORD`.

Each scenario explains the situation, shows the command with its real output and the resulting state (exit code). Paths of the test data are shown as `C:\omni\data` (Windows) or `/tmp/omni/data` (Linux).

Tested with: Linux 1.1.3.

## Contents

- **Failover pairs**
  - [1. Both nodes run the service](#1-both-nodes-run-the-service)
  - [2. One node is down, the cluster still works](#2-one-node-is-down-the-cluster-still-works)
  - [3. Both nodes are down](#3-both-nodes-are-down)
- **Load-balanced farms**
  - [4. One of three web servers is down](#4-one-of-three-web-servers-is-down)
  - [5. Two of three web servers are down](#5-two-of-three-web-servers-are-down)
  - [6. A WARNING is not OK](#6-a-warning-is-not-ok)
  - [7. Hosts one by one](#7-hosts-one-by-one)
  - [8. All hosts of a host group](#8-all-hosts-of-a-host-group)
- **Active/passive: exactly one**
  - [9. Exactly one node is active](#9-exactly-one-node-is-active)
  - [10. Both nodes are active (split brain)](#10-both-nodes-are-active-split-brain)
- **Downtimes, acknowledgements and missing services**
  - [11. A node in a downtime](#11-a-node-in-a-downtime)
  - [12. An acknowledged problem](#12-an-acknowledged-problem)
  - [13. A service that was never checked](#13-a-service-that-was-never-checked)
  - [14. A host without the service](#14-a-host-without-the-service)
  - [15. No service found at all](#15-no-service-found-at-all)
- **Connecting to the API**
  - [16. Connection settings from the environment](#16-connection-settings-from-the-environment)
  - [17. Wrong password](#17-wrong-password)
  - [18. Host name does not match the certificate](#18-host-name-does-not-match-the-certificate)
  - [19. Certificate of an unknown CA](#19-certificate-of-an-unknown-ca)
  - [20. Without certificate check (tests only)](#20-without-certificate-check-tests-only)
  - [21. API not reachable](#21-api-not-reachable)
  - [22. No members given](#22-no-members-given)

## Failover pairs

### 1. Both nodes run the service

Without thresholds at least one service must be OK (`-c 1:`), the typical failover case. Both SQL
Server nodes are OK.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service mssql --host sql1,sql2
```

```text
OK - 2 of 2 'mssql' services OK | 'ok'=2;;1:;0;2 'warning'=0;;;0;2 'critical'=0;;;0;2 'unknown'=0;;;0;2
[OK] sql1!mssql: OK
[OK] sql2!mssql: OK
```

Result: **OK** (exit code 0)

### 2. One node is down, the cluster still works

If one node fails, the other one takes over: one OK service is enough, so the cluster check stays
OK. The failed node is reported by its own service check; the long output still shows it.

`mssql` on `sql2` becomes CRITICAL: *service MSSQLSERVER is stopped*.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service mssql --host sql1,sql2
```

```text
OK - 1 of 2 'mssql' services OK (1 critical) | 'ok'=1;;1:;0;2 'warning'=0;;;0;2 'critical'=1;;;0;2 'unknown'=0;;;0;2
[OK] sql1!mssql: OK
[CRITICAL] sql2!mssql: service MSSQLSERVER is stopped
```

Result: **OK** (exit code 0)

### 3. Both nodes are down

If no node runs the service any more, the cluster is down: CRITICAL.

`mssql` becomes CRITICAL on both nodes.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service mssql --host sql1,sql2
```

```text
CRITICAL - 0 of 2 'mssql' services OK (2 critical) | 'ok'=0;;1:;0;2 'warning'=0;;;0;2 'critical'=2;;;0;2 'unknown'=0;;;0;2
[CRITICAL] sql1!mssql: service MSSQLSERVER is stopped
[CRITICAL] sql2!mssql: service MSSQLSERVER is stopped
```

Result: **CRITICAL** (exit code 2)

## Load-balanced farms

### 4. One of three web servers is down

`-w 3: -c 2:` are ranges on the number of OK services: fewer than 3 OK is a WARNING, fewer than 2
CRITICAL. One failed web server is a WARNING: the farm still works, but has no reserve.

`apache2` on `web2` becomes CRITICAL: *connection refused*.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service apache2 --host web1,web2,web3 -w 3: -c 2:
```

```text
WARNING - 2 of 3 'apache2' services OK (1 critical) | 'ok'=2;3:;2:;0;3 'warning'=0;;;0;3 'critical'=1;;;0;3 'unknown'=0;;;0;3
[OK] web1!apache2: OK
[CRITICAL] web2!apache2: connection refused
[OK] web3!apache2: OK
```

Result: **WARNING** (exit code 1)

### 5. Two of three web servers are down

With only one web server left the farm is overloaded: fewer than 2 OK is CRITICAL.

`apache2` becomes CRITICAL on `web2` and `web3`.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service apache2 --host web1,web2,web3 -w 3: -c 2:
```

```text
CRITICAL - 1 of 3 'apache2' services OK (2 critical) | 'ok'=1;3:;2:;0;3 'warning'=0;;;0;3 'critical'=2;;;0;3 'unknown'=0;;;0;3
[OK] web1!apache2: OK
[CRITICAL] web2!apache2: connection refused
[CRITICAL] web3!apache2: timeout after 10 s
```

Result: **CRITICAL** (exit code 2)

### 6. A WARNING is not OK

Only OK services count as available. A web server in WARNING state (e.g. slow) is not counted as OK.

`apache2` on `web3` becomes WARNING: *response time 4.2 s*.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service apache2 --host web1,web2,web3 -w 3: -c 2:
```

```text
WARNING - 2 of 3 'apache2' services OK (1 warning) | 'ok'=2;3:;2:;0;3 'warning'=1;;;0;3 'critical'=0;;;0;3 'unknown'=0;;;0;3
[OK] web1!apache2: OK
[OK] web2!apache2: OK
[WARNING] web3!apache2: response time 4.2 s
```

Result: **WARNING** (exit code 1)

### 7. Hosts one by one

`-H` can be repeated instead of a comma list.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service apache2 -H web1 -H web2 -H web3 -w 3: -c 2:
```

```text
OK - 3 of 3 'apache2' services OK | 'ok'=3;3:;2:;0;3 'warning'=0;;;0;3 'critical'=0;;;0;3 'unknown'=0;;;0;3
[OK] web1!apache2: OK
[OK] web2!apache2: OK
[OK] web3!apache2: OK
```

Result: **OK** (exit code 0)

### 8. All hosts of a host group

`--hostgroup` takes all hosts of a host group as members, so a new web server is included as soon
as it is in the group. `-c 2:`: at least two must be OK.

`apache2` on `web1` becomes CRITICAL.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service apache2 --hostgroup webservers -c 2:
```

```text
OK - 2 of 3 'apache2' services OK (1 critical) | 'ok'=2;;2:;0;3 'warning'=0;;;0;3 'critical'=1;;;0;3 'unknown'=0;;;0;3
[CRITICAL] web1!apache2: connection refused
[OK] web2!apache2: OK
[OK] web3!apache2: OK
```

Result: **OK** (exit code 0)

## Active/passive: exactly one

### 9. Exactly one node is active

A scheduler must run on exactly one node: `-c 1:1`. The service `scheduler-active` is OK on the
active node and CRITICAL on the passive one.

`scheduler-active` is OK on `app1` and CRITICAL (*scheduler is passive*) on `app2`.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service scheduler-active --host app1,app2 -c 1:1
```

```text
OK - 1 of 2 'scheduler-active' services OK (1 critical) | 'ok'=1;;1:1;0;2 'warning'=0;;;0;2 'critical'=1;;;0;2 'unknown'=0;;;0;2
[OK] app1!scheduler-active: OK
[CRITICAL] app2!scheduler-active: scheduler is passive
```

Result: **OK** (exit code 0)

### 10. Both nodes are active (split brain)

Two active schedulers are as bad as none: jobs would run twice. With `-c 1:1` that is CRITICAL.

`scheduler-active` is OK on both nodes.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service scheduler-active --host app1,app2 -c 1:1
```

```text
CRITICAL - 2 of 2 'scheduler-active' services OK | 'ok'=2;;1:1;0;2 'warning'=0;;;0;2 'critical'=0;;;0;2 'unknown'=0;;;0;2
[OK] app1!scheduler-active: OK
[OK] app2!scheduler-active: OK
```

Result: **CRITICAL** (exit code 2)

## Downtimes, acknowledgements and missing services

### 11. A node in a downtime

A node in maintenance is not available to the cluster, so a downtime does not change the count.
The long output marks it with *(in downtime)*.

`web2` is in maintenance: `apache2` is CRITICAL and has a downtime.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service apache2 --hostgroup webservers -w 3: -c 2:
```

```text
WARNING - 2 of 3 'apache2' services OK (1 critical) | 'ok'=2;3:;2:;0;3 'warning'=0;;;0;3 'critical'=1;;;0;3 'unknown'=0;;;0;3
[OK] web1!apache2: OK
[CRITICAL] web2!apache2 (in downtime): connection refused
[OK] web3!apache2: OK
```

Result: **WARNING** (exit code 1)

### 12. An acknowledged problem

An acknowledgement also does not change the count; it is marked with *(acknowledged)*.

`apache2` on `web3` is CRITICAL and the problem is acknowledged.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service apache2 --hostgroup webservers -w 3: -c 2:
```

```text
WARNING - 2 of 3 'apache2' services OK (1 critical) | 'ok'=2;3:;2:;0;3 'warning'=0;;;0;3 'critical'=1;;;0;3 'unknown'=0;;;0;3
[OK] web1!apache2: OK
[OK] web2!apache2: OK
[CRITICAL] web3!apache2 (acknowledged): connection refused
```

Result: **WARNING** (exit code 1)

### 13. A service that was never checked

A service without a check result yet (pending) counts as UNKNOWN, not as OK.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service reporting --host app1,app2
```

```text
CRITICAL - 0 of 2 'reporting' services OK (2 unknown) | 'ok'=0;;1:;0;2 'warning'=0;;;0;2 'critical'=0;;;0;2 'unknown'=2;;;0;2
[UNKNOWN] app1!reporting (pending):
[UNKNOWN] app2!reporting (pending):
```

Result: **CRITICAL** (exit code 2)

### 14. A host without the service

A named host that does not have the service is listed as *not found* and does not count as OK.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service apache2 --host web1,sql1 -c 2:
```

```text
CRITICAL - 1 of 2 'apache2' services OK (1 not found) | 'ok'=1;;2:;0;2 'warning'=0;;;0;2 'critical'=0;;;0;2 'unknown'=0;;;0;2
[OK] web1!apache2: OK
[MISSING] sql1!apache2: service not found
```

Result: **CRITICAL** (exit code 2)

### 15. No service found at all

If none of the hosts has the service, the configuration is wrong (a typo in the name): UNKNOWN.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service apache --host web1,web2
```

```text
UNKNOWN - no service 'apache' found on web1, web2
```

Result: **UNKNOWN** (exit code 3)

## Connecting to the API

### 16. Connection settings from the environment

URL, user and password can also come from the environment variables `ICINGA_API_URL`,
`ICINGA_API_USER` and `ICINGA_API_PASSWORD`, so they do not have to be repeated in every command.

```sh
export ICINGA_API_PASSWORD=change-me
export ICINGA_API_URL=https://icinga.example.com:5665
export ICINGA_API_USER=cluster-check
check_cluster --ca /var/lib/icinga2/certs/ca.crt --service apache2 --hostgroup webservers
```

```text
OK - 3 of 3 'apache2' services OK | 'ok'=3;;1:;0;3 'warning'=0;;;0;3 'critical'=0;;;0;3 'unknown'=0;;;0;3
[OK] web1!apache2: OK
[OK] web2!apache2: OK
[OK] web3!apache2: OK
```

Result: **OK** (exit code 0)

### 17. Wrong password

Authentication errors are UNKNOWN with the reason, never CRITICAL.

```sh
export ICINGA_API_PASSWORD=wrong
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service apache2 --host web1
```

```text
UNKNOWN - Icinga API: authentication failed for user 'cluster-check'
```

Result: **UNKNOWN** (exit code 3)

### 18. Host name does not match the certificate

The host name in `--api-url` must match the API certificate, usually the FQDN of the Icinga node.
`localhost` does not.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://localhost:5665 --ca /var/lib/icinga2/certs/ca.crt --api-user cluster-check --service apache2 --host web1
```

```text
UNKNOWN - Icinga API request to https://localhost:5665/v1/objects/services failed: io: invalid peer certificate: certificate not valid for name "localhost"; certificate is only valid for DnsName("icinga.example.com")
```

Result: **UNKNOWN** (exit code 3)

### 19. Certificate of an unknown CA

Without `--ca` the system's certificate store is used. The Icinga CA is not in it, so the
certificate is rejected. Pass the Icinga CA with `--ca`.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --api-user cluster-check --service apache2 --host web1
```

```text
UNKNOWN - Icinga API request to https://icinga.example.com:5665/v1/objects/services failed: io: invalid peer certificate: UnknownIssuer
```

Result: **UNKNOWN** (exit code 3)

### 20. Without certificate check (tests only)

`--insecure` skips the certificate check. Only for tests: anyone could pretend to be the API.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://localhost:5665 --insecure --api-user cluster-check --service apache2 --host web1,web2
```

```text
OK - 2 of 2 'apache2' services OK | 'ok'=2;;1:;0;2 'warning'=0;;;0;2 'critical'=0;;;0;2 'unknown'=0;;;0;2
[OK] web1!apache2: OK
[OK] web2!apache2: OK
```

Result: **OK** (exit code 0)

### 21. API not reachable

If the API does not answer (wrong port, Icinga stopped), the check reports UNKNOWN with the reason.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://localhost:5999 --insecure --api-user cluster-check --service apache2 --host web1
```

```text
UNKNOWN - Icinga API request to https://localhost:5999/v1/objects/services failed: io: Connection refused (os error 111)
```

Result: **UNKNOWN** (exit code 3)

### 22. No members given

`--host` or `--hostgroup` is required.

```sh
export ICINGA_API_PASSWORD=change-me
check_cluster --api-url https://icinga.example.com:5665 --api-user cluster-check --service apache2
```

```text
UNKNOWN - invalid arguments: the following required arguments were not provided:
use --help for usage
```

Result: **UNKNOWN** (exit code 3)

