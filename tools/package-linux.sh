#!/bin/bash
# Offline packaging. Use a Linux filesystem to preserve ownership and mode bits.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
version=$(python3 -c 'import json;print(json.load(open("src-tauri/tauri.conf.json"))["version"])')
target=${CARGO_TARGET_DIR:-$root/src-tauri/target}
exe=$target/release/pointcat
if [[ ${1:-} != --skip-build ]];then cargo build --manifest-path src-tauri/Cargo.toml --offline --locked --release;fi
test -x "$exe"
base="PointCat-$version"
mkdir -p dist
out=$(mktemp -d)
deb="$out/package"
install -Dm755 "$exe" "$deb/usr/bin/pointcat"
install -Dm644 src-tauri/icons/icon.png "$deb/usr/share/icons/hicolor/256x256/apps/pointcat.png"
install -Dm644 USER_GUIDE.md "$deb/usr/share/doc/pointcat/README.md"
cp -R screenshots "$deb/usr/share/doc/pointcat/"
install -d "$deb/usr/share/applications" "$deb/usr/share/pointcat" "$deb/DEBIAN"
cp -R linux/* "$deb/usr/share/pointcat/"
chmod +x "$deb/usr/share/pointcat/install-integration.sh"
glib-compile-schemas --dry-run --strict "$deb/usr/share/pointcat/gnome/schemas"
cat > "$deb/usr/share/applications/pointcat.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=PointCat
Comment=An animated cat following your pointer
Exec=pointcat
Icon=pointcat
Terminal=false
Categories=Utility;Accessibility;
StartupNotify=false
EOF
desktop-file-validate "$deb/usr/share/applications/pointcat.desktop"
cat > "$deb/DEBIAN/control" <<EOF
Package: pointcat
Version: $version
Architecture: amd64
Maintainer: R4V3N <pointcat@localhost>
Section: utils
Priority: optional
Depends: libc6 (>= 2.39), libgtk-3-0t64, libwebkit2gtk-4.1-0, libayatana-appindicator3-1, libx11-6, libxfixes3, libxi6, libatspi2.0-0t64, libxdo3, libdbus-1-3, pulseaudio-utils, xdg-utils
Recommends: xwayland
Description: Local animated cat cursor and desktop companion
 PointCat follows the mouse and reacts to movement and clicks.
 Wayland tracking needs the included optional GNOME or KWin integration.
EOF
dpkg-deb --root-owner-group --build "$deb" "dist/$base-linux-amd64.deb"
(cd "$deb/usr/share/pointcat/gnome" && zip -q -r "$root/dist/$base-gnome.zip" .)
(cd "$deb/usr/share/pointcat/kwin" && zip -q -r "$root/dist/$base-kwin.kwinscript" .)
runtime=${APPIMAGE_RUNTIME:-$root/src-tauri/target/linux-tools/runtime-x86_64}
if [[ ! -f $runtime ]]; then echo "Set APPIMAGE_RUNTIME to a verified AppImage type 2 x86-64 runtime to build the portable image."; exit 0; fi
dir="$out/PointCat.AppDir"
mkdir -p "$dir"
cp -R "$deb/usr" "$dir/"
cp "$dir/usr/share/applications/pointcat.desktop" "$dir/"
cp src-tauri/icons/icon.png "$dir/pointcat.png"
ln -s pointcat.png "$dir/.DirIcon"
cat >"$dir/AppRun" <<'EOF'
#!/bin/sh
set -eu
dir=$(cd "$(dirname "$0")" && pwd)
exec "$dir/usr/bin/pointcat" "$@"
EOF
chmod +x "$dir/AppRun"
mksquashfs "$dir" "$out/root.sqfs" -comp gzip -noappend -all-root -quiet -no-progress
cat "$runtime" "$out/root.sqfs" >"dist/$base-linux-x86_64.AppImage"
chmod +x "dist/$base-linux-x86_64.AppImage"
