#!/bin/bash
# Opens the app on a pretend phone, looks at its pages, updates it from a pretend GitHub that wants a key, and
# links it to a pretend PC.
# Usage: test.sh <old.apk> <new.apk> <pictures folder>
set -e
app=io.github.ferrarogage.openship
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$3"
shot() { adb exec-out screencap -p > "$pics/$1.png"; }
pics=$3
number() { adb shell dumpsys package $app | grep -oE 'versionCode=[0-9]+' | head -1; }
# What is on the screen. A slow pretend phone says over the app that something doesn't respond, so that is told to wait.
look() {
  adb shell uiautomator dump /sdcard/ui.xml > /dev/null 2>&1 || true
  if adb shell cat /sdcard/ui.xml | grep -q "t responding"; then
    at=$(adb shell cat /sdcard/ui.xml | python3 "$here/find.py" Wait) && adb shell input tap $at && sleep 3
    adb shell uiautomator dump /sdcard/ui.xml > /dev/null 2>&1 || true
  fi
}
# Taps the middle of the thing on screen that has these words.
tap() {
  for _ in $(seq 15); do
    look
    at=$(adb shell cat /sdcard/ui.xml | python3 "$here/find.py" "$1") && { adb shell input tap $at; sleep 2; return; }
    sleep 1
  done
  echo "Can't find $1"; shot missing; adb logcat -d -b crash | tail -20; adb logcat -d | grep -E 'ANR in|Killing' | tail -5; adb shell cat /sdcard/ui.xml | python3 "$here/find.py" || true; exit 1
}
sees() {
  for _ in $(seq 40); do
    look
    adb shell cat /sdcard/ui.xml | grep -q "$1" && { echo "ok   $1"; return; }
    sleep 1
  done
  echo "Never saw: $1"; shot missing; adb logcat -d -b crash | tail -20; adb logcat -d | grep -E 'ANR in|Killing' | tail -5; adb shell cat /sdcard/ui.xml | python3 "$here/find.py" || true; exit 1
}
# The End key: on a slow phone a swipe can turn into a long press, which picks text.
down() { for _ in 1 2; do adb shell input keyevent 123; sleep 1; done; }
python3 "$here/pretend.py" "$2" & pretend=$!; trap "kill $pretend 2>/dev/null || true" EXIT
adb install -r "$1"
adb shell am start -W -n $app/.Main

# The made-up shop
sees 'A made-up shop'; sees 'Start packing'; shot 1-home
tap Orders; sees 'Get new orders'; shot 2-orders
tap Products; sees 'Washer lid switch'; shot 3-products
tap 'Washer lid switch'; sees 'Bigger view'; shot 4-product
adb shell input keyevent BACK; sleep 1; sees 'Add item'
tap Pack; tap 'Start packing'; sees 'Group 1 of 6'; tap 'Print labels'; sees 'Practice labels printed'; shot 5-pack

# Updates
tap 'Connect to my PC'; sees 'Link a phone'; shot 6-connect
down; sees 'Add a GitHub key'; shot 7-updates
tap 'Make a key'; sleep 3; adb shell dumpsys activity activities | grep -m1 ResumedActivity | tee /dev/stderr | grep -vq $app || { echo 'GitHub did not open'; exit 1; }
adb shell am start -W -n $app/.Main; down
# Android doesn't tell what a box for a secret is called.
tap secret-box; adb shell input text test-key; adb shell input keyevent 66; sleep 1; adb shell input keyevent 111
sees 'A new version is ready'; shot 8-news; tap Later
sees 'is ready. It goes in when you leave'; shot 8-ready
[ "$(number)" = versionCode=1 ] || { echo "It is $(number)"; exit 1; }
adb shell appops set $app REQUEST_INSTALL_PACKAGES allow
adb shell input keyevent HOME
for _ in $(seq 30); do [ "$(number)" = versionCode=2 ] && break; sleep 1; done
[ "$(number)" = versionCode=2 ] || { shot stuck; adb logcat -d | grep -iE 'PackageInstaller|test1' | tail -30; exit 1; }
echo 'ok   updates by itself'
# Android closes the old version once the new one is in, so give it a moment.
sleep 8

# The PC: only one inside the own network, only after a yes, and it is remembered
adb shell am start -W -a android.intent.action.VIEW -d openship://8.8.8.8:8717/0123456789abcdef0123456789abcdef/app/ -p $app
sees "isn't an address from OpenShip"; tap OK
adb shell am start -W -a android.intent.action.VIEW -d openship://10.0.2.2:8123/0123456789abcdef0123456789abcdef/app/ -p $app
sees 'Connect to 10.0.2.2'; shot 9-ask; tap Connect; sees 'Orders from the PC'; shot 9-linked
adb shell am force-stop $app; adb shell am start -W -n $app/.Main; sees 'Orders from the PC'
adb shell am force-stop $app; kill $pretend; sleep 1; adb shell am start -W -n $app/.Main; sees 'be found'; shot 9-lost
adb shell cmd uimode night yes; sleep 3; adb shell am force-stop $app; adb shell am start -W -n $app/.Main; sees 'be found'; shot 9-night
# The app must not have crashed, and its pages must not have had an error. The browser underneath grumbles about its own folders.
adb logcat -d | grep -A2 'FATAL EXCEPTION' | grep "Process: $app" && exit 1
adb logcat -d | grep -E 'chromium.*CONSOLE.*(Uncaught|Error)' && exit 1
echo 'It works on Android.'
