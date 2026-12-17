# The machine's own settings for the VR build scripts. Copy this file to `.claude/vr-local.sh`
# at the repository root (Git ignores it) and fill it in. Use forward slashes.

# Where cargo builds (one folder per working tree). Leave unset for `<repo>/target`.
# export CARGO_TARGET_DIR="D:/build/solidcraft-vr-target"

# The folder with the speech recogniser's Android libraries, if spoken sizes are wanted.
# export SOLIDCRAFT_HEADSET_SPEECH_LIBS="D:/speech/android-libs"

# adb, if it is not on PATH.
# VR_ADB="C:/Android/Sdk/platform-tools/adb.exe"

# The headset's serial as `adb devices` shows it, when more than one device is attached.
# VR_DEVICE="XXXXXXXXXXXXXX"

# Profile of the headset build: "--profiling" (the default here), "--release" or "".
# VR_BUILD_PROFILE="--profiling"
