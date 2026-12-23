# check_window

Find open windows and dialogs by title, dialog text, window class or process.
Platform: Windows.

Tested examples with real outputs: [check_window scenarios](scenarios/check_window.md).

A fallback for programs that write no logs and can only be monitored by their window:
"is the program open?" or "is an error dialog shown?". It also finds windows without a
title and reads the text inside a dialog (message, labels, buttons). A hung program cannot
block the check: every request to a window times out after 200 ms.

**`-w`/`-c` are required** – ranges on the number of matching windows:

| Wanted | Threshold |
|---|---|
| the window must be open | `-c 1:` |
| the window must not be open (error dialog) | `-c 0` |
| exactly one window | `-c 1:1` |

## Sessions and the Icinga agent

The check searches **all logged-on user sessions** (active and disconnected). An agent
running as a Windows service lives in session 0 and cannot see user windows directly; the
check then starts a short-lived helper in each user session with the token of the user
logged on there. This needs **LocalSystem** (the default account of the Icinga agent).
Sessions that cannot be read make the result at least UNKNOWN. If no user is logged on at
all, the result is `--no-session` (default UNKNOWN).

## Options

| Option | Meaning |
|---|---|
| `--title TEXT` | Window title |
| `--text TEXT` | Text inside the window (dialog content) |
| `--class TEXT` | Window class, e.g. `#32770` for standard dialogs |
| `--process NAME` | Executable of the owning process (`.exe` optional) |
| `-x, --exclude TITLE` | Skip windows whose title matches; repeat for several |
| `--match substring\|exact\|regex\|glob` | How the patterns are matched; default `substring` |
| `--case-sensitive` | Case-sensitive matching (default: case-insensitive) |
| `--include-hidden` | Include invisible windows |
| `--session all\|console\|ID` | Sessions to search; default `all` |
| `--no-session STATE` | State if no user is logged on; default `unknown` |
| `-l, --list` | List the matching windows; with `-v` all windows (to find title/class/text) |

All given filters must match (AND). Plus the
[shared options](options.md#options-shared-by-all-checks).

## Examples

### Is the program open?

```sh
# a window of legacy.exe must exist
check_window --process legacy.exe -c 1:

# by title
check_window --title 'Legacy App' -c 1:

# by process and title together
check_window --process legacy --title 'Legacy App - Connected' -c 1:

# exactly one main window
check_window --process legacy --class LegacyMainWnd -c 1:1

# a title that changes: regular expression
check_window --process legacy --title '^Legacy App v\d+\.\d+' --match regex -c 1:
```

### Error dialogs must not be open

```sh
# any standard dialog of the program
check_window --process legacy --class '#32770' -c 0

# a dialog with a certain message (also without title)
check_window --class '#32770' --text 'fatal error' -c 0

# message box of a crashed C++ runtime
check_window --text 'Microsoft Visual C++ Runtime Library' -c 0
check_window --title 'Runtime Error' -c 0

# Windows error reporting dialog for a program
check_window --title 'legacy.exe' --text 'has stopped working' -c 0

# warn on one dialog, critical from three
check_window --process legacy --class '#32770' -w 0 -c 2

# several possible messages via regex
check_window --process legacy --text '(access violation|out of memory|fatal)' --match regex -c 0
```

### Exclusions, hidden windows

```sh
# all windows of the program except its splash screen and tray window
check_window --process legacy --exclude Splash --exclude 'Tray' -c 1:

# the program may run hidden in the tray
check_window --process legacy --include-hidden -c 1:

# case-sensitive title
check_window --title 'ERROR' --case-sensitive -c 0
```

### Sessions

```sh
# only the console session (physically logged-on user / RDP console)
check_window --process legacy --session console -c 1:

# one specific session
check_window --process legacy --session 2 -c 1:

# nobody logged on means the program cannot run → CRITICAL instead of UNKNOWN
check_window --process legacy --no-session critical -c 1:

# terminal server: at most one instance per server over all sessions
check_window --process legacy --title 'Legacy App' -c 0:1
```

### Finding title, class and text for the configuration

```sh
# all windows of a program with class and dialog text
check_window --process legacy -c 0: --list -v

# every window of every session
check_window -c 0: --list -v
```

### Time restrictions

```sh
# the program only has to run on working days during business hours
check_window --process legacy -c 1: --skip-weekday Sat,Sun --only-between 07:00-18:00
```

## Output

```text
CRITICAL - 1 window matches text 'fatal error' and class '#32770' (session 2 (operator)): [#32770] of legacy.exe | 'windows'=1;;0;0
* session 2 pid 4711 legacy.exe [#32770] '': Fatal error 42 at 0x0040 OK
```

## Performance data

`windows` – number of matching windows, with the thresholds.

## Notes

- Test as LocalSystem from an administrator console: `psexec -s check_window.exe --process explorer -c 1: --list`.
- The check's own console window is ignored (its title contains the program name).
- Text is read from child controls; programs that draw their text themselves (no controls)
  only expose the title.
