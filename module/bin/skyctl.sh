#!/system/bin/sh
set -eu
umask 077

# WebUI hosts run commands through the system shell; boot scripts already run in BusyBox
# ash standalone mode (KernelSU module guide). Use the manager's BusyBox either way.
if [ -z "${SKY_INTEGRITY_SUITE_BUSYBOX_REEXEC:-}" ]; then
  for busybox in /data/adb/ksu/bin/busybox /data/adb/ap/bin/busybox /data/adb/magisk/busybox; do
    if [ -x "$busybox" ]; then
      export SKY_INTEGRITY_SUITE_BUSYBOX_REEXEC=1
      export ASH_STANDALONE=1
      exec "$busybox" sh "$0" "$@"
    fi
  done
fi

SCRIPT_DIR="$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)"
MODULE_ROOT="${SKY_INTEGRITY_SUITE_ROOT:-$(CDPATH='' cd -- "$SCRIPT_DIR/.." && pwd)}"
case "$MODULE_ROOT" in
  /data/adb/modules/sky-integrity-suite-lite|/data/adb/modules_update/sky-integrity-suite-lite)
    DEFAULT_DATA_ROOT="/data/adb/sky-integrity-suite-lite"
    ;;
  /data/adb/modules/*|/data/adb/modules_update/*)
    DEFAULT_DATA_ROOT="/data/adb/sky-integrity-suite"
    ;;
  *)
    DEFAULT_DATA_ROOT="$MODULE_ROOT"
    ;;
esac
DATA_ROOT="${SKY_INTEGRITY_SUITE_DATA_ROOT:-$DEFAULT_DATA_ROOT}"
SEARCHED_CANDIDATES=""
# Callers that parse output (the WebUI, boot scripts) never attach a terminal.
WANTS_JSON=1
[ -t 1 ] && WANTS_JSON=0

for candidate in \
  "$MODULE_ROOT/bin/skyd" \
  "$MODULE_ROOT/target/aarch64-linux-android/release/skyd" \
  "$MODULE_ROOT/target/aarch64-linux-android/debug/skyd" \
  "$MODULE_ROOT/target/release/skyd" \
  "$MODULE_ROOT/target/debug/skyd" \
  "$MODULE_ROOT"/target/*-linux-android/release/skyd \
  "$MODULE_ROOT"/target/*-linux-android/debug/skyd
do
  if [ -n "$SEARCHED_CANDIDATES" ]; then
    SEARCHED_CANDIDATES="$SEARCHED_CANDIDATES, "
  fi
  SEARCHED_CANDIDATES="${SEARCHED_CANDIDATES}${candidate}"

  if [ -f "$candidate" ] && [ ! -x "$candidate" ]; then
    chmod 700 "$candidate" 2>/dev/null || true
  fi

  if [ -x "$candidate" ]; then
    export SKY_INTEGRITY_SUITE_ROOT="$MODULE_ROOT"
    export SKY_INTEGRITY_SUITE_DATA_ROOT="$DATA_ROOT"
    if "$candidate" "$@"; then
      exit 0
    else
      status=$?
    fi
    if [ "$status" -eq 126 ] || [ "$status" -eq 127 ]; then
      continue
    fi

    exit "$status"
  fi
done

if [ "$WANTS_JSON" -eq 1 ]; then
  printf '%s\n' "{\"ok\":false,\"api\":1,\"command\":\"bootstrap.wrapper\",\"data\":null,\"error\":{\"code\":\"binary_not_found\",\"message\":\"Sky Integrity Suite backend binary is missing or not executable.\",\"details\":{\"module_root\":\"$MODULE_ROOT\",\"searched\":\"$SEARCHED_CANDIDATES\"}}}"
else
  echo "Sky Integrity Suite backend binary is missing or not executable under $MODULE_ROOT" >&2
  echo "searched: $SEARCHED_CANDIDATES" >&2
fi

exit 127
