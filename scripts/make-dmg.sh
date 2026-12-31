#!/bin/sh
# Puts the built app into a disk image, next to a link to Applications.
# Usage: scripts/make-dmg.sh <Ares AI.app> <image.dmg>
set -eu
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
ditto "$1" "$dir/Ares AI.app"
ln -s /Applications "$dir/Applications"
hdiutil create -quiet -ov -volname "Ares AI" -srcfolder "$dir" -fs HFS+ -format UDZO "$2"
hdiutil verify -quiet "$2"
