#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
set -eu

source_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
release_dir="$source_dir/build"
app="$release_dir/Deepdive.app"
profile=${DEEPDIVE_PROFILE:-"$source_dir/config.example.toml"}

mkdir -p "$release_dir"
stage=$(mktemp -d "$release_dir/.build.XXXXXX")
trap 'rm -rf "$stage"' EXIT

target="$release_dir/cargo-target"
MACOSX_DEPLOYMENT_TARGET=14.0 cargo build --locked --release \
    --manifest-path "$source_dir/engine/Cargo.toml" --target-dir "$target" --bin deepdive-engine

contents="$stage/Deepdive.app/Contents"
mkdir -p "$contents/MacOS" "$contents/Helpers" "$contents/Resources/Licenses"

# Keep the existing executable and bundle identifiers for macOS permissions.
xcrun swiftc -swift-version 5 -O -module-name Deepdive \
    -module-cache-path "$release_dir/ModuleCache" \
    -target "$(uname -m)-apple-macosx14.0" \
    "$source_dir/Language.swift" "$source_dir/MacDesktop.swift" \
    "$source_dir/Engine.swift" "$source_dir/Dictation.swift" "$source_dir/App.swift" \
    -o "$contents/MacOS/DaniloEscritorio"
/bin/cp "$source_dir/Info.plist" "$contents/Info.plist"
if [ -n "${DEEPDIVE_VERSION:-}" ]; then
    /usr/bin/plutil -replace CFBundleShortVersionString -string "${DEEPDIVE_VERSION%%-*}" "$contents/Info.plist"
fi
/bin/cp "$profile" "$contents/Resources/config.toml"
if [ -n "${DEEPDIVE_WHISPER_MODEL:-}" ]; then
    printf '%s\n' "$DEEPDIVE_WHISPER_MODEL" > "$contents/Resources/whisper-model-path.txt"
fi
/usr/bin/install -m 755 "$target/release/deepdive-engine" "$contents/Helpers/deepdive-engine"
/bin/cp "$source_dir/LICENSE" "$source_dir/NOTICE" "$contents/Resources/Licenses/"

sh "$source_dir/scripts/voice.sh" "$contents/Resources"
/bin/cp "$source_dir/licenses/"*.txt "$contents/Resources/Licenses/"

iconset="$stage/AppIcon.iconset"
mkdir "$iconset"
for size in 16 32 128 256 512; do
    double=$((size * 2))
    /usr/bin/sips -z "$size" "$size" "$source_dir/Assets/AppIcon.png" \
        --out "$iconset/icon_${size}x${size}.png" >/dev/null
    /usr/bin/sips -z "$double" "$double" "$source_dir/Assets/AppIcon.png" \
        --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
/usr/bin/iconutil --convert icns --output "$contents/Resources/AppIcon.icns" "$iconset"

if [ -n "${DEEPDIVE_SIGN_IDENTITY:-}" ]; then
    /usr/bin/codesign --force --sign "$DEEPDIVE_SIGN_IDENTITY" --timestamp --options runtime "$contents/Helpers/deepdive-engine"
    /usr/bin/codesign --force --sign "$DEEPDIVE_SIGN_IDENTITY" --timestamp --options runtime "$stage/Deepdive.app"
    if [ -n "${DEEPDIVE_NOTARY_PROFILE:-}" ]; then
        /usr/bin/ditto -c -k --keepParent "$stage/Deepdive.app" "$stage/Deepdive.zip"
        xcrun notarytool submit "$stage/Deepdive.zip" --keychain-profile "$DEEPDIVE_NOTARY_PROFILE" --wait
        xcrun stapler staple "$stage/Deepdive.app"
    fi
else
    /usr/bin/codesign --force --sign - "$contents/Helpers/deepdive-engine"
    /usr/bin/codesign --force --sign - "$stage/Deepdive.app"
fi
/usr/bin/codesign --verify --deep --strict "$stage/Deepdive.app"

if [ -d "$app" ]; then
    /bin/mv "$app" "$stage/anterior.app"
fi
if ! /bin/mv "$stage/Deepdive.app" "$app"; then
    if [ -d "$stage/anterior.app" ]; then /bin/mv "$stage/anterior.app" "$app"; fi
    exit 1
fi
printf '%s\n' "$app"
