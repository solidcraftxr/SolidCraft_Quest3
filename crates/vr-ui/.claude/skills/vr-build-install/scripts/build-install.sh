#!/usr/bin/env bash
# Builds the headset app, counts the speech libraries in the package, and installs it on the
# attached headset (waiting up to about ten minutes for it to be attached). The app is started
# again only if it was running. `--no-install` stops after the build.
. "$(dirname "${BASH_SOURCE[0]}")/common.sh"
LOG="$LOGS/headset-build.log"
PROFILE="${VR_BUILD_PROFILE---profiling}"
PKG=io.tangencylabs.solidcraft.headset
APK="$TARGET/headset/solidcraft-headset.apk"

start=$(date +%s)
# shellcheck disable=SC2086
cargo xtask headset build $PROFILE > "$LOG" 2>&1
code=$?
echo "== build exit $code after $(( $(date +%s) - start ))s (log: $LOG)"
if [ $code -ne 0 ]; then
  tail -30 "$LOG"
  exit $code
fi
if command -v unzip > /dev/null; then
  echo "== speech libraries in the package: $(unzip -l "$APK" | grep -c -i -E 'sherpa|onnx')"
fi
[ "$1" = "--no-install" ] && exit 0

ADB="${VR_ADB:-adb}"
if ! command -v "$ADB" > /dev/null && [ ! -x "$ADB" ]; then
  echo "== no adb: set VR_ADB in .claude/vr-local.sh" >&2
  exit 3
fi
adb_() { if [ -n "$VR_DEVICE" ]; then "$ADB" -s "$VR_DEVICE" "$@"; else "$ADB" "$@"; fi; }
for _ in $(seq 1 60); do
  if adb_ get-state 2> /dev/null | grep -q "^device"; then
    pid=$(adb_ shell pidof $PKG 2> /dev/null | tr -d '\r')
    echo "== app was running: ${pid:-no}"
    adb_ install -r "$APK" 2>&1 | tail -2
    installed=${PIPESTATUS[0]}
    if [ -n "$pid" ]; then
      adb_ shell am start -n $PKG/android.app.NativeActivity 2>&1 | tail -1
    fi
    adb_ shell dumpsys package $PKG | grep lastUpdateTime
    echo "== install exit $installed"
    exit "$installed"
  fi
  sleep 10
done
echo "== headset not attached; the package is at $APK"
exit 2
