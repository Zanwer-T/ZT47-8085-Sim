#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# 100% Pure-Rust Native macOS App Bundle (.app), Graphical Setup Wizard (.pkg), and Disk Image (.dmg) Builder
# Zero Homebrew GTK3, Zero GtkSourceView, Zero dylibbundler bloat!
set -euo pipefail

if [ "$(uname -s)" != "Darwin" ]; then
  echo "Error: macOS Mach-O binaries, .app bundles, .pkg wizards, and .dmg images must be built on macOS." >&2
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
DIST_DIR="$REPO_ROOT/dist"
WORK_DIR="$REPO_ROOT/target/macos-pkg-work"
APP_TITLE="ZT47-8085-Sim"
APP_VER="1.5.0"
ARCH="$(uname -m)"

if ! command -v cargo >/dev/null 2>&1; then
  echo "Error: Rust 'cargo' toolchain not found. Install from https://rustup.rs first." >&2
  exit 1
fi

rm -rf "$WORK_DIR"
mkdir -p "$WORK_DIR" "$DIST_DIR"

echo "==> 1. Compiling 100% Pure-Rust ${APP_TITLE} ($ARCH, zero GTK/Homebrew dependencies)..."
(
  cd "$REPO_ROOT"
  unset ZT47_PAYLOAD_TGZ
  cargo build --release -p zt47-app --bin ZT47-Simulator
  cargo build --release -p zt47-installer --bin Uninstall-ZT47
)

APP_BUNDLE="$WORK_DIR/${APP_TITLE}.app"
CONTENTS="$APP_BUNDLE/Contents"
MACOS_BIN="$CONTENTS/MacOS"
RES_DIR="$CONTENTS/Resources"

mkdir -p \
  "$MACOS_BIN" \
  "$RES_DIR/share/doc/gnusim8085/help" \
  "$RES_DIR/share/doc/gnusim8085/examples" \
  "$RES_DIR/share/doc/gnusim8085/pixmaps"

cp -f "$REPO_ROOT/target/release/ZT47-Simulator" "$MACOS_BIN/ZT47-Simulator"
cp -f "$REPO_ROOT/target/release/Uninstall-ZT47" "$MACOS_BIN/Uninstall-ZT47"
chmod 0755 "$MACOS_BIN/ZT47-Simulator" "$MACOS_BIN/Uninstall-ZT47"

cp -f "$REPO_ROOT/pixmaps/gnusim8085.icns" "$RES_DIR/gnusim8085.icns"
cp -f "$REPO_ROOT/COPYING" "$RES_DIR/share/doc/gnusim8085/COPYING"
cp -f "$REPO_ROOT/doc/help/userguide.htm" "$RES_DIR/share/doc/gnusim8085/help/userguide.htm"
cp -f "$REPO_ROOT/doc/examples/"*.asm "$RES_DIR/share/doc/gnusim8085/examples/"
cp -f "$REPO_ROOT/pixmaps/gnusim8085.svg" "$RES_DIR/share/doc/gnusim8085/pixmaps/gnusim8085.svg"
cp -f "$REPO_ROOT/pixmaps/gnusim8085.png" "$RES_DIR/share/doc/gnusim8085/pixmaps/gnusim8085.png"

cat > "$CONTENTS/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>ZT47-8085-Sim</string>
    <key>CFBundleExecutable</key>
    <string>ZT47-Simulator</string>
    <key>CFBundleIconFile</key>
    <string>gnusim8085.icns</string>
    <key>CFBundleIdentifier</key>
    <string>org.zt47.ZT47-8085-Sim</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>ZT47-8085-Sim</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${APP_VER}</string>
    <key>CFBundleVersion</key>
    <string>${APP_VER}</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSHumanReadableCopyright</key>
    <string>Copyright (C) 2003-2026 Zanwer-T &amp; GNUSim8085 Contributors (GPL-2.0+)</string>
</dict>
</plist>
EOF

# Ad-hoc codesign so Apple Silicon macOS Gatekeeper executes the pure-Rust Mach-O bundle cleanly
codesign --force --deep --sign - "$APP_BUNDLE"

# ---------------------------------------------------------------------------
# 2. Build Native macOS Graphical Setup Wizard (.pkg)
# ---------------------------------------------------------------------------
echo "==> 2. Building macOS Graphical Setup Wizard (.pkg)..."
PKG_RES="$WORK_DIR/pkg-resources"
PKG_ROOT="$WORK_DIR/pkg-root/Applications"
mkdir -p "$PKG_RES" "$PKG_ROOT"
cp -R "$APP_BUNDLE" "$PKG_ROOT/"

