# Security

## Supported versions

Only the latest release gets security fixes.

## Reporting a vulnerability

Please do not open a public issue. Report it privately:

- on GitHub: [Report a vulnerability](https://github.com/lostping/OmniPlugins/security/advisories/new), or
- by email: the current address is always on
  <https://www.lostping.de/info-und-kontakt/kontakt/>.

Helpful are the version (`check_... --version`), the operating system, the command and what
an attacker could achieve. English and German are both fine. This is a spare time project, so
an answer may take a few days.

## Checking a download

Every package has a `.sha256` file. The packages of a release are built by GitHub Actions from
the tagged source; an attestation proves it:

```sh
gh attestation verify omniplugins-1.1.3-linux-x64.tar.gz --repo lostping/OmniPlugins
```

The Windows programs are not signed with a code signing certificate.

## Running the checks safely

- Install the plugins where only administrators can write.
- Run them with as few rights as possible; only `check_window` needs `LocalSystem` to look
  into the sessions of other users.
- Pass the API password of `check_cluster` with `ICINGA_API_PASSWORD` or
  `--api-password-file`, not on the command line.
- Choose a directory for `--state-file` that only the monitoring user can write to.
