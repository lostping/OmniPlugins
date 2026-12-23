# Changelog

All notable changes to the lostping OmniPlugins. The project follows
[Semantic Versioning](https://semver.org/).

## [1.1.3] – 2026-12-23

Security release: the results of a security review of the source code.

### Changed

- **Incremental mode on Windows:** the state files moved from
  `C:\ProgramData\lostping\OmniPlugins\state`, where every local user could read them and create
  some, to the profile of the user running the check (`%LOCALAPPDATA%\lostping\OmniPlugins\state`).
  The first run after the update therefore starts over like a first run. The old directory can
  be deleted. `--state-file` is unchanged.
- **check_cluster:** `http://` URLs are rejected, because they send the password unencrypted
  (`--allow-http` permits them for tests); redirects are no longer followed.
- New state files on Linux are readable only by the user running the check, and temporary
  files are never written through an existing file or link.

### Added

- **check_cluster:** `--api-password-file` reads the API password from a file.
- Packages can be built for ARM64 and macOS (`xtask dist --target`, `packaging/build-linux.sh`
  on ARM64). The macOS package is released only for x64 for now; ARM64 will follow.

### Fixed

- **check_window:** the helper started in a user session inherited all inheritable handles of
  the service, not only its output pipe, and the size of its answer was not limited.
- Control characters (e.g. terminal escape sequences in log lines) are removed from the output.

### Security of the build

- Windows binaries use Control Flow Guard and load the DLLs they are linked to from System32
  only; integer overflows are checked in release builds.
- All dependencies updated; `chrono` replaced by `jiff`, `zbus` 6 instead of the unmaintained
  `zvariant`/`zbus_names`. CI checks the dependencies with `cargo deny`.
- Release builds use `--locked` and container images pinned by digest.

## [1.1.2] – 2026-12-22

### Changed

- **check_eventlog:** `--level information` no longer matches the audit events of the
  Security log (they have level 0 too). Use `audit-success` or `audit-failure` for them.

### Fixed

- **check_eventlog:** events of the Security log were shown as `(information)`, because
  audit events have level 0. They are now shown as `(audit failure)` or `(audit success)`,
  like in the Event Viewer. The status line names the level as in the option
  (`audit-failure` instead of `auditfailure`).

## [1.1.1] – 2026-12-22

### Added

- **Check scenarios:** [docs/scenarios](docs/scenarios/README.md) shows 374 situations for all
  checks, each with the command, an explanation and the real output. The scenarios are
  repeatable (`cargo run -p xtask -- scenarios run`) and ship in the packages.

### Fixed

- **check_process on Windows:** `--metric cpu` always reported about 0 %. The CPU usage is
  now computed from the CPU time the processes used between the two samples.
- **check_journal:** a `--unit` pattern without unit type that does not end with `*`
  (`php*-fpm`) matched nothing, because `journalctl` adds `.service` only to plain names.
  The check now adds it to such patterns.
- **check_file on Linux:** `--time created` always reported UNKNOWN with the static (musl)
  release builds. The creation time is now read with `statx` directly.

## [1.1.0] – 2026-12-22

### Added

- **check_service on Linux:** systemd services via D-Bus, by name, alias, instance or
  pattern, and `--auto` for all enabled services. A successful oneshot service and units
  waiting for activation or skipped by a condition count as OK; `failed` is always CRITICAL.
  See [check_service](docs/check_service.md).
- **check_journal** (Linux): count matching entries in the systemd journal by unit,
  identifier, priority, journal fields, text or regular expression. See
  [check_journal](docs/check_journal.md).
- **Incremental mode** (`--incremental`, `--hold`, `--state-file`) for check_journal,
  check_eventlog, check_filecontent and check_file: count only what is new since the last
  run, optionally keeping an alert up for a while. See [incremental mode](docs/incremental.md).
- The Linux packages contain check_service and check_journal (now 7 checks) and create the
  state directory `/var/lib/lostping/omniplugins` for the monitoring user.
- Icinga 2: CheckCommand `omni-journal` and template `omni-incremental` (used by
  `omni-journal`, `omni-eventlog`, `omni-filecontent` and `omni-file`).

### Changed

- Documentation moved to `docs/`: one page per check plus pages for the shared options,
  incremental mode, Icinga 2 and installation. The packages contain the same structure.
- Building from source needs Rust 1.95 or newer.

## [1.0.0] – 2026-11-12

First release: new implementation of the legacy C# plugins to Rust, with check_file, check_filecontent,
check_disk, check_process, check_cluster, check_service (Windows), check_eventlog,
check_perfcounter and check_window.
