#!/bin/sh
# Sets states, downtimes and acknowledgements in the test Icinga 2 for the check_cluster
# scenarios (objects from tests/scenarios/icinga/omni-cluster.conf).
#
#   icinga.sh state HOST SERVICE 0|1|2|3 'plugin output'
#   icinga.sh downtime HOST SERVICE
#   icinga.sh ack HOST SERVICE
#   icinga.sh reset           all services OK, no downtimes, no acknowledgements
set -eu
api() {
    curl -sSf -k -u scenario-admin:scenario -H 'Accept: application/json' \
        -X POST "https://localhost:5665/v1/$1" -d "$2" >/dev/null
}
filter() { printf '"type":"Service","filter":"host.name==\\"%s\\" && service.name==\\"%s\\""' "$1" "$2"; }
case "$1" in
state)
    api actions/process-check-result "{$(filter "$2" "$3"),\"exit_status\":$4,\"plugin_output\":\"$5\"}"
    ;;
downtime)
    now=$(date +%s)
    api actions/schedule-downtime "{$(filter "$2" "$3"),\"author\":\"scenario\",\"comment\":\"maintenance\",\"start_time\":$now,\"end_time\":$((now + 3600))}"
    ;;
ack)
    api actions/acknowledge-problem "{$(filter "$2" "$3"),\"author\":\"scenario\",\"comment\":\"known\"}"
    ;;
reset)
    api actions/remove-downtime '{"type":"Downtime","filter":"downtime.author==\"scenario\""}' 2>/dev/null || true
    for hs in web1:apache2 web2:apache2 web3:apache2 sql1:mssql sql2:mssql app1:scheduler-active app2:scheduler-active; do
        api actions/remove-acknowledgement "{$(filter "${hs%%:*}" "${hs#*:}")}" 2>/dev/null || true
        api actions/process-check-result "{$(filter "${hs%%:*}" "${hs#*:}"),\"exit_status\":0,\"plugin_output\":\"OK\"}"
    done
    ;;
*) echo "usage: icinga.sh state|downtime|ack|reset ..." >&2; exit 3 ;;
esac
