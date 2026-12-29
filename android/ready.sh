#!/bin/bash
# Waits for the pretend phone.
for n in $(seq 80); do
  [ "$(timeout 10 adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && break
  [ "$n" = 80 ] && { tail -20 phone.log; exit 1; }
  sleep 3
done
set -e
sleep 10
for s in window_animation_scale transition_animation_scale animator_duration_scale; do adb shell settings put global $s 0; done
adb shell input keyevent 82
adb devices
