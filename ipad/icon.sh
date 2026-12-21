#!/bin/bash
# Reuse the W embedded as PNG in the Windows icon.
set -euo pipefail
dir=App/Artwork.xcassets
icon="$dir/AppIcon.appiconset"
mkdir -p "$icon"
printf '%s\n' '{"info":{"author":"xcode","version":1}}' > "$dir/Contents.json"
printf '%s\n' '{"images":[{"filename":"AppIcon.png","idiom":"universal","platform":"ios","size":"1024x1024"}],"info":{"author":"xcode","version":1}}' > "$icon/Contents.json"
tmp=$(mktemp -d)
tail -c +23 ../native/src/app.ico > "$tmp/W.png"
sips -z 1024 1024 "$tmp/W.png" --out "$icon/AppIcon.png"
