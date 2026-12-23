# OmniPlugins documentation

## Checks

| Check | Purpose | Scenarios |
|---|---|---|
| [check_file](check_file.md) | Count files, check their age or size, or the total size of a directory | [examples](scenarios/check_file.md) |
| [check_filecontent](check_filecontent.md) | Search files for text and count the matching lines | [examples](scenarios/check_filecontent.md) |
| [check_disk](check_disk.md) | Used or free space of local disks | [examples](scenarios/check_disk.md) |
| [check_process](check_process.md) | Count processes, check their memory and CPU usage | [examples](scenarios/check_process.md) |
| [check_cluster](check_cluster.md) | Evaluate one service on several hosts via the Icinga 2 API | [examples](scenarios/check_cluster.md) |
| [check_service](check_service.md) | State of Windows services and systemd services | [examples](scenarios/check_service.md) |
| [check_eventlog](check_eventlog.md) | Count matching events in a Windows event log | [examples](scenarios/check_eventlog.md) |
| [check_journal](check_journal.md) | Count matching entries in the systemd journal | [examples](scenarios/check_journal.md) |
| [check_perfcounter](check_perfcounter.md) | Read Windows performance counters | [examples](scenarios/check_perfcounter.md) |
| [check_window](check_window.md) | Find open windows and dialogs (legacy programs, error dialogs) | [examples](scenarios/check_window.md) |

## Topics

- [Output, exit codes and shared options](options.md)
- [Check scenarios](scenarios/README.md): tested situations for every check, with real outputs
- [Incremental mode](incremental.md)
- [Icinga 2 integration](icinga.md)
- [Installation and building](installation.md)
- [Changelog](../CHANGELOG.md)
