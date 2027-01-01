#!/bin/bash
# Build locally on macOS with Xcode Command Line Tools and Rust installed.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
export MACOSX_DEPLOYMENT_TARGET=12.0
[[ $(uname -s) == Darwin ]] || { echo 'Run on a Mac.'; exit 1; }
xcrun --find clang >/dev/null
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' src-tauri/Cargo.toml|head -1)
stage=$(mktemp -d)
app="$stage/PointCat.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" dist
targets=(aarch64-apple-darwin x86_64-apple-darwin)
if [[ ${1:-} == --native ]];then
    targets=("$(rustc -vV|sed -n 's/^host: //p')")
fi
executables=()
for target in "${targets[@]}";do
    rustup target list --installed | grep -qx "$target" || rustup target add "$target"
    cargo build --release --locked --manifest-path src-tauri/Cargo.toml --target "$target"
    executables+=("${CARGO_TARGET_DIR:-src-tauri/target}/$target/release/pointcat")
done
xcrun lipo -create "${executables[@]}" -output "$app/Contents/MacOS/pointcat"
cp src-tauri/icons/icon.icns "$app/Contents/Resources/PointCat.icns"
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleName</key><string>PointCat</string>
<key>CFBundleDisplayName</key><string>PointCat</string>
<key>CFBundleIdentifier</key><string>local.pointcat.desktop</string>
<key>CFBundleExecutable</key><string>pointcat</string>
<key>CFBundleIconFile</key><string>PointCat.icns</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
EOF
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ln -s /Applications "$stage/Applications"
cp USER_GUIDE.md "$stage/README.md"
cp -R screenshots "$stage/"
hdiutil create -ov -format UDZO -volname PointCat -srcfolder "$stage" "dist/PointCat-$version-macOS.dmg"
hdiutil verify "dist/PointCat-$version-macOS.dmg"
echo "Created dist/PointCat-$version-macOS.dmg"
