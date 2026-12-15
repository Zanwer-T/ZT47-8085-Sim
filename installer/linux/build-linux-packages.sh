#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# 100% Pure-Rust Native Linux Package Builder (.deb, .rpm & standalone GUI Setup Wizard)
# Zero GTK3, GLib, GtkSourceView, Cairo, Pango, or Python/Tkinter dependencies!
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
DIST_DIR="$REPO_ROOT/dist"
WORK_DIR="$REPO_ROOT/target/linux-pkg-work"
APP_NAME="zt47-8085-sim"
APP_VER="1.5.0"
APP_REL="1"

INSTALL_DEPS=0
for arg in "$@"; do
  case "$arg" in
    --install-deps) INSTALL_DEPS=1 ;;
  esac
done

if [ "$INSTALL_DEPS" -eq 1 ]; then
  if command -v apt-get >/dev/null 2>&1; then
    sudo apt-get update
    sudo apt-get install -y build-essential pkg-config dpkg-dev rpm
  elif command -v dnf >/dev/null 2>&1; then
    sudo dnf install -y gcc make pkgconf-pkg-config rpm-build dpkg
  fi
fi

if ! command -v cargo >/dev/null 2>&1; then
  echo "Error: Rust 'cargo' toolchain not found. Install from https://rustup.rs first." >&2
  exit 1
fi

rm -rf "$WORK_DIR"
mkdir -p "$WORK_DIR" "$DIST_DIR"

echo "==> 1. Compiling 100% Pure-Rust ZT47-Simulator & Uninstaller (--release, zero GTK)..."
(
  cd "$REPO_ROOT"
  unset ZT47_PAYLOAD_TGZ
  cargo build --release -p zt47-app --bin ZT47-Simulator
  cargo build --release -p zt47-installer --bin Uninstall-ZT47
)

STAGE_DIR="$WORK_DIR/stage"
USR_DIR="$STAGE_DIR/usr"
mkdir -p \
  "$USR_DIR/bin" \
  "$USR_DIR/share/applications" \
  "$USR_DIR/share/doc/gnusim8085/help" \
  "$USR_DIR/share/doc/gnusim8085/examples" \
  "$USR_DIR/share/doc/gnusim8085/pixmaps" \
  "$USR_DIR/share/icons/hicolor/scalable/apps" \
  "$USR_DIR/share/icons/hicolor/256x256/apps"

cp -f "$REPO_ROOT/target/release/ZT47-Simulator" "$USR_DIR/bin/ZT47-Simulator"
chmod 0755 "$USR_DIR/bin/ZT47-Simulator"
ln -sf ZT47-Simulator "$USR_DIR/bin/zt47-8085-sim"
ln -sf ZT47-Simulator "$USR_DIR/bin/gnusim8085"

cp -f "$REPO_ROOT/COPYING" "$USR_DIR/share/doc/gnusim8085/COPYING"
cp -f "$REPO_ROOT/doc/help/userguide.htm" "$USR_DIR/share/doc/gnusim8085/help/userguide.htm"
cp -f "$REPO_ROOT/doc/examples/"*.asm "$USR_DIR/share/doc/gnusim8085/examples/"
cp -f "$REPO_ROOT/pixmaps/gnusim8085.svg" "$USR_DIR/share/doc/gnusim8085/pixmaps/gnusim8085.svg"
cp -f "$REPO_ROOT/pixmaps/gnusim8085.png" "$USR_DIR/share/doc/gnusim8085/pixmaps/gnusim8085.png"
cp -f "$REPO_ROOT/pixmaps/gnusim8085.svg" "$USR_DIR/share/icons/hicolor/scalable/apps/gnusim8085.svg"
cp -f "$REPO_ROOT/pixmaps/gnusim8085.png" "$USR_DIR/share/icons/hicolor/256x256/apps/gnusim8085.png"

for sz in 16 32 48 64 128; do
  ICON_DIR="$USR_DIR/share/icons/hicolor/${sz}x${sz}/apps"
  mkdir -p "$ICON_DIR"
  cp -f "$REPO_ROOT/pixmaps/gnusim8085.png" "$ICON_DIR/gnusim8085.png"
done

cat > "$USR_DIR/share/applications/zt47-8085-sim.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=ZT47-8085-Sim
GenericName=Intel 8085 Microprocessor Simulator
Comment=100% Pure-Rust Intel 8085 Microprocessor Simulator, Macro Assembler & Bus Debugger
Exec=zt47-8085-sim %F
Icon=gnusim8085
Terminal=false
Categories=Development;IDE;Education;Electronics;
MimeType=text/x-asm;
StartupWMClass=zt47-8085-sim
EOF

# Build pure-Rust standalone graphical Linux Setup Wizard embedding compressed payload.tar.gz
PAYLOAD_ROOT="$WORK_DIR/payload-root"
cp -a "$USR_DIR" "$PAYLOAD_ROOT"
cp -f "$REPO_ROOT/target/release/Uninstall-ZT47" "$PAYLOAD_ROOT/bin/zt47-8085-sim-uninstall"
chmod 0755 "$PAYLOAD_ROOT/bin/zt47-8085-sim-uninstall"
PAYLOAD_TGZ="$WORK_DIR/payload.tar.gz"
tar -czf "$PAYLOAD_TGZ" -C "$PAYLOAD_ROOT" .

