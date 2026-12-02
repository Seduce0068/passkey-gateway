#!/usr/bin/env bash
# Start the Android emulator and open the DSH Web GUI in Chrome.
# The AVD userdata persists, so a passkey login done once survives restarts.
# Usage: emulator-dsh.sh [--avd NAME] [--status] [--stop]
set -uo pipefail

SDK="${ANDROID_SDK_ROOT:-/home/koppe/.local/share/android-sdk}"
AVD="orb_api36"
SERIAL="emulator-5554"
UNIT="dsh-android-emulator"
GUI_URL="https://onoderakeita-systemproductname.tailb706b0.ts.net:8445/"
PKG="com.android.chrome"

while [ $# -gt 0 ]; do
	case "$1" in
		--avd) AVD="${2:?--avd needs a name}"; shift 2 ;;
		--status) STATUS_ONLY=1; shift ;;
		--stop) STOP_ONLY=1; shift ;;
		*) printf 'unknown argument: %s\n' "$1" >&2; exit 2 ;;
	esac
done

if [ "${STOP_ONLY:-0}" = 1 ]; then
	systemctl --user stop "$UNIT.service" && printf 'stopped %s\n' "$UNIT"
	exit $?
fi

if [ "${STATUS_ONLY:-0}" = 1 ]; then
	printf 'unit: %s\n' "$(systemctl --user is-active "$UNIT.service")"
	printf 'avds:\n'; "$SDK/emulator/emulator" -list-avds 2>/dev/null | sed 's/^/  /'
	printf 'devices:\n'; adb devices | tail -n +2 | sed 's/^/  /'
	exit 0
fi

[ -x "$SDK/emulator/emulator" ] || { printf 'emulator missing under %s\n' "$SDK" >&2; exit 1; }
[ -r /dev/kvm ] || printf 'warning: /dev/kvm unreadable; the emulator will be slow\n' >&2

# A long-lived emulator must outlive the caller: a plain background child is
# reaped with the shell, so run it as a user unit instead.
if ! adb devices | grep -q "^${SERIAL}[[:space:]]*device$"; then
	printf 'starting AVD %s as %s.service\n' "$AVD" "$UNIT"
	systemctl --user reset-failed "$UNIT.service" 2>/dev/null
	# -gpu guest: guest-side software GL. Host swiftshader_indirect segfaulted
	# after a few minutes (SIGSEGV, 5.5G peak) on this host.
	systemd-run --user --unit="$UNIT" --collect \
		--setenv="ANDROID_SDK_ROOT=$SDK" --setenv="HOME=$HOME" --setenv="DISPLAY=${DISPLAY:-:1}" \
		"$SDK/emulator/emulator" -avd "$AVD" -gpu guest -no-audio -no-snapshot-load >/dev/null
fi

printf 'waiting for boot'
for _ in $(seq 1 90); do
	if [ "$(adb -s "$SERIAL" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; then
		printf ' ok\n'; break
	fi
	printf '.'; sleep 2
done
[ "$(adb -s "$SERIAL" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] \
	|| { printf '\nboot did not complete; see journalctl --user -u %s\n' "$UNIT" >&2; exit 1; }

adb -s "$SERIAL" shell svc power stayon true >/dev/null 2>&1
adb -s "$SERIAL" shell 'input keyevent KEYCODE_WAKEUP' >/dev/null 2>&1

printf 'opening %s\n' "$GUI_URL"
adb -s "$SERIAL" shell "am start -a android.intent.action.VIEW -d '$GUI_URL' -p $PKG" >/dev/null 2>&1

printf 'ready: %s (AVD %s, unit %s)\n' "$SERIAL" "$AVD" "$UNIT"
printf 'first visit needs a login; the AVD keeps that session afterwards\n'
