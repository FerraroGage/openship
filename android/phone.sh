#!/bin/bash
# Starts a pretend phone on a GitHub computer.
set -e
echo 'KERNEL=="kvm", GROUP="kvm", MODE="0666", OPTIONS+="static_node=kvm"' | sudo tee /etc/udev/rules.d/99-kvm.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --name-match=kvm
export ANDROID_AVD_HOME=$HOME/.android/avd
mkdir -p "$ANDROID_AVD_HOME"
bin=$ANDROID_HOME/cmdline-tools/latest/bin
yes | "$bin/sdkmanager" --install emulator platform-tools 'system-images;android-34;google_apis;x86_64' > /dev/null
echo no | "$bin/avdmanager" create avd -n phone -k 'system-images;android-34;google_apis;x86_64' -d pixel_6
"$ANDROID_HOME/emulator/emulator" -avd phone -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect -memory 3072
