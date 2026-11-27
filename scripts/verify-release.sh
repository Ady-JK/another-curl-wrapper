#!/bin/bash
set -euo pipefail
bundle=${1:-dist/ACW.app}
/usr/bin/plutil -lint "$bundle/Contents/Info.plist"
/usr/bin/codesign --verify --strict "$bundle"
info=$("$bundle/Contents/MacOS/acw" --build-info)
[[ "$(printf '%s' "$info" | /usr/bin/plutil -extract development_tools raw -o - -)" == false ]] || { echo 'Refusing a development-tools build.' >&2; exit 1; }
[[ "$(printf '%s' "$info" | /usr/bin/plutil -extract debug raw -o - -)" == false ]] || { echo 'Refusing a debug build.' >&2; exit 1; }
printf '%s\n' "$info"
