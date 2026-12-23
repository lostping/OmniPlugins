# OmniPlugins

[![CI](https://github.com/lostping/OmniPlugins/actions/workflows/ci.yml/badge.svg)](https://github.com/lostping/OmniPlugins/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/lostping/OmniPlugins)](https://github.com/lostping/OmniPlugins/releases/latest)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)](LICENSE)

Monitoring plugins for Icinga 2 and Nagios by [LostPing](https://www.lostping.de), written in Rust.
Each check is a single, statically linked executable without runtime dependencies.

| Check | Platforms | Purpose |
|---|---|---|
| [check_file](docs/check_file.md) | <img width="36" height="36" src="assets/media/windows-icon.svg"> <img width="36" height="36" src="assets/media/linux-icon.svg"> <img width="36" height="36" src="assets/media/macos-icon.svg"> | Count files, check their age or size, or the total size of a directory |
| [check_filecontent](docs/check_filecontent.md) | <img width="36" height="36" src="assets/media/windows-icon.svg"> <img width="36" height="36" src="assets/media/linux-icon.svg"> <img width="36" height="36" src="assets/media/macos-icon.svg"> | Search files for text and count the matching lines |
| [check_disk](docs/check_disk.md) | <img width="36" height="36" src="assets/media/windows-icon.svg"> <img width="36" height="36" src="assets/media/linux-icon.svg"> <img width="36" height="36" src="assets/media/macos-icon.svg"> | Used or free space of local disks |
| [check_process](docs/check_process.md) | <img width="36" height="36" src="assets/media/windows-icon.svg"> <img width="36" height="36" src="assets/media/linux-icon.svg"> <img width="36" height="36" src="assets/media/macos-icon.svg"> | Count processes, check their memory and CPU usage |
| [check_cluster](docs/check_cluster.md) | <img width="36" height="36" src="assets/media/windows-icon.svg"> <img width="36" height="36" src="assets/media/linux-icon.svg"> <img width="36" height="36" src="assets/media/macos-icon.svg"> | Evaluate one service on several hosts via the Icinga 2 API |
| [check_service](docs/check_service.md) | <img width="36" height="36" src="assets/media/windows-icon.svg"> <img width="36" height="36" src="assets/media/linux-icon.svg"> | State of Windows services and systemd services |
| [check_eventlog](docs/check_eventlog.md) | <img width="36" height="36" src="assets/media/windows-icon.svg"> | Count matching events in a Windows event log |
| [check_journal](docs/check_journal.md) | <img width="36" height="36" src="assets/media/linux-icon.svg"> | Count matching entries in the systemd journal |
| [check_perfcounter](docs/check_perfcounter.md) | <img width="36" height="36" src="assets/media/windows-icon.svg"> | Read Windows performance counters |
| [check_window](docs/check_window.md) | <img width="36" height="36" src="assets/media/windows-icon.svg"> | Find open windows and dialogs (legacy programs, error dialogs) |

Checks also build on the platforms they do not support, but there they only report
`UNKNOWN - ... is only supported on ...`.

## Download

Packages are on the [releases page](https://github.com/lostping/OmniPlugins/releases/latest), each for x64 and ARM64
(macOS: only x64 for now, it needs Rosetta 2 on Macs with Apple silicon):

| System | Package |
|---|---|
| Windows | `omniplugins-<version>-windows-….zip` |
| Debian, Ubuntu | `monitoring-plugins-omni_<version>-1_….deb` |
| Fedora, RHEL, SUSE | `monitoring-plugins-omni-<version>-1.….rpm` |
| other Linux | `omniplugins-<version>-linux-….tar.gz` (static) |
| macOS | `omniplugins-<version>-macos-….tar.gz` |

How to check a download: [SECURITY.md](https://github.com/lostping/OmniPlugins/blob/main/SECURITY.md#checking-a-download).

## Documentation

| Topic | |
|---|---|
| [Output, exit codes and shared options](docs/options.md) | status line, exit codes, `-w`/`-c` ranges, durations, sizes, time windows |
| [Check scenarios](docs/scenarios/README.md) | tested situations for every check, with commands and real outputs |
| [Incremental mode](docs/incremental.md) | count only what is new since the last run (`--incremental`, `--hold`) |
| [Icinga 2 integration](docs/icinga.md) | CheckCommands, variables, examples |
| [Installation and building](docs/installation.md) | release packages, building from source |
| [Changelog](CHANGELOG.md) | changes per release |

Each check has its own page, linked in the table above.

## Background

OmniPlugins goes back to a set of C# plugins I wrote about 14 years ago and always
wanted to open source, but never did. Over the last three years I rewrote parts of
them in Go in my spare time. This project is the Rust port of that work, and the
first version I am releasing.

**Use of AI:** I ported my Go code to Rust with the help of Claude, an LLM. It also
wrote the documentation and helped with additional security checks. I was
skeptical about LLMs at first, but without this help the project would probably
still be unfinished. I review the changes, test the plugins and take responsibility
for what is released.

## Contributing and security

See [CONTRIBUTING.md](https://github.com/lostping/OmniPlugins/blob/main/CONTRIBUTING.md). Please report security problems privately as described
in [SECURITY.md](https://github.com/lostping/OmniPlugins/blob/main/SECURITY.md).

## License

GPL-3.0-or-later, see [LICENSE](LICENSE).