cat > "$PKG_RES/welcome.html" <<'EOF'
<!DOCTYPE html>
<html><body style="font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;color:#1b2226;">
<h2 style="color:#145a35;">Welcome to ZT47-8085-Sim (v1.5.0 Pure Rust)</h2>
<p>This wizard installs <strong>ZT47-8085-Sim.app</strong> — a 100% pure-Rust Intel 8085 Microprocessor Simulator, Two-Pass Macro Assembler, and Live Bus Debugger — into your Applications folder.</p>
</body></html>
EOF

cat > "$PKG_RES/conclusion.html" <<'EOF'
<!DOCTYPE html>
<html><body style="font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;color:#1b2226;">
<h2 style="color:#145a35;">ZT47-8085-Sim is Ready!</h2>
<p>Launch <strong>ZT47-8085-Sim</strong> anytime from <strong>Applications</strong> or Spotlight, and press <strong>F1</strong> inside the workbench to open the HTML User Guide &amp; Full Options Tour.</p>
</body></html>
EOF

cp -f "$REPO_ROOT/COPYING" "$PKG_RES/LICENSE.txt"
cp -f "$REPO_ROOT/pixmaps/gnusim8085.png" "$PKG_RES/background.png"

COMP_PKG="$WORK_DIR/component.pkg"
pkgbuild \
  --root "$WORK_DIR/pkg-root" \
  --identifier "org.zt47.ZT47-8085-Sim.pkg" \
  --version "$APP_VER" \
  --install-location "/" \
  "$COMP_PKG"

DIST_XML="$WORK_DIR/distribution.xml"
cat > "$DIST_XML" <<EOF
<?xml version="1.0" encoding="utf-8"?>
<installer-gui-script minSpecVersion="2">
    <title>ZT47-8085-Sim $APP_VER</title>
    <welcome file="welcome.html" mime-type="text/html"/>
    <license file="LICENSE.txt" mime-type="text/plain"/>
    <conclusion file="conclusion.html" mime-type="text/html"/>
    <background file="background.png" alignment="bottomleft" scaling="none"/>
    <options customize="never" require-scripts="false" hostArchitectures="x86_64,arm64"/>
    <domains enable_anywhere="false" enable_currentUserHome="true" enable_localSystem="true"/>
    <choices-outline>
        <line choice="default"><line choice="org.zt47.ZT47-8085-Sim"/></line>
    </choices-outline>
    <choice id="default"/>
    <choice id="org.zt47.ZT47-8085-Sim" visible="false">
        <pkg-ref id="org.zt47.ZT47-8085-Sim.pkg"/>
    </choice>
    <pkg-ref id="org.zt47.ZT47-8085-Sim.pkg" version="$APP_VER" onConclusion="none">component.pkg</pkg-ref>
</installer-gui-script>
EOF

PKG_OUT="$DIST_DIR/${APP_TITLE}-${APP_VER}-macOS-${ARCH}.pkg"
productbuild \
  --distribution "$DIST_XML" \
  --resources "$PKG_RES" \
  --package-path "$WORK_DIR" \
  "$PKG_OUT"
echo "    Created macOS Wizard Installer (.pkg): $PKG_OUT"

# ---------------------------------------------------------------------------
# 3. Build Drag-and-Drop macOS Disk Image (.dmg)
# ---------------------------------------------------------------------------
echo "==> 3. Building macOS Disk Image (.dmg)..."
DMG_STAGE="$WORK_DIR/dmg-stage"
mkdir -p "$DMG_STAGE"
cp -R "$APP_BUNDLE" "$DMG_STAGE/"
ln -s /Applications "$DMG_STAGE/Applications"
cp -f "$REPO_ROOT/pixmaps/gnusim8085.icns" "$DMG_STAGE/.VolumeIcon.icns"

DMG_OUT="$DIST_DIR/${APP_TITLE}-${APP_VER}-macOS-${ARCH}.dmg"
rm -f "$DMG_OUT"
hdiutil create -volname "$APP_TITLE" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DMG_OUT" >/dev/null
echo "    Created macOS Disk Image (.dmg): $DMG_OUT"

rm -rf "$WORK_DIR"
echo "==> Pure-Rust macOS Packaging Complete! Output in: $DIST_DIR"
