# shellcheck shell=sh

sky_module_id() (
  id=$(sed -n 's/^id=//p' "$1/module.prop") || exit 1
  case "$id" in sky-integrity-suite|sky-integrity-suite-lite) ;; *) exit 1 ;; esac
  case "${1##*/}" in
    sky-integrity-suite|sky-integrity-suite-lite) [ "${1##*/}" = "$id" ] || exit 1 ;;
  esac
  printf '%s\n' "$id"
)

conflicting_installation() (
  case "$1" in
    sky-integrity-suite-lite) other=sky-integrity-suite ;;
    *) other=sky-integrity-suite-lite ;;
  esac
  [ -d "$2/modules/$other" ] || [ -d "$2/modules_update/$other" ]
)
