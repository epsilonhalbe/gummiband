#!/bin/sh
# Create the "gummiband" AVD from the already installed arm64 API 34 image.
#
# Why not `android emulator create`: it takes only a device profile and picks its own
# system image (it tried to download an API 36 Play Store image). avdmanager from the
# brew `android-commandlinetools` cask cannot see an SDK outside its own prefix. So the
# two small AVD files are written directly; the emulator accepts them.
set -eu

avd_home="${ANDROID_AVD_HOME:-$HOME/.android/avd}"
dir="$avd_home/gummiband.avd"
image="system-images/android-34/google_apis/arm64-v8a/"

[ -d "${ANDROID_HOME:?}/$image" ] || { echo "missing $ANDROID_HOME/$image; run android sdk install first" >&2; exit 1; }

mkdir -p "$dir"
cat > "$avd_home/gummiband.ini" <<EOF
avd.ini.encoding=UTF-8
path=$dir
path.rel=avd/gummiband.avd
target=android-34
EOF
cat > "$dir/config.ini" <<EOF
AvdId=gummiband
avd.ini.displayname=gummiband
PlayStore.enabled=false
abi.type=arm64-v8a
hw.cpu.arch=arm64
hw.device.name=medium_phone
hw.lcd.width=1080
hw.lcd.height=2400
hw.lcd.density=420
hw.ramSize=2048
hw.keyboard=yes
hw.gpu.enabled=yes
hw.gpu.mode=auto
disk.dataPartition.size=6G
image.sysdir.1=$image
tag.id=google_apis
tag.display=Google APIs
EOF
echo "created AVD gummiband in $dir"
