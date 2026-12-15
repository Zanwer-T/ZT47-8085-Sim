#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""
Builds self-contained, single-file 100% Pure-Rust Cross-Platform Installers:
  1. Linux: dist/ZT47-8085-Sim-Linux-Installer.run
     (Compiles & launches the pure-Rust eframe/egui Dark-Emerald Setup Wizard, or builds zero-GTK .deb / .rpm)
  2. macOS: dist/ZT47-8085-Sim-macOS-Installer.command
     (Finder double-clickable pure-Rust Setup Wizard + .app / .pkg / .dmg builder, zero Homebrew GTK!)
"""

import base64
import io
import os
import tarfile
import time
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
DIST_DIR = REPO_ROOT / "dist"

TOP_FILES = [
    "Cargo.toml",
    "Cargo.lock",
    "COPYING",
    "AUTHORS",
    "README.md",
]

SUB_DIRS = [
    "crates",
    "doc",
    "pixmaps",
    "installer/linux",
    "installer/macos",
]

TEXT_EXTS = {
    ".rs",
    ".toml",
    ".lock",
    ".sh",
    ".htm",
    ".html",
    ".md",
    ".txt",
    ".asm",
    ".svg",
}

TEXT_NAMES = {
    "COPYING",
    "AUTHORS",
}

EXEC_EXTS = {".sh"}


def is_text_file(path: Path) -> bool:
    return path.suffix.lower() in TEXT_EXTS or path.name in TEXT_NAMES


def add_normalized_file(tf: tarfile.TarFile, full_path: Path, arc_rel: str) -> None:
    raw = full_path.read_bytes()
    if is_text_file(full_path):
        if raw.startswith(b"\xef\xbb\xbf"):
            raw = raw[3:]
        raw = raw.replace(b"\r\n", b"\n").replace(b"\r", b"\n")

    ti = tarfile.TarInfo(name=arc_rel)
    ti.size = len(raw)
    ti.mtime = int(time.time())
    ti.uid = 0
    ti.gid = 0
    ti.uname = "root"
    ti.gname = "root"
    ti.mode = 0o755 if full_path.suffix.lower() in EXEC_EXTS else 0o644
    tf.addfile(ti, io.BytesIO(raw))


def build_payload_tar_gz() -> bytes:
    buf = io.BytesIO()
    prefix = "zt47-8085-sim-1.5.0"
    with tarfile.open(fileobj=buf, mode="w:gz", compresslevel=9) as tf:
        for fname in TOP_FILES:
            fpath = REPO_ROOT / fname
            if fpath.is_file():
                add_normalized_file(tf, fpath, f"{prefix}/{fname}")

        for sdir in SUB_DIRS:
            dpath = REPO_ROOT / sdir
            if not dpath.is_dir():
                raise FileNotFoundError(f"Missing required directory: {dpath}")
            for root, dirs, files in os.walk(dpath):
                dirs[:] = sorted(d for d in dirs if d not in ("__pycache__", "target"))
                for f in sorted(files):
                    if f.endswith((".pyc", ".py", ".obj", ".o", ".exe", ".dll")):
                        continue
                    fp = Path(root) / f
                    rel = fp.relative_to(REPO_ROOT).as_posix()
                    add_normalized_file(tf, fp, f"{prefix}/{rel}")
    return buf.getvalue()


LINUX_HEADER = """#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# ============================================================================
# ZT47-8085-Sim v1.5.0 — 100% Pure-Rust Self-Extracting Linux Setup (.run)
# Zero GTK3, Zero GLib, Zero Python/Tkinter GUI dependencies!
# Usage:
#   chmod +x ZT47-8085-Sim-Linux-Installer.run
#   ./ZT47-8085-Sim-Linux-Installer.run                  # Pure-Rust Dark-Emerald GUI Setup Wizard
#   ./ZT47-8085-Sim-Linux-Installer.run --build-packages # Emit native zero-GTK .deb & .rpm
#   ./ZT47-8085-Sim-Linux-Installer.run --silent         # Headless install to ~/.local
# ============================================================================
set -euo pipefail

if [ "$(uname -s)" != "Linux" ]; then
  echo "Notice: This installer targets Linux desktops. For macOS use ZT47-8085-Sim-macOS-Installer.command, and for Windows use ZT47-8085-Sim-Installer.exe." >&2
  exit 1
fi

export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v cargo >/dev/null 2>&1; then
  echo "Error: Rust toolchain (cargo) is required. Install in one command via: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh" >&2
  exit 1
fi

CALLER_DIR="$(pwd)"
SELF_PATH="$(cd "$(dirname "$0")" && pwd)/$(basename "$0")"
TMP_WORK="$(mktemp -d "${TMPDIR:-/tmp}/zt47-rust-linux.XXXXXX")"
cleanup() { rm -rf "$TMP_WORK"; }
trap cleanup EXIT INT TERM

