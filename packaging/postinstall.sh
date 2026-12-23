#!/bin/sh
# Hand the state directory of --incremental to the user that runs the checks:
# icinga (RHEL, Fedora, SUSE) or nagios (Debian, Ubuntu). A directory an administrator
# already gave to another user is left alone.
set -e
dir=/var/lib/lostping/omniplugins
if [ -d "$dir" ] && [ "$(stat -c %U "$dir")" = root ]; then
  for user in icinga nagios; do
    if id "$user" >/dev/null 2>&1; then
      chown "$user" "$dir"
      break
    fi
  done
fi
exit 0
