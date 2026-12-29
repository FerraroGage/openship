#!/bin/bash
# Waits for the pretend phone.
for n in $(seq 80); do
  [ "$(timeout 10 adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && break
  [ "$n" = 80 ] && { tail -20 phone.log; exit 1; }
  sleep 3
done
set -e
sleep 20
for s in window_animation_scale transition_animation_scale animator_duration_scale; do adb shell settings put global $s 0; done
adb shell input keyevent 82
adb devices
# Right after it starts, a slow one is still busy with itself.
for n in $(seq 40); do
  [ "$(adb shell cat /proc/loadavg | awk '{print ($1 < 4)}')" = 1 ] && break
  sleep 5
done
adb shell cat /proc/loadavg