(
  cd "$REPO_ROOT"
  ZT47_PAYLOAD_TGZ="$PAYLOAD_TGZ" cargo build --release -p zt47-installer --bin ZT47-8085-Sim-Installer
)
cp -f "$REPO_ROOT/target/release/ZT47-8085-Sim-Installer" "$DIST_DIR/ZT47-8085-Sim-Linux-Installer"
chmod 0755 "$DIST_DIR/ZT47-8085-Sim-Linux-Installer"

UNAME_M="$(uname -m)"
case "$UNAME_M" in
  x86_64|amd64) DEB_ARCH="amd64"; RPM_ARCH="x86_64" ;;
  aarch64|arm64) DEB_ARCH="arm64"; RPM_ARCH="aarch64" ;;
  *) DEB_ARCH="$UNAME_M"; RPM_ARCH="$UNAME_M" ;;
esac

# ---------------------------------------------------------------------------
# 2. Build Debian / Ubuntu .deb Package (ZERO GTK dependencies!)
# ---------------------------------------------------------------------------
if command -v dpkg-deb >/dev/null 2>&1; then
  echo "==> 2. Building zero-GTK Debian/Ubuntu .deb package ($DEB_ARCH)..."
  DEB_ROOT="$WORK_DIR/deb-root"
  cp -a "$STAGE_DIR" "$DEB_ROOT"
  mkdir -p "$DEB_ROOT/DEBIAN"

  INSTALLED_KB="$(du -sk "$DEB_ROOT/usr" | awk '{print $1}')"
  cat > "$DEB_ROOT/DEBIAN/control" <<EOF
Package: $APP_NAME
Version: ${APP_VER}-${APP_REL}
Section: electronics
Priority: optional
Architecture: $DEB_ARCH
Installed-Size: $INSTALLED_KB
Depends: libc6, libgl1 | libegl1
Replaces: gnusim8085
Conflicts: gnusim8085
Maintainer: Zanwer-T & GNUSim8085 Contributors <noreply@gnusim8085.org>
Homepage: https://github.com/Zanwer-T/ZT47-8085-Sim
Description: Pure-Rust Intel 8085 Microprocessor Simulator, Assembler & Live Debugger
 ZT47-8085-Sim combines a hardware-accurate 246-opcode Intel 8085 CPU engine,
 two-pass macro assembler, 17 native studio themes (including ZT47 Emerald and
 pitch-black High Contrast), O(1) virtualized 64 KB memory and 256-port I/O
 views, memory watchpoints, and an interactive offline HTML guide with zero
 GTK runtime dependencies.
EOF

  cat > "$DEB_ROOT/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
fi
exit 0
EOF

  chmod 0755 "$DEB_ROOT/DEBIAN/postinst"
  DEB_OUT="$DIST_DIR/${APP_NAME}_${APP_VER}-${APP_REL}_${DEB_ARCH}.deb"
  dpkg-deb --build --root-owner-group "$DEB_ROOT" "$DEB_OUT"
  echo "    Created .deb: $DEB_OUT"
fi

# ---------------------------------------------------------------------------
# 3. Build Fedora / RHEL / openSUSE .rpm Package (ZERO GTK dependencies!)
# ---------------------------------------------------------------------------
if command -v rpmbuild >/dev/null 2>&1; then
  echo "==> 3. Building zero-GTK Fedora/RHEL/openSUSE .rpm package ($RPM_ARCH)..."
  RPM_TOP="$WORK_DIR/rpmbuild"
  mkdir -p "$RPM_TOP"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}

  SPEC_FILE="$RPM_TOP/SPECS/${APP_NAME}.spec"
  cat > "$SPEC_FILE" <<EOF
Name:           $APP_NAME
Version:        $APP_VER
Release:        ${APP_REL}%{?dist}
Summary:        Pure-Rust Intel 8085 Microprocessor Simulator, Macro Assembler & Live Debugger
License:        GPL-2.0-or-later
URL:            https://github.com/Zanwer-T/ZT47-8085-Sim
Obsoletes:      gnusim8085 < 1.5.0
Provides:       gnusim8085 = %{version}-%{release}
%global debug_package %{nil}

%description
ZT47-8085-Sim combines a hardware-accurate 246-opcode Intel 8085 CPU engine,
two-pass macro assembler, 17 native studio themes, O(1) virtualized 64 KB
memory and 256-port I/O tables, memory watchpoints, and an offline HTML guide
with zero GTK runtime dependencies.

%install
rm -rf %{buildroot}
mkdir -p %{buildroot}
cp -a "$STAGE_DIR/usr" %{buildroot}/usr

%files
%{_bindir}/ZT47-Simulator
%{_bindir}/zt47-8085-sim
%{_bindir}/gnusim8085
%{_datadir}/applications/zt47-8085-sim.desktop
%{_datadir}/doc/gnusim8085
%{_datadir}/icons/hicolor/*/apps/gnusim8085.*
EOF

  rpmbuild --define "_topdir $RPM_TOP" -bb "$SPEC_FILE"
  find "$RPM_TOP/RPMS" -name "*.rpm" -exec cp -f {} "$DIST_DIR/" \;
  echo "    Created .rpm in: $DIST_DIR"
fi

rm -rf "$WORK_DIR"
echo "==> Pure-Rust Linux Packaging Complete! Output in: $DIST_DIR"
