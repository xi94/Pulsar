#!/usr/bin/env bash
# Builds the version for this computer, and puts what belongs on GitHub into release/<version>.
# On a Mac that is the disk image, on Windows the signed program and its update.json.

set -euo pipefail
cd "$(dirname "$0")"

case "$(uname -s)" in
    Darwin) ;;
    MINGW* | MSYS* | CYGWIN*)
        exec powershell -NoProfile -ExecutionPolicy Bypass -File packaging/windows/release.ps1
        ;;
    *)
        echo "Pulsar can only be built on Windows and macOS." >&2
        exit 1
        ;;
esac

# Cargo.lock repeats the version, and the build refuses to start while the two differ.
cargo update --quiet --workspace

version=$(cargo pkgid --package pulsar | sed 's/.*[#@]//')
folder="release/$version"

bash packaging/macos/build.sh

mkdir -p "$folder"
cp "target/macos/Pulsar-$version-macos.dmg" "$folder/"

echo
echo "Done. Upload the disk image from $folder to the GitHub release with the tag v$version:"
echo "https://github.com/xi94/Pulsar/releases"