PAYLOAD_LINE="$(awk '/^__ZT47_PAYLOAD_BELOW__$/ {print NR + 1; exit 0;}' "$SELF_PATH")"
tail -n +"$PAYLOAD_LINE" "$SELF_PATH" | base64 -d | tar -xzf - -C "$TMP_WORK"

SRC_ROOT="$TMP_WORK/zt47-8085-sim-1.5.0"
for arg in "$@"; do
  case "$arg" in
    --build-packages|--deb|--rpm)
      "$SRC_ROOT/installer/linux/build-linux-packages.sh"
      cp -f "$SRC_ROOT/dist/"* "$CALLER_DIR/" 2>/dev/null || true
      echo "==> Packages copied to: $CALLER_DIR"
      exit 0
      ;;
  esac
done

echo "==> Building 100% Pure-Rust ZT47-8085-Sim & Dark-Emerald Setup Wizard..."
(
  cd "$SRC_ROOT"
  cargo build --release -p zt47-app --bin ZT47-Simulator
  cargo build --release -p zt47-installer --bin Uninstall-ZT47

  STAGE="$TMP_WORK/payload-stage"
  mkdir -p "$STAGE/bin" "$STAGE/share/doc/gnusim8085/help" "$STAGE/share/doc/gnusim8085/examples" "$STAGE/share/doc/gnusim8085/pixmaps" "$STAGE/share/icons/hicolor/scalable/apps" "$STAGE/share/icons/hicolor/256x256/apps"
  cp -f target/release/ZT47-Simulator "$STAGE/bin/ZT47-Simulator"
  ln -sf ZT47-Simulator "$STAGE/bin/zt47-8085-sim"
  cp -f target/release/Uninstall-ZT47 "$STAGE/bin/zt47-8085-sim-uninstall"
  cp -f COPYING "$STAGE/COPYING"
  cp -f doc/help/userguide.htm "$STAGE/share/doc/gnusim8085/help/userguide.htm"
  cp -f doc/examples/*.asm "$STAGE/share/doc/gnusim8085/examples/"
  cp -f pixmaps/gnusim8085.svg "$STAGE/share/doc/gnusim8085/pixmaps/gnusim8085.svg"
  cp -f pixmaps/gnusim8085.svg "$STAGE/share/icons/hicolor/scalable/apps/gnusim8085.svg"
  cp -f pixmaps/gnusim8085.png "$STAGE/share/icons/hicolor/256x256/apps/gnusim8085.png"
  tar -czf "$TMP_WORK/payload.tar.gz" -C "$STAGE" .

  ZT47_PAYLOAD_TGZ="$TMP_WORK/payload.tar.gz" cargo build --release -p zt47-installer --bin ZT47-8085-Sim-Installer
)

"$SRC_ROOT/target/release/ZT47-8085-Sim-Installer" "$@"
exit 0
__ZT47_PAYLOAD_BELOW__
"""


MACOS_HEADER = """#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# ============================================================================
# ZT47-8085-Sim v1.5.0 — 100% Pure-Rust Self-Extracting macOS Setup (.command)
# Zero Homebrew GTK3, Zero dylibbundler, Zero Python/Tkinter GUI!
# Usage:
#   chmod +x ZT47-8085-Sim-macOS-Installer.command
#   ./ZT47-8085-Sim-macOS-Installer.command                # Pure-Rust Dark-Emerald GUI Setup Wizard
#   ./ZT47-8085-Sim-macOS-Installer.command --build-pkg-dmg # Build .app, .pkg Wizard & .dmg
#   ./ZT47-8085-Sim-macOS-Installer.command --silent       # Headless install to ~/Applications
# ============================================================================
set -euo pipefail

if [ "$(uname -s)" != "Darwin" ]; then
  echo "Notice: This installer targets macOS (Apple Silicon & Intel). For Linux use ZT47-8085-Sim-Linux-Installer.run, and for Windows use ZT47-8085-Sim-Installer.exe." >&2
  exit 1
fi

export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
if ! command -v cargo >/dev/null 2>&1; then
  osascript -e 'display alert "Rust Toolchain Required" message "Install Rust via https://rustup.rs to build ZT47-8085-Sim natively on macOS."' >/dev/null 2>&1 || true
  echo "Error: cargo not found. Install via https://rustup.rs" >&2
  exit 1
fi

SELF_DIR="$(cd "$(dirname "$0")" && pwd)"
SELF_PATH="$SELF_DIR/$(basename "$0")"
TMP_WORK="$(mktemp -d "${TMPDIR:-/tmp}/zt47-rust-macos.XXXXXX")"
cleanup() { rm -rf "$TMP_WORK"; }
trap cleanup EXIT INT TERM

PAYLOAD_LINE="$(awk '/^__ZT47_PAYLOAD_BELOW__$/ {print NR + 1; exit 0;}' "$SELF_PATH")"
tail -n +"$PAYLOAD_LINE" "$SELF_PATH" | base64 -d | tar -xzf - -C "$TMP_WORK"

SRC_ROOT="$TMP_WORK/zt47-8085-sim-1.5.0"
for arg in "$@"; do
  case "$arg" in
    --build-pkg-dmg|--pkg|--dmg)
      "$SRC_ROOT/installer/macos/build-macos-packages.sh"
      cp -f "$SRC_ROOT/dist/"* "$SELF_DIR/" 2>/dev/null || true
      echo "==> macOS .pkg & .dmg copied to: $SELF_DIR"
      exit 0
      ;;
  esac
done

echo "==> Building 100% Pure-Rust ZT47-8085-Sim.app & Dark-Emerald Setup Wizard..."
(
  cd "$SRC_ROOT"
  cargo build --release -p zt47-app --bin ZT47-Simulator
  cargo build --release -p zt47-installer --bin Uninstall-ZT47

  STAGE="$TMP_WORK/app-stage"
  mkdir -p "$STAGE/Contents/MacOS" "$STAGE/Contents/Resources/share/doc/gnusim8085/help" "$STAGE/Contents/Resources/share/doc/gnusim8085/examples" "$STAGE/Contents/Resources/share/doc/gnusim8085/pixmaps"
  cp -f target/release/ZT47-Simulator "$STAGE/Contents/MacOS/ZT47-Simulator"
  cp -f target/release/Uninstall-ZT47 "$STAGE/Contents/MacOS/Uninstall-ZT47"
  cp -f pixmaps/gnusim8085.icns "$STAGE/Contents/Resources/gnusim8085.icns"
  cp -f doc/help/userguide.htm "$STAGE/Contents/Resources/share/doc/gnusim8085/help/userguide.htm"
  cp -f doc/examples/*.asm "$STAGE/Contents/Resources/share/doc/gnusim8085/examples/"
  cp -f pixmaps/gnusim8085.svg "$STAGE/Contents/Resources/share/doc/gnusim8085/pixmaps/gnusim8085.svg"
  cat > "$STAGE/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleDisplayName</key><string>ZT47-8085-Sim</string>
  <key>CFBundleExecutable</key><string>ZT47-Simulator</string>
  <key>CFBundleIconFile</key><string>gnusim8085.icns</string>
  <key>CFBundleIdentifier</key><string>org.zt47.ZT47-8085-Sim</string>
  <key>CFBundleName</key><string>ZT47-8085-Sim</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>1.5.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
  tar -czf "$TMP_WORK/payload.tar.gz" -C "$STAGE" .

  ZT47_PAYLOAD_TGZ="$TMP_WORK/payload.tar.gz" cargo build --release -p zt47-installer --bin ZT47-8085-Sim-Installer
)

"$SRC_ROOT/target/release/ZT47-8085-Sim-Installer" "$@"
exit 0
__ZT47_PAYLOAD_BELOW__
"""


def write_self_extractor(dest: Path, header: str, b64_payload: bytes) -> None:
    header_bytes = header.replace("\r\n", "\n").replace("\r", "\n").encode("utf-8")
    with open(dest, "wb") as f:
        f.write(header_bytes)
        for i in range(0, len(b64_payload), 76):
            f.write(b64_payload[i : i + 76])
            f.write(b"\n")


def main() -> None:
    DIST_DIR.mkdir(parents=True, exist_ok=True)
    print("==> Packing Pure-Rust Cross-Platform Source Payload (Zero GTK/C/Python-GUI)...")
    tar_gz = build_payload_tar_gz()
    b64 = base64.b64encode(tar_gz)

    linux_out = DIST_DIR / "ZT47-8085-Sim-Linux-Installer.run"
    macos_out = DIST_DIR / "ZT47-8085-Sim-macOS-Installer.command"

    write_self_extractor(linux_out, LINUX_HEADER, b64)
    write_self_extractor(macos_out, MACOS_HEADER, b64)

    os.chmod(linux_out, 0o755)
    os.chmod(macos_out, 0o755)

    print(f"    Linux Installer : {linux_out} ({linux_out.stat().st_size / (1024*1024):.2f} MB)")
    print(f"    macOS Installer : {macos_out} ({macos_out.stat().st_size / (1024*1024):.2f} MB)")


if __name__ == "__main__":
    main()
