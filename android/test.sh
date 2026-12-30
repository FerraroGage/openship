#!/bin/bash
# Opens the app on a pretend phone, looks at its pages, updates it from a pretend GitHub, and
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
# What isn't on the screen may stand further down.
tap() {
  for n in $(seq 15); do
    look
    at=$(adb shell cat /sdcard/ui.xml | python3 "$here/find.py" "$1") && { adb shell input tap $at; sleep 2; return; }
    [ "$n" -lt 4 ] || adb shell input swipe 540 1700 540 1000 400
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

# It finds the new version by itself, without any key, and waits
sees 'A new version is ready'; shot 1-news; tap Later
sees 'is ready. It goes in when you leave'; shot 1-start
# The camera belongs to the app, so opening it isn't leaving
adb shell pm grant $app android.permission.CAMERA
tap 'Scan the code'; sees 'Point the camera'; sleep 4; shot 1-scan; tap Cancel; sees 'Just looking'
[ "$(number)" = versionCode=1 ] || { echo "It is $(number)"; exit 1; }
down; tap 'Open the made-up shop'; sees 'Start packing'; shot 2-home
tap Orders; sees 'Get new orders'; shot 2-orders
tap Products; sees 'Washer lid switch'; shot 3-products
tap 'Washer lid switch'; sees 'Bigger view'; shot 4-product
adb shell input keyevent BACK; sleep 1; sees 'Add item'
# Counting with the camera, which belongs to the app too
tap Count; sees 'Count a shelf'; tap 'Scan with the camera'; sees 'Each one counts as one more'; sleep 3; shot 4-bars; tap Done; sees 'Count a shelf'; tap List; sees 'Add item'
# The made-up shop talks and listens with the phone's own speech services
tap Pack; tap 'Start packing'; sees 'record audio'; tap 'While using the app'; sees 'Group 1 of 6'; sleep 14; look; shot 5-voice
adb logcat -d -s OpenShip | tail -8
adb shell cat /sdcard/ui.xml | grep -oE "Listening|Voice|speech service[^\"]*" | sort -u | sed 's/^/     /'
tap 'Print labels'; sees 'pretend label'; shot 5-pack

# Leaving it puts the new version in
tap 'Link my PC'; sees 'Scan the code'
[ "$(number)" = versionCode=1 ] || { echo "It is $(number)"; exit 1; }
adb shell appops set $app REQUEST_INSTALL_PACKAGES allow
adb shell input keyevent HOME
for _ in $(seq 30); do [ "$(number)" = versionCode=2 ] && break; sleep 1; done
[ "$(number)" = versionCode=2 ] || { shot stuck; adb logcat -d | grep -iE 'PackageInstaller|test1' | tail -30; exit 1; }
echo 'ok   updates by itself'
# Android closes the old version once the new one is in, so give it a moment.
sleep 8
adb shell pm revoke $app android.permission.RECORD_AUDIO; adb shell pm clear-permission-flags $app android.permission.RECORD_AUDIO user-set user-fixed

# What it takes while nobody touches it: memory, and how much of one processor in 20 seconds.
takes() {
  spent() { adb shell "for p in \$(pidof $app); do cat /proc/\$p/stat; done" | awk '{ n += $14 + $15 } END { print n + 0 }'; }
  sleep 8; was=$(spent); sleep 20; now=$(spent)
  echo "     $1: $(adb shell dumpsys meminfo $app | awk '/TOTAL PSS|TOTAL:/ { print int(($3 ~ /^[0-9]+$/ ? $3 : $2) / 1024); exit }') MB, $(( (now - was) * 100 / 2000 ))% of one processor"
}

# The shop on the phone itself: it opens, is set up, keeps a part, and is still there after the app was closed
adb shell am force-stop $app; adb shell am start -W -n $app/.Main
tap 'Run my shop on this phone'; sees 'Welcome to OpenShip'; sleep 3; shot 6-alone
tap 'Skip setup'; sees 'Connect a store'; shot 6-alone-home
tap Products; tap 'Add item'; sees 'Part number'; shot 6-alone-add
tap Name; adb shell input text Dryer%sbelt; adb shell input keyevent BACK; sleep 1; tap 'Save   Button'; sees 'WH-1001'; sees 'Dryer belt'; shot 6-alone-item
tap More; tap Settings; tap 'Updates and data Version, backups and exports';  tap 'Export products'; sees 'Saved '; shot 6-alone-saved
for _ in $(seq 10); do adb shell ls /sdcard/Download | grep Inventory && break; sleep 1; done
adb shell ls /sdcard/Download | grep -q Inventory || { echo 'The list is not in Downloads.'; exit 1; }
echo 'ok   the list is in Downloads'
adb shell am force-stop $app; adb shell am start -W -n $app/.Main; sees 'Connect a store'
tap Products; sees 'Dryer belt'; echo 'ok   the shop on the phone is kept'
takes 'the shop on the phone, resting'
adb shell run-as $app true 2>/dev/null || true
tap More; tap 'Start page'; sees 'Open it'; shot 6-alone-start

# A PC on the same Wi-Fi is found by itself, and lets the phone in after a yes there
adb emu redir add udp:8718:8718
sees 'PRETEND-PC'; shot 8-found; tap 'Connect to PRETEND-PC'; sees '4821'; shot 8-knock
curl -s http://127.0.0.1:8123/yes > /dev/null; sees 'Orders from the PC'; echo 'ok   it is let in without a code'
tap 'Use another PC'; tap 'Forget it'; sees 'Scan the code'

# The PC: only one inside the own network, only after a yes, and it is remembered
adb shell am start -W -a android.intent.action.VIEW -d openship://8.8.8.8:8717/0123456789abcdef0123456789abcdef/app/ -p $app
sees "isn't an address from OpenShip"; tap OK
adb shell am start -W -a android.intent.action.VIEW -d openship://10.0.2.2:8123/0123456789abcdef0123456789abcdef/app/ -p $app
sees 'Connect to 10.0.2.2'; shot 9-ask; tap Connect; sees 'Orders from the PC'; shot 9-linked
# The microphone, only after a yes, and only while the app is on the screen
tap Talk; sees 'record audio'; shot 9-mic; tap 'While using the app'; sees 'Levels keep coming'; shot 9-talk
heard() { curl -s http://127.0.0.1:8123/heard; }
a=$(heard); sleep 5; b=$(heard); echo "     sound: $a then $b"
python3 -c 'import sys; a, b = map(eval, sys.argv[1:]); r = (b[1] - a[1]) / 5; print("     bytes a second:", r); sys.exit(not 24000 < r < 40000)' "$a" "$b" || exit 1
echo 'ok   sends what the microphone hears'
adb shell input keyevent HOME; sleep 2; a=$(heard); sleep 3; [ "$a" = "$(heard)" ] || { echo 'It still listens.'; exit 1; }
echo 'ok   stops when the app is left'
adb shell am force-stop $app; adb shell am start -W -n $app/.Main; sees 'Orders from the PC'
adb shell am force-stop $app; kill $pretend; sleep 1; adb shell am start -W -n $app/.Main; sees 'be found'; shot 9-lost
adb shell cmd uimode night yes; sleep 3; adb shell am force-stop $app; adb shell am start -W -n $app/.Main; sees 'be found'; shot 9-night
# The app must not have crashed, and its pages must not have had an error. The browser underneath grumbles about its own folders.
adb logcat -d | grep -A2 'FATAL EXCEPTION' | grep "Process: $app" && exit 1
adb logcat -d | grep -E 'chromium.*CONSOLE.*(Uncaught|Error)' && exit 1
echo 'It works on Android.'
