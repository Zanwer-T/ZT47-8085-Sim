#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Native macOS App Bundle (.app), Graphical Setup Wizard (.pkg), and Disk Image (.dmg) Builder
# Supports both Apple Silicon (arm64 /opt/homebrew) and Intel (x86_64 /usr/local).
set -euo pipefail

if [ "$(uname -s)" != "Darwin" ]; then
  echo "Error: macOS Mach-O binaries, .app bundles, .pkg wizards, and .dmg images must be built on macOS." >&2
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
DIST_DIR="$REPO_ROOT/dist"
WORK_DIR="$REPO_ROOT/build/macos-pkg-work"
APP_TITLE="ZT47-8085-Sim"
APP_VER="1.4.1"
ARCH="$(uname -m)"

INSTALL_DEPS=0
for arg in "$@"; do
  case "$arg" in
    --install-deps) INSTALL_DEPS=1 ;;
  esac
done

if [ "$INSTALL_DEPS" -eq 1 ]; then
  if ! command -v brew >/dev/null 2>&1; then
    echo "Error: Homebrew is required to install GTK3 build dependencies on macOS (https://brew.sh)." >&2
    exit 1
  fi
  brew install meson ninja pkg-config gettext gtk+3 gtksourceview3 librsvg adwaita-icon-theme dylibbundler
fi

BREW_PREFIX="$(brew --prefix 2>/dev/null || echo /opt/homebrew)"
export PATH="$BREW_PREFIX/bin:$BREW_PREFIX/opt/gettext/bin:$PATH"
export PKG_CONFIG_PATH="$BREW_PREFIX/lib/pkgconfig:$BREW_PREFIX/share/pkgconfig:${PKG_CONFIG_PATH:-}"

rm -rf "$WORK_DIR"
mkdir -p "$WORK_DIR" "$DIST_DIR"

APP_BUNDLE="$WORK_DIR/${APP_TITLE}.app"
CONTENTS="$APP_BUNDLE/Contents"
MACOS_BIN="$CONTENTS/MacOS"
RES_DIR="$CONTENTS/Resources"
LIBS_DIR="$CONTENTS/libs"

echo "==> 1. Compiling ${APP_TITLE}.app ($ARCH)..."
BUILD_DIR="$WORK_DIR/meson-build"
meson setup "$BUILD_DIR" "$REPO_ROOT" \
  --prefix="$RES_DIR" \
  --bindir="$MACOS_BIN" \
  --datadir="$RES_DIR/share" \
  --localedir="$RES_DIR/share/locale" \
  --buildtype=release
ninja -C "$BUILD_DIR"
ninja -C "$BUILD_DIR" install

# Populate macOS bundle metadata, launcher, and Retina .icns icon
sed -e "s|@PACKAGE@|gnusim8085|g" \
    -e "s|@VERSION@|$APP_VER|g" \
    -e "s|@COPYRIGHT_STRING@|Copyright (C) 2003-2026 GNUSim8085 \&amp; ZT47 Contributors (GPL-2.0+)|g" \
    "$REPO_ROOT/macos/Info.plist.in" > "$CONTENTS/Info.plist"

cp -f "$REPO_ROOT/macos/gnusim8085.sh" "$MACOS_BIN/gnusim8085.sh"
chmod 0755 "$MACOS_BIN/gnusim8085.sh" "$MACOS_BIN/gnusim8085"
cp -f "$REPO_ROOT/pixmaps/gnusim8085.icns" "$RES_DIR/gnusim8085.icns"

# Copy GSettings schemas, GtkSourceView base definitions, and Adwaita icons into standalone bundle
mkdir -p "$RES_DIR/share/glib-2.0/schemas" "$LIBS_DIR"
if [ -d "$BREW_PREFIX/share/glib-2.0/schemas" ]; then
  cp -f "$BREW_PREFIX/share/glib-2.0/schemas/"*.xml "$RES_DIR/share/glib-2.0/schemas/" 2>/dev/null || true
  glib-compile-schemas "$RES_DIR/share/glib-2.0/schemas" || true
fi
if [ -d "$BREW_PREFIX/share/gtksourceview-3.0" ]; then
  cp -R "$BREW_PREFIX/share/gtksourceview-3.0" "$RES_DIR/share/" || true
