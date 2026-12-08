#!/bin/bash
# Build a relocatable tarball: dist/circuitville-<version>-linux-x86_64.tar.gz  (binary + desktop entry + icon + licence)
set -euo pipefail
cd "$(dirname "$0")/.."
ver=$(grep -m1 '^version' crates/circuitville/Cargo.toml | cut -d'"' -f2)
cargo build --release -p circuitville
out=dist/circuitville-$ver
rm -rf "$out" && mkdir -p "$out"
cp target/release/circuitville "$out/"
strip "$out/circuitville" 2>/dev/null || true
./target/release/circuitville --icon "$out/circuitville.png"
cp packaging/circuitville.desktop packaging/circuitville-mime.xml README.md CHANGELOG.md "$out/"
cat > "$out/install.sh" <<'EOS'
#!/bin/bash
# per-user install: ~/.local/bin, applications menu entry and icon
set -e
here="$(cd "$(dirname "$0")" && pwd)"
install -Dm755 "$here/circuitville" ~/.local/bin/circuitville
install -Dm644 "$here/circuitville.png" ~/.local/share/icons/hicolor/128x128/apps/circuitville.png
install -Dm644 "$here/circuitville.desktop" ~/.local/share/applications/circuitville.desktop
# .circuitville files open with Circuitville
install -Dm644 "$here/circuitville-mime.xml" ~/.local/share/mime/packages/circuitville.xml
command -v update-mime-database >/dev/null && update-mime-database ~/.local/share/mime || true
command -v update-desktop-database >/dev/null && update-desktop-database ~/.local/share/applications || true
echo "Installed. Run: circuitville"
EOS
chmod +x "$out/install.sh"
tar -C dist -czf "dist/circuitville-$ver-linux-x86_64.tar.gz" "circuitville-$ver"
ls -la "dist/circuitville-$ver-linux-x86_64.tar.gz"
