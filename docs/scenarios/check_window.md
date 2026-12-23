# check_window scenarios

`check_window` finds open windows and dialogs by title, dialog text, window class or process. It
is meant for programs that write no logs and can only be watched through their windows. See
[check_window](../check_window.md) for the full option reference.

The scenarios use a small test program `legacy.exe` (a Windows Forms program built by
`tests/scenarios/helpers/make-legacy.ps1`). It can show a main window, an error message box or
an invisible window. The user name is shown as `svc_monitor`.

Each scenario explains the situation, shows the command with its real output and the resulting state (exit code). Paths of the test data are shown as `C:\omni\data` (Windows) or `/tmp/omni/data` (Linux).

Tested with: Windows 1.1.3.

## Contents

- **Is the program open?**
  - [1. A window of the program must be open](#1-a-window-of-the-program-must-be-open)
  - [2. The program is not running](#2-the-program-is-not-running)
  - [3. Show the matching windows](#3-show-the-matching-windows)
  - [4. Find the window by its title](#4-find-the-window-by-its-title)
  - [5. Title and program together](#5-title-and-program-together)
  - [6. A title that changes](#6-a-title-that-changes)
  - [7. The exact title](#7-the-exact-title)
  - [8. Exactly one main window](#8-exactly-one-main-window)
- **Error dialogs must not be open**
  - [9. Any standard dialog of the program](#9-any-standard-dialog-of-the-program)
  - [10. No dialog open](#10-no-dialog-open)
  - [11. A dialog with a certain message](#11-a-dialog-with-a-certain-message)
  - [12. One of several messages](#12-one-of-several-messages)
  - [13. Warn at one dialog, critical from several](#13-warn-at-one-dialog-critical-from-several)
- **Exclusions and hidden windows**
  - [14. Ignore a splash screen](#14-ignore-a-splash-screen)
  - [15. A program that runs hidden](#15-a-program-that-runs-hidden)
  - [16. Exact case](#16-exact-case)
- **Sessions**
  - [17. One specific session](#17-one-specific-session)
  - [18. Only the console session](#18-only-the-console-session)
  - [19. A session without a user](#19-a-session-without-a-user)
  - [20. Nobody logged on at all](#20-nobody-logged-on-at-all)
  - [21. Run by the Icinga agent as a service](#21-run-by-the-icinga-agent-as-a-service)
- **Finding title, class and text**
  - [22. List every window to find the right filters](#22-list-every-window-to-find-the-right-filters)
- **Wrong options**
  - [23. Thresholds are required](#23-thresholds-are-required)
  - [24. Invalid regular expression](#24-invalid-regular-expression)
- **Checking only at certain times**
  - [25. Only on working days](#25-only-on-working-days)

## Test data

- **error**: `legacy.exe` with its main window *Legacy App v2.3 - Connected* and an error message box with the
title *Legacy App* and the text *Fatal error 42 at 0x0040* (a standard dialog, class `#32770`).
- **main**: `legacy.exe` with its main window *Legacy App v2.3 - Connected* (with the label *Status: connected*).
- **program**: the test program `legacy.exe`, not started yet.

## Is the program open?

### 1. A window of the program must be open

`--process legacy -c 1:` requires at least one window of `legacy.exe` (`.exe` is optional). The
status line names the session and the first window found.

Test data: **main** (see [Test data](#test-data)).

```sh
check_window --process legacy -c 1:
```

```text
OK - 1 window matches process 'legacy' (session 5 (svc_monitor)): 'Legacy App v2.3 - Connected' of legacy.exe | 'windows'=1;;1:;0
```

Result: **OK** (exit code 0)

### 2. The program is not running

Without a matching window the check is CRITICAL: the program was closed or has crashed.

Test data: **program** (see [Test data](#test-data)).

```sh
check_window --process legacy -c 1:
```

```text
CRITICAL - 0 windows match process 'legacy' (session 5 (svc_monitor)) | 'windows'=0;;1:;0
```

Result: **CRITICAL** (exit code 2)

### 3. Show the matching windows

`--list` shows every matching window: session, process ID, program, window class in brackets,
title in quotes and the text inside the window.

Test data: **main** (see [Test data](#test-data)).

```sh
check_window --process legacy -c 1: --list
```

```text
OK - 1 window matches process 'legacy' (session 5 (svc_monitor)): 'Legacy App v2.3 - Connected' of legacy.exe | 'windows'=1;;1:;0
* session 5 pid 11708 legacy.exe [WindowsForms10.Window.8.app.0.34f5582_r6_ad1] 'Legacy App v2.3 - Connected': Status: connected
```

Result: **OK** (exit code 0)

### 4. Find the window by its title

`--title` matches part of the window title, without regard to case.

Test data: **main** (see [Test data](#test-data)).

```sh
check_window --title 'legacy app' -c 1:
```

```text
OK - 1 window matches title 'legacy app' (session 5 (svc_monitor)): 'Legacy App v2.3 - Connected' of legacy.exe | 'windows'=1;;1:;0
```

Result: **OK** (exit code 0)

### 5. Title and program together

All filters must match. The main window must say *Connected*; when the program loses its
connection and the title changes to *Disconnected*, the check is CRITICAL.

Test data: **program** (see [Test data](#test-data)).

`legacy.exe` runs, but its title says *Legacy App v2.3 - Disconnected*.

```sh
check_window --process legacy --title 'Legacy App v2.3 - Connected' -c 1:
```

```text
CRITICAL - 0 windows match title 'Legacy App v2.3 - Connected' and process 'legacy' (session 5 (svc_monitor)) | 'windows'=0;;1:;0
```

Result: **CRITICAL** (exit code 2)

### 6. A title that changes

With `--match regex`, `^Legacy App v\d+\.\d+` matches the title for any version number.

Test data: **main** (see [Test data](#test-data)).

```sh
check_window --process legacy --title '^Legacy App v\d+\.\d+' --match regex -c 1:
```

```text
OK - 1 window matches title '^Legacy App v\d+\.\d+' and process 'legacy' (session 5 (svc_monitor)): 'Legacy App v2.3 - Connected' of legacy.exe | 'windows'=1;;1:;0
```

Result: **OK** (exit code 0)

### 7. The exact title

`--match exact` requires the whole title; part of it is not enough.

Test data: **main** (see [Test data](#test-data)).

```sh
check_window --title 'Legacy App' --match exact -c 1:
```

```text
CRITICAL - 0 windows match title 'Legacy App' (session 5 (svc_monitor)) | 'windows'=0;;1:;0
```

Result: **CRITICAL** (exit code 2)

```sh
check_window --title 'Legacy App v2.3 - Connected' --match exact -c 1:
```

```text
OK - 1 window matches title 'Legacy App v2.3 - Connected' (session 5 (svc_monitor)): 'Legacy App v2.3 - Connected' of legacy.exe | 'windows'=1;;1:;0
```

Result: **OK** (exit code 0)

### 8. Exactly one main window

`-c 1:1` requires exactly one window. A program started twice by mistake is CRITICAL.

Test data: **main** (see [Test data](#test-data)).

The program is started a second time:

```sh
check_window --title 'Legacy App v2.3' -c 1:1
```

```text
CRITICAL - 2 windows match title 'Legacy App v2.3' (session 5 (svc_monitor)): 'Legacy App v2.3 - Connected' of legacy.exe | 'windows'=2;;1:1;0
```

Result: **CRITICAL** (exit code 2)

## Error dialogs must not be open

### 9. Any standard dialog of the program

Message boxes and most dialogs have the window class `#32770`. `-c 0` makes every such dialog of
the program CRITICAL.

Test data: **error** (see [Test data](#test-data)).

```sh
check_window --process legacy --class '#32770' -c 0 --list
```

```text
CRITICAL - 1 window matches class '#32770' and process 'legacy' (session 5 (svc_monitor)): 'Legacy App' of legacy.exe | 'windows'=1;;0;0
* session 5 pid 19328 legacy.exe [#32770] 'Legacy App': OK Fatal error 42 at 0x0040
```

Result: **CRITICAL** (exit code 2)

### 10. No dialog open

As long as only the main window is open, the dialog check is OK.

Test data: **main** (see [Test data](#test-data)).

```sh
check_window --process legacy --class '#32770' -c 0
```

```text
OK - 0 windows match class '#32770' and process 'legacy' (session 5 (svc_monitor)) | 'windows'=0;;0;0
```

Result: **OK** (exit code 0)

### 11. A dialog with a certain message

`--text` searches the text inside the window: the message, labels and buttons. This also finds
dialogs whose title says nothing.

Test data: **error** (see [Test data](#test-data)).

```sh
check_window --class '#32770' --text 'fatal error' -c 0
```

```text
CRITICAL - 1 window matches text 'fatal error' and class '#32770' (session 5 (svc_monitor)): 'Legacy App' of legacy.exe | 'windows'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 12. One of several messages

A regular expression lists several possible messages.

Test data: **error** (see [Test data](#test-data)).

```sh
check_window --process legacy --text '(access violation|out of memory|fatal)' --match regex -c 0
```

```text
CRITICAL - 1 window matches text '(access violation¦out of memory¦fatal)' and process 'legacy' (session 5 (svc_monitor)): 'Legacy App' of legacy.exe | 'windows'=1;;0;0
```

Result: **CRITICAL** (exit code 2)

### 13. Warn at one dialog, critical from several

`-w 0 -c 1`: one open dialog is a WARNING, two or more CRITICAL.

Test data: **error** (see [Test data](#test-data)).

```sh
check_window --process legacy --class '#32770' -w 0 -c 1
```

```text
WARNING - 1 window matches class '#32770' and process 'legacy' (session 5 (svc_monitor)): 'Legacy App' of legacy.exe | 'windows'=1;0;1;0
```

Result: **WARNING** (exit code 1)

A second message box opens:

```sh
check_window --process legacy --class '#32770' -w 0 -c 1
```

```text
CRITICAL - 2 windows match class '#32770' and process 'legacy' (session 5 (svc_monitor)): 'Legacy App' of legacy.exe | 'windows'=2;0;1;0
```

Result: **CRITICAL** (exit code 2)

## Exclusions and hidden windows

### 14. Ignore a splash screen

While the program starts it shows a splash screen. `--exclude Splash` ignores windows with this
title, so only the real main window counts.

Test data: **program** (see [Test data](#test-data)).

Only the splash screen *Legacy App - Splash* is open.

```sh
check_window --process legacy --exclude Splash -c 1:
```

```text
CRITICAL - 0 windows match process 'legacy' (session 5 (svc_monitor)) | 'windows'=0;;1:;0
```

Result: **CRITICAL** (exit code 2)

### 15. A program that runs hidden

Some programs run in the tray without a visible window. Invisible windows are ignored by
default; `--include-hidden` counts them too.

Test data: **program** (see [Test data](#test-data)).

`legacy.exe` runs with an invisible window *Legacy Tray*.

```sh
check_window --title 'Legacy Tray' -c 1:
```

```text
CRITICAL - 0 windows match title 'Legacy Tray' (session 5 (svc_monitor)) | 'windows'=0;;1:;0
```

Result: **CRITICAL** (exit code 2)

```sh
check_window --title 'Legacy Tray' --include-hidden -c 1:
```

```text
OK - 1 window matches title 'Legacy Tray' (session 5 (svc_monitor)): 'Legacy Tray' of legacy.exe | 'windows'=1;;1:;0
```

Result: **OK** (exit code 0)

### 16. Exact case

`--case-sensitive` distinguishes `LEGACY` from `Legacy`.

Test data: **main** (see [Test data](#test-data)).

```sh
check_window --title LEGACY -c 1:
```

```text
OK - 1 window matches title 'LEGACY' (session 5 (svc_monitor)): 'Legacy App v2.3 - Connected' of legacy.exe | 'windows'=1;;1:;0
```

Result: **OK** (exit code 0)

```sh
check_window --title LEGACY --case-sensitive -c 1:
```

```text
CRITICAL - 0 windows match title 'LEGACY' (session 5 (svc_monitor)) | 'windows'=0;;1:;0
```

Result: **CRITICAL** (exit code 2)

## Sessions

### 17. One specific session

`--session` limits the search to one session, given by its number (here the session of the test user).

Test data: **main** (see [Test data](#test-data)).

```sh
check_window --process legacy --session 5 -c 1:
```

```text
OK - 1 window matches process 'legacy' (session 5 (svc_monitor)): 'Legacy App v2.3 - Connected' of legacy.exe | 'windows'=1;;1:;0
```

Result: **OK** (exit code 0)

### 18. Only the console session

`--session console` only searches the session at the physical screen. Here the user works over
remote desktop and nobody is logged on at the console, so there is nothing to check: UNKNOWN
(see `--no-session`).

Test data: **main** (see [Test data](#test-data)).

*Needs a test machine on which nobody is logged on at the console (the tester works over remote desktop).*

> Recorded with version 1.1.1; the latest run did not meet the requirement above.

```sh
check_window --process legacy --session console -c 1:
```

```text
UNKNOWN - no user is logged on, no windows to check
```

Result: **UNKNOWN** (exit code 3)

### 19. A session without a user

A session number without a logged-on user cannot be checked: UNKNOWN.

Test data: **main** (see [Test data](#test-data)).

```sh
check_window --process legacy --session 99 -c 1:
```

```text
UNKNOWN - session 99 has no logged-on user
```

Result: **UNKNOWN** (exit code 3)

### 20. Nobody logged on at all

If no user is logged on, a program that needs a desktop cannot run. `--no-session critical` reports
this as CRITICAL instead of the default UNKNOWN.

> **Not tested automatically:** it needs a machine on which no user is logged on, so it cannot run inside the user's own session.

```sh
check_window --process legacy --no-session critical -c 1:
```

Result: **CRITICAL** (exit code 2)

### 21. Run by the Icinga agent as a service

The Icinga agent runs as LocalSystem in session 0, which cannot see user windows. The check then
starts a short-lived helper in every user session and collects the windows from there. To test
this by hand: `psexec -s check_window.exe --process explorer -c 1: --list`.

> **Not tested automatically:** it needs LocalSystem rights (a service or psexec -s from an administrator console).

```sh
check_window --process explorer -c 1: --list
```

Result: **OK** (exit code 0)

## Finding title, class and text

### 22. List every window to find the right filters

`--list -v` lists all windows of all sessions with class, title and text; matching ones are marked
with `*`. Use it once to find out what to put into `--title`, `--class` or `--text`. (The output
lists every window of the test machine, so it is not shown here.)

Test data: **error** (see [Test data](#test-data)).

```sh
check_window --process legacy -c 0: --list -v
```

Result: **OK** (exit code 0)

## Wrong options

### 23. Thresholds are required

Without `-w`/`-c` it is unclear whether the window must be open or must not be open, so the check
refuses to guess and explains both forms.

```sh
check_window --process legacy
```

```text
UNKNOWN - set -w and/or -c: '-c 1:' = window must be open, '-c 0' = window must not be open
```

Result: **UNKNOWN** (exit code 3)

### 24. Invalid regular expression

An invalid expression is UNKNOWN.

```sh
check_window --title '(' --match regex -c 1:
```

```text
UNKNOWN - invalid regex '(': regex parse error:     (     ^ error: unclosed group
```

Result: **UNKNOWN** (exit code 3)

## Checking only at certain times

### 25. Only on working days

The program only has to run on working days. On skipped days the check reports OK (the scenario skips today).

Test data: **program** (see [Test data](#test-data)).

```sh
check_window --process legacy -c 1: --skip-weekday Wed
```

```text
OK - check suppressed on Wed
```

Result: **OK** (exit code 0)

