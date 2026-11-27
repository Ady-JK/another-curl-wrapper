#!/bin/bash
# Package an already compiled native binary. No downloads or signing credentials.
set -euo pipefail
if [[ $# -ne 3 ]]; then
    echo 'Usage: package-macos.sh <native-binary> <output.app> <version>' >&2
    exit 2
fi
binary=$1
output=$2
version=$3
bundle_id=dev.acw.desktop
marker='ACW generated native bundle v1'
fail() { echo "$1" >&2; exit 1; }
[[ "$(uname -s)" == Darwin ]] || fail 'Native packaging requires macOS.'
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail 'Use a three-part numeric version.'
[[ "$output" == *.app && "$output" != .app && "$output" != /.app ]] || fail 'Output must be a named .app directory.'
[[ -f "$binary" && -x "$binary" ]] || fail 'Build the native executable first.'
description=$(/usr/bin/file -b "$binary")
[[ "$description" == *Mach-O* && "$description" == *executable* ]] || fail 'Input must be a native Mach-O executable.'
# Refuse dynamic dependencies that the resulting standalone bundle would not contain.
while IFS= read -r dependency; do
    case "$dependency" in
        /System/Library/*|/usr/lib/*|'') ;;
        *) fail 'Binary has a non-system dynamic dependency; bundle it explicitly before packaging.' ;;
    esac
done < <(/usr/bin/otool -L "$binary" | /usr/bin/awk 'NR>1 {print $1}')
minimum=$(/usr/bin/xcrun vtool -show-build "$binary" | /usr/bin/awk '/minos/ {print $2; exit}')
[[ "$minimum" =~ ^[0-9]+\.[0-9]+(\.[0-9]+)?$ ]] || fail 'Could not read the deployment target from the executable.'
if [[ -e "$output" || -L "$output" ]]; then
    [[ -d "$output" && ! -L "$output" ]] || fail 'Output already exists and is not an ACW build directory.'
    [[ -f "$output/Contents/Resources/acw-build.txt" && ! -L "$output/Contents/Resources/acw-build.txt" ]] || fail 'Refusing to replace an unrelated app directory.'
    [[ "$(cat "$output/Contents/Resources/acw-build.txt")" == "$marker" ]] || fail 'Refusing to replace an unrelated app directory.'
    existing_id=$(/usr/bin/plutil -extract CFBundleIdentifier raw -o - "$output/Contents/Info.plist" 2>/dev/null) || fail 'Existing bundle metadata is invalid.'
    [[ "$existing_id" == "$bundle_id" ]] || fail 'Existing bundle belongs to another application.'
fi
parent=$(dirname "$output")
mkdir -p "$parent"
stage=$(mktemp -d "$parent/.acw-stage.XXXXXX")
previous=''
cleanup() {
    rm -rf "$stage"
    if [[ -n "$previous" && -d "$previous/ACW.app" && ! -e "$output" ]]; then
        mv "$previous/ACW.app" "$output"
    fi
    if [[ -n "$previous" && -d "$previous" ]]; then rmdir "$previous" 2>/dev/null || true; fi
}
trap cleanup EXIT
bundle="$stage/ACW.app"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp "$binary" "$bundle/Contents/MacOS/acw"
chmod 755 "$bundle/Contents/MacOS/acw"
cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>ACW</string>
<key>CFBundleDisplayName</key><string>ACW</string>
<key>CFBundleIdentifier</key><string>$bundle_id</string>
<key>CFBundleExecutable</key><string>acw</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
<key>LSMinimumSystemVersion</key><string>$minimum</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSSupportsAutomaticGraphicsSwitching</key><true/>
<key>NSPrincipalClass</key><string>NSApplication</string>
<key>NSLocalNetworkUsageDescription</key><string>ACW connects to the HTTP services you request, including local development servers.</string>
</dict></plist>
PLIST
printf 'APPL????' > "$bundle/Contents/PkgInfo"
printf '%s\n' "$marker" > "$bundle/Contents/Resources/acw-build.txt"
/usr/bin/plutil -lint "$bundle/Contents/Info.plist" >/dev/null
/usr/bin/codesign --force --sign - --timestamp=none "$bundle"
/usr/bin/codesign --verify --strict "$bundle"
if [[ -e "$output" ]]; then
    previous=$(mktemp -d "$parent/.acw-previous.XXXXXX")
    mv "$output" "$previous/ACW.app"
fi
mv "$bundle" "$output"
if [[ -n "$previous" ]]; then rm -rf "$previous"; previous=''; fi
printf 'Built %s (%s)\n' "$output" "$version"
