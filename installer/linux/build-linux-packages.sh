#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Native Linux Binary Package Builder (.deb for Debian/Ubuntu & .rpm for Fedora/RHEL/openSUSE)
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
DIST_DIR="$REPO_ROOT/dist"
WORK_DIR="$REPO_ROOT/build/linux-pkg-work"
APP_NAME="zt47-8085-sim"
APP_VER="1.4.1"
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
    sudo apt-get install -y build-essential meson ninja-build pkg-config gettext \
      libgtk-3-dev libgtksourceview-3.0-dev librsvg2-bin dpkg-dev rpm
  elif command -v dnf >/dev/null 2>&1; then
    sudo dnf install -y gcc make meson ninja-build pkgconf-pkg-config gettext \
      gtk3-devel gtksourceview3-devel librsvg2-tools rpm-build dpkg
  fi
fi

for tool in meson ninja pkg-config gcc; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "Error: required build tool '$tool' not found. Run with --install-deps first." >&2
    exit 1
  fi
done

rm -rf "$WORK_DIR"
mkdir -p "$WORK_DIR" "$DIST_DIR"

echo "==> 1. Compiling ZT47-8085-Sim native Linux binary..."
BUILD_DIR="$WORK_DIR/meson-build"
STAGE_DIR="$WORK_DIR/stage"
meson setup "$BUILD_DIR" "$REPO_ROOT" --prefix=/usr --buildtype=release
ninja -C "$BUILD_DIR"
DESTDIR="$STAGE_DIR" ninja -C "$BUILD_DIR" install

# Provide both 'zt47-8085-sim' and legacy 'gnusim8085' command names
ln -sf gnusim8085 "$STAGE_DIR/usr/bin/zt47-8085-sim"

# Install multi-size hicolor icons so GNOME, KDE Plasma, XFCE, and Cinnamon docks always display the crisp green chip icon
for sz in 16 32 48 128 256; do
  ICON_DIR="$STAGE_DIR/usr/share/icons/hicolor/${sz}x${sz}/apps"
  mkdir -p "$ICON_DIR"
  if command -v rsvg-convert >/dev/null 2>&1; then
    rsvg-convert -w "$sz" -h "$sz" "$REPO_ROOT/pixmaps/gnusim8085.svg" -o "$ICON_DIR/gnusim8085.png"
  else
    cp -f "$REPO_ROOT/pixmaps/gnusim8085.png" "$ICON_DIR/gnusim8085.png"
  fi
done

UNAME_M="$(uname -m)"
case "$UNAME_M" in
  x86_64|amd64) DEB_ARCH="amd64"; RPM_ARCH="x86_64" ;;
  aarch64|arm64) DEB_ARCH="arm64"; RPM_ARCH="aarch64" ;;
  *) DEB_ARCH="$UNAME_M"; RPM_ARCH="$UNAME_M" ;;
esac

# ---------------------------------------------------------------------------
# 2. Build Debian / Ubuntu .deb Installer Package
# ---------------------------------------------------------------------------
if command -v dpkg-deb >/dev/null 2>&1; then
  echo "==> 2. Building Debian/Ubuntu .deb package ($DEB_ARCH)..."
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
Depends: libgtk-3-0, libgtksourceview-3.0-1, librsvg2-common
Replaces: gnusim8085
Conflicts: gnusim8085
Maintainer: ZT47 & GNUSim8085 Contributors <noreply@gnusim8085.org>
Homepage: https://www.gnusim8085.org/
Description: Modern Intel 8085 Microprocessor Simulator, Assembler & Live Debugger
 ZT47-8085-Sim combines a fast two-pass Intel 8085 macro assembler, 17 editor
 themes (including ZT47 Emerald and pitch-black High Contrast), live register
 and flag inspector cards, memory watchpoints, and an interactive offline HTML
 guide.
EOF

  cat > "$DEB_ROOT/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
fi
exit 0
EOF

  cat > "$DEB_ROOT/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
fi
exit 0
EOF

  chmod 0755 "$DEB_ROOT/DEBIAN/postinst" "$DEB_ROOT/DEBIAN/postrm"
  DEB_OUT="$DIST_DIR/${APP_NAME}_${APP_VER}-${APP_REL}_${DEB_ARCH}.deb"
  dpkg-deb --build --root-owner-group "$DEB_ROOT" "$DEB_OUT"
  echo "    Created .deb: $DEB_OUT"
else
  echo "    Skipping .deb (dpkg-deb not installed)."
fi

# ---------------------------------------------------------------------------
# 3. Build Fedora / RHEL / openSUSE .rpm Installer Package
# ---------------------------------------------------------------------------
if command -v rpmbuild >/dev/null 2>&1; then
  echo "==> 3. Building Fedora/RHEL/openSUSE .rpm package ($RPM_ARCH)..."
  RPM_TOP="$WORK_DIR/rpmbuild"
  mkdir -p "$RPM_TOP"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}

  SPEC_FILE="$RPM_TOP/SPECS/${APP_NAME}.spec"
  cat > "$SPEC_FILE" <<EOF
Name:           $APP_NAME
Version:        $APP_VER
Release:        ${APP_REL}%{?dist}
Summary:        Intel 8085 Microprocessor Simulator, Macro Assembler & Live Debugger
License:        GPL-2.0-or-later
URL:            https://www.gnusim8085.org/
Requires:       gtk3, gtksourceview3, librsvg2
Obsoletes:      gnusim8085 < 1.4.2
Provides:       gnusim8085 = %{version}-%{release}
%global debug_package %{nil}

%description
ZT47-8085-Sim combines a fast two-pass Intel 8085 macro assembler, 17 editor
themes (including ZT47 Emerald and pitch-black High Contrast), live register
and flag inspector cards, memory watchpoints, and an interactive offline HTML
guide.

%install
rm -rf %{buildroot}
mkdir -p %{buildroot}
cp -a "$STAGE_DIR/usr" %{buildroot}/usr

%post
gtk-update-icon-cache -f -t %{_datadir}/icons/hicolor >/dev/null 2>&1 || :
update-desktop-database -q %{_datadir}/applications >/dev/null 2>&1 || :

%postun
gtk-update-icon-cache -f -t %{_datadir}/icons/hicolor >/dev/null 2>&1 || :
update-desktop-database -q %{_datadir}/applications >/dev/null 2>&1 || :

%files
%{_bindir}/gnusim8085
%{_bindir}/zt47-8085-sim
%{_datadir}/applications/GNUSim8085.desktop
%{_datadir}/gnusim8085
%{_datadir}/doc/gnusim8085
%{_datadir}/icons/hicolor/*/apps/gnusim8085.*
%{_datadir}/locale/*/LC_MESSAGES/gnusim8085.mo
%{_datadir}/metainfo/gnusim8085.appdata.xml
%{_mandir}/man1/gnusim8085.1*
EOF

  rpmbuild --define "_topdir $RPM_TOP" -bb "$SPEC_FILE"
  find "$RPM_TOP/RPMS" -name "*.rpm" -exec cp -f {} "$DIST_DIR/" \;
  echo "    Created .rpm in: $DIST_DIR"
else
  echo "    Skipping .rpm (rpmbuild not installed; install 'rpm' / 'rpm-build')."
fi

rm -rf "$WORK_DIR"
echo "==> Linux Packaging Complete! Output in: $DIST_DIR"