fi
if [ -d "$BREW_PREFIX/share/icons/Adwaita" ]; then
  mkdir -p "$RES_DIR/share/icons"
  cp -R "$BREW_PREFIX/share/icons/Adwaita" "$RES_DIR/share/icons/" || true
fi

# Bundle Homebrew dynamic libraries so end-users do not need Homebrew installed
if command -v dylibbundler >/dev/null 2>&1; then
  echo "==> 2. Bundling GTK3 & GtkSourceView3 dylibs into ${APP_TITLE}.app..."
  dylibbundler -od -b \
    -x "$MACOS_BIN/gnusim8085" \
    -d "$LIBS_DIR" \
    -p "@executable_path/../libs/" >/dev/null
fi

PIXBUF_LOADER_DIR="$(pkg-config --variable=gdk_pixbuf_moduledir gdk-pixbuf-2.0 2>/dev/null || true)"
if [ -n "$PIXBUF_LOADER_DIR" ] && [ -d "$PIXBUF_LOADER_DIR" ]; then
  mkdir -p "$LIBS_DIR/gdk-pixbuf-2.0/loaders"
  cp -f "$PIXBUF_LOADER_DIR/"*.so "$LIBS_DIR/gdk-pixbuf-2.0/loaders/" 2>/dev/null || true
  if command -v gdk-pixbuf-query-loaders >/dev/null 2>&1; then
    GDK_PIXBUF_MODULEDIR="$LIBS_DIR/gdk-pixbuf-2.0/loaders" \
      gdk-pixbuf-query-loaders > "$LIBS_DIR/gdk-pixbuf-2.0/loaders.cache" || true
  fi
fi

# Ad-hoc codesign so Apple Silicon macOS Gatekeeper executes the bundle cleanly
codesign --force --deep --sign - "$APP_BUNDLE"

# ---------------------------------------------------------------------------
# 3. Build Native macOS Graphical Setup Wizard (.pkg)
# ---------------------------------------------------------------------------
echo "==> 3. Building macOS Graphical Setup Wizard (.pkg)..."
PKG_RES="$WORK_DIR/pkg-resources"
PKG_ROOT="$WORK_DIR/pkg-root/Applications"
mkdir -p "$PKG_RES" "$PKG_ROOT"
cp -R "$APP_BUNDLE" "$PKG_ROOT/"

cat > "$PKG_RES/welcome.html" <<'EOF'
<!DOCTYPE html>
<html><body style="font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;color:#1b2226;">
<h2 style="color:#145a35;">Welcome to ZT47-8085-Sim (v1.4.1)</h2>
<p>This wizard installs <strong>ZT47-8085-Sim.app</strong> — a modern Intel 8085 Microprocessor Simulator, Macro Assembler, and Live Debugger — into your Applications folder.</p>
<ul>
  <li>17 built-in themes including <strong>ZT47 Emerald</strong>, <strong>Pitch-Black High Contrast</strong>, Dark &amp; Light with dark-green highlights</li>
  <li>Theme-synced macOS top titlebar &amp; crisp Retina graphics</li>
  <li>Live register/flag watch cards, 64 KB bulk memory writer &amp; watchpoints</li>
  <li>Interactive offline HTML User Guide, Tips, Tricks &amp; Options Tour (press <strong>F1</strong>)</li>
</ul>
</body></html>
EOF

cat > "$PKG_RES/conclusion.html" <<'EOF'
<!DOCTYPE html>
<html><body style="font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;color:#1b2226;">
<h2 style="color:#145a35;">ZT47-8085-Sim is Ready!</h2>
<p>Launch <strong>ZT47-8085-Sim</strong> anytime from <strong>Applications</strong> or Spotlight, and press <strong>F1</strong> inside the workbench to open the interactive HTML User Guide &amp; Options Tour.</p>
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
# 4. Build Drag-and-Drop macOS Disk Image (.dmg)
# ---------------------------------------------------------------------------
echo "==> 4. Building macOS Disk Image (.dmg)..."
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
echo "==> macOS Packaging Complete! Output in: $DIST_DIR"
