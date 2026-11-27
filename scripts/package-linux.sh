#!/usr/bin/env bash
set -euo pipefail
binary=${1:?binary required}
destination=${2:?destination required}
version=${3:?version required}
[[ $(uname -s) == Linux ]] || { echo 'Build the Linux package on Linux.' >&2; exit 1; }
[[ -f "$binary" && ! -e "$destination" ]] || { echo 'Choose an existing binary and a new destination.' >&2; exit 1; }
mkdir -p "$destination/bin" "$destination/share/applications"
install -m 755 "$binary" "$destination/bin/acw"
cat > "$destination/share/applications/acw.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=ACW
Comment=Native HTTP investigation workbench
Exec=acw
Terminal=false
Categories=Development;Network;
DESKTOP
printf 'ACW %s\nPortable Linux build. Add bin to PATH; optional desktop entry is in share/applications.\n' "$version" > "$destination/README.txt"
"$destination/bin/acw" --build-info
