#!/usr/bin/env bash
# Run only on a fresh disposable RC526 emulator with debug + test APKs installed.
set -eu
[[ "$ANDROID_SERIAL" == emulator-* ]]
adb emu avd name | tr -d '\r' | grep -Fx RC526
runner=io.theficos.riscontro.test/androidx.test.runner.AndroidJUnitRunner
testcase=io.theficos.riscontro.VaultTest#firstSetupRestart
adb shell am instrument -w -e phase interrupt -e class "$testcase" "$runner" &
job=$!
for i in {1..100}; do
    pid=$(adb shell pidof io.theficos.riscontro | tr -d '\r' || true)
    if [[ -n "$pid" ]] && adb logcat -d --pid="$pid" -s RiscontroBench:I | grep -q setup_pending; then
        adb shell am force-stop io.theficos.riscontro
        wait "$job" || true
        adb shell am instrument -w -e class "$testcase" "$runner" | grep -F 'OK (1 test)'
        testcase=io.theficos.riscontro.VaultTest#deliveredBeforeSnapshotCommit
        adb shell pm grant io.theficos.riscontro android.permission.POST_NOTIFICATIONS
        adb shell am instrument -w -e delivery post -e class "$testcase" "$runner" || true
        adb logcat -d -s RiscontroBench:I | grep -F delivery_posted
        adb shell am instrument -w -e delivery recover -e class "$testcase" "$runner" | grep -F 'OK (1 test)'
        exit 0
    fi
    sleep 0.2
done
echo 'No open transaction observed' >&2
exit 1
