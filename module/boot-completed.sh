#!/system/bin/sh
# Runs once boot has completed and `pm` works (KernelSU and APatch call it directly; on
# Magisk service.sh does). Nothing here may block or fail the boot.

# Do not run the OEM-sensitive pass when a caller reaches this hook prematurely.
[ "$(getprop sys.boot_completed)" = "1" ] || exit 1

MODPATH=${0%/*}
SKYCTL="$MODPATH/bin/skyctl.sh"
TSPA_DIR="/data/adb/modules/tsupport-advance"
TSPA_FLAG="/storage/emulated/0/stop-tspa-auto-target"

sh "$MODPATH/prop.sh" || true
if [ -x "$MODPATH/play-integrity/pif-engine" ]; then
  PIF_ENGINE_MODULE="$MODPATH/play-integrity" \
    "$MODPATH/play-integrity/pif-engine" stage late >/dev/null 2>&1 \
    || sh "$MODPATH/prop.sh" --fallback || true
fi

"$SKYCTL" tricky-store entry apply >/dev/null 2>&1 || true
"$SKYCTL" tricky-store auto-apply >/dev/null 2>&1 || true
# Keybox and fingerprint refreshes are manual only: fetching a fresh
# keybox or Pixel fingerprint at boot can replace a working STRONG
# setup, so nothing is fetched or applied here automatically.
"$SKYCTL" describe >/dev/null 2>&1 || true

if [ -f "$MODPATH/boot-system.sh" ]; then
  # shellcheck source=boot-system.sh
  . "$MODPATH/boot-system.sh"
fi

install_bundled_module() {
  zip_path=$1
  stamp_path=$2
  module_id=$3
  [ -f "$zip_path" ] || return 0
  new_hash=$(sha256sum "$zip_path" 2>/dev/null | awk '{print $1}')
  old_hash=$(cat "$stamp_path" 2>/dev/null || true)
  if [ -n "$new_hash" ] && { [ "$new_hash" != "$old_hash" ] || [ ! -d "/data/adb/modules/$module_id" ]; }; then
    (
      if command -v ksud >/dev/null 2>&1; then
        ksud module install "$zip_path" >/dev/null 2>&1
      elif command -v apd >/dev/null 2>&1; then
        apd module install "$zip_path" >/dev/null 2>&1
      elif command -v magisk >/dev/null 2>&1; then
        magisk --install-module "$zip_path" >/dev/null 2>&1
      else
        false
      fi
    ) && {
      mkdir -p /data/adb/sky-integrity-suite
      printf '%s\n' "$new_hash" > "$stamp_path"
    } || true
  fi
}

install_bundled_module "$MODPATH/zygisk-next/zygisk-next.zip" "/data/adb/sky-integrity-suite/zygisk-next.sha256" "zygisksu"
install_bundled_module "$MODPATH/hma-oss/hma-oss-zygisk.zip" "/data/adb/sky-integrity-suite/hma-oss.sha256" "hma_oss_zygisk"
install_bundled_module "$MODPATH/zygisk-detach/zygisk-detach.zip" "/data/adb/sky-integrity-suite/zygisk-detach.sha256" "zygisk-detach"

# TSupport-Advance rewrites the target list on its own unless this flag exists (as Tricky
# Addon does). Shared storage appears only after the user unlocks the device.
tries=0
until [ -d /storage/emulated/0/Android ] || [ "$tries" -ge 90 ]; do
  sleep 2
  tries=$((tries + 1))
done
if [ -d "$TSPA_DIR" ]; then
  touch "$TSPA_FLAG" 2>/dev/null || true
else
  rm -f "$TSPA_FLAG"
fi
