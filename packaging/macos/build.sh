#!/usr/bin/env bash
# Builds the app for Apple silicon and Intel, and packs it into a disk image.
# It has to run on a Mac. The results are in target/macos.

set -euo pipefail
cd "$(dirname "$0")/../.."

architectures=(aarch64-apple-darwin x86_64-apple-darwin)

version=$(cargo pkgid --package pulsar | sed 's/.*[#@]//')

output=target/macos
app="$output/Pulsar.app"
plist="$app/Contents/Info.plist"

image="$output/Pulsar-$version-macos.dmg"

# The compiler has to know the oldest macOS as well, or the app will not start there.
MACOSX_DEPLOYMENT_TARGET=$(plutil -extract LSMinimumSystemVersion raw packaging/macos/Info.plist)
export MACOSX_DEPLOYMENT_TARGET

rustup target add "${architectures[@]}"

# Messages about a crash name the source file. Without this they would also name this user's folder.
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$(rustc --print sysroot)=rust"

programs=()
for architecture in "${architectures[@]}"; do
    cargo build --release --locked --package pulsar --target "$architecture"
    programs+=("target/$architecture/release/Pulsar")
done

rm -rf "$output"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

lipo -create "${programs[@]}" -output "$app/Contents/MacOS/Pulsar"
cp assets/pulsar.icns "$app/Contents/Resources/Pulsar.icns"
cp packaging/macos/Info.plist "$plist"
plutil -replace CFBundleShortVersionString -string "$version" "$plist"
plutil -replace CFBundleVersion -string "$version" "$plist"

# macOS refuses a downloaded app without a signature. This one names no developer, so the user still
# has to allow the app once.
codesign --force --sign - "$app"
codesign --verify --strict "$app"

# The image shows the app beside the folder it belongs in.
contents=$(mktemp -d)
trap 'rm -rf "$contents"' EXIT
cp -R "$app" "$contents/"
ln -s /Applications "$contents/Applications"
hdiutil create -volname Pulsar -srcfolder "$contents" -format UDZO -ov "$image"

echo "Built $image"
