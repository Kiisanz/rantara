#!/usr/bin/env bash
# Reports a systemd job's outcome to a dead-man's-switch monitor. Used as ExecStopPost, where
# systemd sets $SERVICE_RESULT and $EXIT_STATUS.
#
#   heartbeat.sh <job>      e.g. snapshot, backup
#
# The ping URL comes from deploy/monitoring.env (chmod 600, not in git), for example
#   RANTARA_HEARTBEAT_SNAPSHOT=https://hc-ping.com/<uuid>
#   RANTARA_HEARTBEAT_BACKUP=https://hc-ping.com/<uuid>
#   RANTARA_HEARTBEAT_WEATHER=https://hc-ping.com/<uuid>
# Healthchecks.io URLs get `/<exit status>` plus the job's last log lines; Uptime Kuma push URLs
# (`/api/push/`) get `?status=up|down`. With no URL configured the script does nothing.
set -uo pipefail

job="${1:?usage: heartbeat.sh <job>}"
dir="$(cd "$(dirname "$0")" && pwd)"
[ -r "$dir/monitoring.env" ] && . "$dir/monitoring.env"
var="RANTARA_HEARTBEAT_$(echo "$job" | tr '[:lower:]-' '[:upper:]_')"
url="${!var:-}"
[ -n "$url" ] || exit 0

status=0
if [ "${SERVICE_RESULT:-success}" != success ]; then
    status="${EXIT_STATUS:-1}"
    [[ "$status" =~ ^[0-9]+$ ]] && [ "$status" -ne 0 ] || status=1
fi

if [[ "$url" == */api/push/* ]]; then
    state=up; [ "$status" -eq 0 ] || state=down
    curl -fsS -m 10 --retry 3 -o /dev/null -G "$url" \
        --data-urlencode "status=$state" --data-urlencode "msg=rantara-$job exit $status"
else
    journalctl -u "rantara-$job.service" -n 40 --no-pager -o cat 2>/dev/null | tail -c 10000 |
        curl -fsS -m 10 --retry 3 -o /dev/null --data-binary @- "$url/$status"
fi
