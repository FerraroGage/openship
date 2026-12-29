#!/bin/bash
# Opens the app on a pretend screen and checks that it stays open and makes its list.
set -e
data=$(mktemp -d)
OPENSHIP_DATA="$data" dbus-run-session -- xvfb-run -a "$1" > "$data/log" 2>&1 &
for _ in $(seq 40); do
  sleep 0.5
  [ -f "$data/inventory.db" ] && break
done
sleep 4
if [ -f "$data/inventory.db" ] && kill -0 $!; then
  echo "It opens."
  kill $!
else
  cat "$data/log"
  exit 1
fi
