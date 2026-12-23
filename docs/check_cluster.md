# check_cluster

Evaluate the state of one service on several hosts via the Icinga 2 REST API.
Platforms: Windows, Linux, macOS.

Tested examples with real outputs: [check_cluster scenarios](scenarios/check_cluster.md).

The check does not test the hosts itself. It reads the **hard state** of a service that
Icinga already checks on every cluster member and counts how many are OK. `-w`/`-c` are
ranges on the **number of OK services**. Without them at least one must be OK (`-c 1:`),
the typical failover case.

Downtimes and acknowledgements do not change the counting (a node in maintenance is not
available to the cluster); they are marked in the long output. A service that was never
checked counts as UNKNOWN, a host without the service as "not found". If no service is
found at all, the result is UNKNOWN.

## Options

| Option | Meaning |
|---|---|
| `--api-url URL` | Base URL of the API, default `https://localhost:5665`; env `ICINGA_API_URL` |
| `--api-user USER` | API user; env `ICINGA_API_USER` |
| `--api-password PW` | Password; better via env `ICINGA_API_PASSWORD` or `--api-password-file` (not visible in the process list) |
| `--api-password-file FILE` | File with the password in its first line; takes precedence over the other two |
| `--ca FILE` | CA certificate (PEM) to verify the API certificate, usually the Icinga CA |
| `--insecure` | Do not verify the certificate (tests only) |
| `--allow-http` | Permit an `http://` URL; the password is then sent unencrypted (tests only) |
| `-s, --service NAME` | Name of the service object, e.g. `apache2` (required) |
| `-H, --host HOST` | Cluster members; comma separated or repeated |
| `-g, --hostgroup GROUP` | All hosts of this host group are members |

`--host` or `--hostgroup` is required. Plus the
[shared options](options.md#options-shared-by-all-checks).

Without `--ca` the system's certificate store is used. The host name in `--api-url` must
match the API certificate (usually the FQDN of the Icinga node).

## Icinga setup

An API user that may read services:

```icinga2
object ApiUser "cluster-check" {
  password = "change-me"
  permissions = [ "objects/query/Service", "objects/query/Host" ]
}
```

## Examples

### Failover and load balancing

```sh
export ICINGA_API_PASSWORD='change-me'

# failover pair: at least one of two nodes must run the service (default -c 1:)
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt \
  --api-user cluster-check --service mssql --host sql1,sql2

# web farm of three: warn when one is down, critical when two are down
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt \
  --api-user cluster-check --service apache2 --host web1,web2,web3 -w 3: -c 2:

# same, hosts given one by one
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt \
  --api-user cluster-check --service apache2 -H web1 -H web2 -H web3 -w 3: -c 2:

# all hosts of a host group, at least 4 OK
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt \
  --api-user cluster-check --service nginx --hostgroup webservers -c 4:
```

### Active/passive: exactly one must run

```sh
# exactly one node runs the scheduler; two active is as bad as none
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt \
  --api-user cluster-check --service scheduler-active --host app1,app2 -c 1:1
```

### Connection variants

```sh
# URL, user and password from the environment
export ICINGA_API_URL=https://icinga.example.com:5665
export ICINGA_API_USER=cluster-check
export ICINGA_API_PASSWORD='change-me'
check_cluster --ca /etc/icinga2/pki/ca.crt --service apache2 --hostgroup webservers

# password from a file that only the monitoring user can read (chmod 600)
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt \
  --api-user cluster-check --api-password-file /etc/icinga2/cluster-check.pw \
  --service apache2 --hostgroup webservers

# the API certificate is signed by a CA in the system store
check_cluster --api-url https://icinga.example.com:5665 --api-user cluster-check \
  --service apache2 --host web1,web2

# lab only: no certificate check
check_cluster --api-url https://192.168.1.10:5665 --insecure --api-user cluster-check \
  --service apache2 --host web1,web2

# slow API: longer timeout
check_cluster --api-url https://icinga.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt \
  --api-user cluster-check --service apache2 --hostgroup webservers --timeout 60s
```

## Output

```text
WARNING - 2 of 3 'apache2' services OK (1 critical) | 'ok'=2;3:;2:;0;3 'warning'=0;;;0;3 'critical'=1;;;0;3 'unknown'=0;;;0;3
[OK] web1!apache2: HTTP OK
[CRITICAL] web2!apache2 (acknowledged): connection refused
[OK] web3!apache2 (in downtime): HTTP OK
```

## Performance data

`ok` (with thresholds), `warning`, `critical`, `unknown` – each with max = number of members.

## Notes

- Only `https://` URLs are accepted, and redirects are not followed, so the password never
  leaves the verified connection.
- Names are passed to the API as filter variables, never inserted into the filter text, so
  quotes or special characters in host or service names are safe.
- Authentication errors, certificate errors and an unreachable API are UNKNOWN with the reason.
