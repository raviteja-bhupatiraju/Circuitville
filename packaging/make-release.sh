#!/bin/bash
# Builds the Windows release (cross-compiled with mingw) and the source archives into dist/.
#   dist/Circuitville-<version>-windows-x64.zip      portable: circuitville.exe + README + CHANGELOG, runs from any folder
#   dist/Circuitville-<version>-Setup.exe            per-user installer (Start menu, .circuitville association, uninstaller)
#   dist/circuitville-rs-<version>-source.zip/.tar.gz
# Needs: rustup target x86_64-pc-windows-gnu, gcc-mingw-w64-x86-64 (linker and windres, for the exe icon and
# manifest); nsis (makensis) for the installer, which is skipped when makensis is missing.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/circuitville/Cargo.toml | head -1)
target_dir=${WIN_TARGET:-$root/../circuitville-win-target}
dist="$root/dist"
mkdir -p "$dist"

CARGO_TARGET_DIR="$target_dir" cargo build --release --target x86_64-pc-windows-gnu -p circuitville
exe="$target_dir/x86_64-pc-windows-gnu/release/circuitville.exe"
ico=$(ls -t "$target_dir"/x86_64-pc-windows-gnu/release/build/circuitville-*/out/circuitville.ico 2>/dev/null | head -1)

stage=$(mktemp -d)
cp "$exe" "$stage/circuitville.exe"
x86_64-w64-mingw32-strip --strip-debug "$stage/circuitville.exe" 2>/dev/null || true
# text files with Windows line ends, so Notepad shows them properly
sed 's/$/\r/' README.md > "$stage/README.txt"
sed 's/$/\r/' CHANGELOG.md > "$stage/CHANGELOG.txt"

rm -f "$dist"/Circuitville-*-windows-x64.zip "$dist"/Circuitville-*-Setup.exe "$dist"/circuitville-rs-*-source.*
python3 - "$stage" "$dist/Circuitville-$version-windows-x64.zip" <<'PY'
import sys, zipfile, os
stage, out = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for n in ('circuitville.exe', 'README.txt', 'CHANGELOG.txt'):
        z.write(os.path.join(stage, n), 'Circuitville/' + n)
PY

if command -v makensis >/dev/null && [ -n "$ico" ]; then
  makensis -V2 -DVERSION="$version" -DEXE="$stage/circuitville.exe" -DICON="$ico" -DREADME="$stage/README.txt" \
    -DCHANGELOG="$stage/CHANGELOG.txt" -DOUT="$dist/Circuitville-$version-Setup.exe" packaging/windows/circuitville.nsi
else
  echo "makensis (or the icon) not found: skipping the installer" >&2
fi

# source archives (no build output, no release files)
parent=$(dirname "$root"); name=$(basename "$root")
tar -C "$parent" --exclude="$name/target" --exclude="$name/dist" --exclude="$name/.git" -czf "$dist/circuitville-rs-$version-source.tar.gz" "$name"
(cd "$parent" && python3 - "$name" "$dist/circuitville-rs-$version-source.zip" <<'PY'
import sys, os, zipfile
name, out = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED) as z:
    for r, d, f in os.walk(name):
        d[:] = [x for x in d if x not in ('target', 'dist', '.git')]
        for n in f:
            z.write(os.path.join(r, n))
PY
)
rm -rf "$stage"
ls -la "$dist"
