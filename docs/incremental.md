# Incremental mode (`--incremental`)

Log checks normally count everything in a time window (`--since 15m`): one error stays
CRITICAL until it drops out of the window and then turns OK by itself. With `--incremental`
the check remembers in a state file how far it has read and counts only what is **new since
the last run**. Supported by [check_journal](check_journal.md),
[check_eventlog](check_eventlog.md),
[check_filecontent](check_filecontent.md) (there: only lines added since the
last run, so an old error in a log no longer alerts until the log is rotated) and
[check_file](check_file.md) (there: only files that did not match in the last
run).

| Option | Meaning |
|---|---|
| `--incremental` | Count only what is new since the last run |
| `--hold DURATION` | Matches of earlier runs within this time count too, so an alert stays up (e.g. `1h`); without it a new match is reported by one run only |
| `--state-file FILE` | State file; default: a file named after the filter options in the state directory |

- **State directory:** `/var/lib/lostping/omniplugins` on Linux (the packages create it for
  the user `icinga` or `nagios`), `%LOCALAPPDATA%\lostping\OmniPlugins\state` on Windows, i.e.
  in the profile of the user running the check. For an agent running as `NetworkService` that
  is `C:\Windows\ServiceProfiles\NetworkService\AppData\Local\…`, for `LocalSystem`
  `C:\Windows\System32\config\systemprofile\AppData\Local\…`. The user running the check must
  be allowed to write there, otherwise use `--state-file`.
- **Keep it private:** state files may contain log messages, and whoever can change them can
  hide an alert. For `--state-file` choose a directory that only the monitoring user can
  write to, not `/tmp` or `C:\ProgramData`. Up to version 1.1.2 the Windows default was
  `C:\ProgramData\lostping\OmniPlugins\state`; that directory can be deleted.
- **One state per service:** the file name is derived from the filter options, the
  thresholds and `--hold`, so two services never take each other's new entries away. After
  changing one of them the check starts over.
- **First run and pauses:** without a state the check reads the `--since` window. `--since`
  also limits how far back a later run reads, e.g. after the agent was down for days.
  check_filecontent and check_file have no time window: their first run counts everything
  (check_file can limit it with `--newer-than`).
- **Failed runs lose nothing:** the state is only written after a successful run (UNKNOWN,
  timeout and suppressed runs leave it unchanged); it is replaced atomically.
- The thresholds apply to the new matches plus, with `--hold`, the held ones. The
  performance data shows both: the checked value (`entries`, `events`, `lines` or `count`,
  depending on the check) and `new`.

```icinga2
apply Service "nginx-errors" {
  check_command = "omni-journal"
  command_endpoint = host.name
  vars.omni_journal_unit = [ "nginx" ]
  vars.omni_journal_priority = "err"
  vars.omni_incremental = true
  vars.omni_hold = "1h"
  assign where "nginx" in host.vars.apps
}
```
