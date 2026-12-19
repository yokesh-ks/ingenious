#!/bin/sh
# Test and build the Android companion in apps/android (#585, ADR 0033):
# the string generator's tests, the JVM core module's tests, the app's
# unit tests and a debug APK. Needs Node 22, a JDK 17 or newer and the
# Android SDK (ANDROID_HOME). CI job: android.
#
# Usage: scripts/check-android.sh

set -e
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root/apps/android"
node --test "tools/test/*.test.mjs"
./gradlew --no-daemon test assembleDebug
echo "android: ok"
