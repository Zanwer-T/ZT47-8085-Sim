#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""
ZT47-8085-Sim — Dark-Emerald Graphical Setup Wizard & Uninstaller for Linux
Supports:
  - Native GTK 3 Dark-Emerald Glassy Setup Wizard ( matching Windows Setup.exe )
  - Tkinter Dark-Emerald fallback GUI & Headless CLI (--silent, --build-packages)
  - Per-user install (~/.local) or System-wide native package (.deb / .rpm) build & install
  - Dedicated Graphical Uninstaller (zt47-8085-sim-uninstall)
"""

import argparse
import os
import platform
import shutil
import stat
import subprocess
import sys
import tempfile
import threading
import webbrowser
from pathlib import Path

APP_TITLE = "ZT47-8085-Sim"
APP_ID = "zt47-8085-sim"
APP_VERSION = "1.4.1"


def human_bytes(num: float) -> str:
    for unit in ("B", "KB", "MB", "GB", "TB"):
        if abs(num) < 1024.0 or unit == "TB":
            return f"{num:.1f} {unit}" if unit not in ("B", "KB") else f"{int(num)} {unit}"
        num /= 1024.0
    return f"{num:.1f} TB"


def detect_free_space(target_path: str) -> int:
    probe = Path(target_path).expanduser()
    while not probe.exists() and probe.parent != probe:
        probe = probe.parent
    try:
        st = os.statvfs(str(probe))
        return st.f_bavail * st.f_frsize
    except OSError:
        return 0


def detect_pkg_family() -> str:
    if shutil.which("dpkg-deb") or shutil.which("apt-get"):
        return "deb"
    if shutil.which("rpmbuild") or shutil.which("dnf") or shutil.which("zypper"):
        return "rpm"
    if shutil.which("pacman"):
        return "arch"
    return "generic"


def check_missing_build_tools() -> list:
    missing = []
    for cmd in ("meson", "ninja", "pkg-config", "gcc"):
        if not shutil.which(cmd):
            missing.append(cmd)
    if shutil.which("pkg-config"):
        for pc in ("gtk+-3.0", "gtksourceview-3.0"):
            res = subprocess.run(
                ["pkg-config", "--exists", pc],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
            if res.returncode != 0:
                missing.append(pc)
    return missing


def privilege_prefix() -> list:
    if os.geteuid() == 0:
        return []
    if shutil.which("pkexec") and (os.environ.get("DISPLAY") or os.environ.get("WAYLAND_DISPLAY")):
        return ["pkexec"]
    if shutil.which("sudo"):
        return ["sudo"]
    return []


def install_linux_deps(log_fn) -> bool:
    priv = privilege_prefix()
    if shutil.which("apt-get"):
        cmd = priv + [
            "env",
            "DEBIAN_FRONTEND=noninteractive",
            "apt-get",
            "update",
        ]
        log_fn("Updating apt package index...")
        subprocess.run(cmd, check=False)
        cmd2 = priv + [
            "env",
            "DEBIAN_FRONTEND=noninteractive",
            "apt-get",
            "install",
            "-y",
            "build-essential",
            "meson",
            "ninja-build",
            "pkg-config",
            "gettext",
            "libgtk-3-dev",
            "libgtksourceview-3.0-dev",
            "librsvg2-bin",
            "dpkg-dev",
        ]
    elif shutil.which("dnf"):
        cmd2 = priv + [
            "dnf",
            "install",
            "-y",
            "gcc",
            "make",
            "meson",
            "ninja-build",
            "pkgconf-pkg-config",
            "gettext",
            "gtk3-devel",
            "gtksourceview3-devel",
            "librsvg2-tools",
            "rpm-build",
        ]
    elif shutil.which("pacman"):
        cmd2 = priv + [
            "pacman",
            "-Sy",
            "--noconfirm",
            "--needed",
            "base-devel",
            "meson",
            "ninja",
            "pkgconf",
            "gettext",
            "gtk3",
            "gtksourceview3",
            "librsvg",
        ]
    elif shutil.which("zypper"):
        cmd2 = priv + [
            "zypper",
            "--non-interactive",
            "install",
            "gcc",
            "make",
            "meson",
            "ninja",
            "pkg-config",
            "gettext-tools",
            "gtk3-devel",
            "gtksourceview3-devel",
            "rsvg-convert",
            "rpm-build",
        ]
    else:
        log_fn("Could not detect apt-get, dnf, pacman, or zypper for auto-dependency install.")
        return False

    log_fn("Installing GTK3 & Meson build dependencies...")
    proc = subprocess.Popen(
        cmd2, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True
    )
    assert proc.stdout is not None
    for line in proc.stdout:
        log_fn(line.rstrip())
    return proc.wait() == 0


UNINSTALLER_TEMPLATE = """#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
import os
import shutil
import subprocess
import sys
from pathlib import Path

PREFIX = Path(__PREFIX_REPR__)
MANIFEST = PREFIX / "share" / "gnusim8085" / "install-manifest.txt"
DESKTOP_SHORTCUT = Path.home() / "Desktop" / "ZT47-8085-Sim.desktop"
USER_MIME = Path.home() / ".local" / "share" / "mime" / "packages" / "zt47-8085-sim.xml"

def do_remove():
    removed = 0
    if MANIFEST.exists():
        for raw in MANIFEST.read_text(encoding="utf-8", errors="ignore").splitlines():
            p = Path(raw.strip())
            if p.is_file() or p.is_symlink():
                try:
                    p.unlink()
                    removed += 1
                except OSError:
                    pass
        try:
            MANIFEST.unlink()
        except OSError:
            pass
    for extra in [
        PREFIX / "bin" / "zt47-8085-sim",
        PREFIX / "bin" / "gnusim8085",
        PREFIX / "share" / "applications" / "GNUSim8085.desktop",
        PREFIX / "share" / "applications" / "zt47-8085-sim-uninstall.desktop",
        DESKTOP_SHORTCUT,
        USER_MIME,
    ]:
        if extra.is_file() or extra.is_symlink():
            try:
                extra.unlink()
                removed += 1
            except OSError:
                pass
    for folder in [
        PREFIX / "share" / "gnusim8085",
        PREFIX / "share" / "doc" / "gnusim8085",
    ]:
        if folder.is_dir():
            shutil.rmtree(folder, ignore_errors=True)
    for cmd in (
        ["gtk-update-icon-cache", "-f", "-t", str(PREFIX / "share" / "icons" / "hicolor")],
        ["update-desktop-database", "-q", str(PREFIX / "share" / "applications")],
    ):
        if shutil.which(cmd[0]):
            subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    self_bin = PREFIX / "bin" / "zt47-8085-sim-uninstall"
    if self_bin.exists():
        try:
            self_bin.unlink()
        except OSError:
            pass
    return removed

def run_gtk_uninstaller():
    import gi
    gi.require_version("Gtk", "3.0")
    from gi.repository import Gtk, Gdk
    settings = Gtk.Settings.get_default()
    if settings:
        settings.set_property("gtk-application-prefer-dark-theme", True)
    css = b\"\"\"
    window { background-color: #05130d; color: #ecfdf5; }
    .card { background-color: #0a2218; border: 1px solid #1b593c; border-radius: 14px; padding: 18px; }
    .title { font-size: 18px; font-weight: 700; color: #ecfdf5; }
    .muted { color: #8ab8a3; font-size: 13px; }
    button.danger { background-image: none; background-color: #b91c1c; color: #ffffff; border-radius: 10px; padding: 8px 18px; font-weight: 700; border: none; }
    button.primary { background-image: none; background-color: #0e9f6e; color: #ffffff; border-radius: 10px; padding: 8px 18px; font-weight: 700; border: none; }
    button.ghost { background-image: none; background-color: #0e2c20; color: #d1fae5; border-radius: 10px; padding: 8px 16px; border: 1px solid #1e5c40; }
    \"\"\"
    prov = Gtk.CssProvider()
    prov.load_from_data(css)
    Gtk.StyleContext.add_provider_for_screen(
        Gdk.Screen.get_default(), prov, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
    )
    win = Gtk.Window(title="Uninstall ZT47-8085-Sim")
    win.set_default_size(480, 250)
    win.set_position(Gtk.WindowPosition.CENTER)
    win.set_resizable(False)
    outer = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=14)
    outer.set_margin_top(20)
    outer.set_margin_bottom(20)
    outer.set_margin_start(22)
    outer.set_margin_end(22)
    card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
    card.get_style_context().add_class("card")
    lbl_t = Gtk.Label(label="Uninstall ZT47-8085-Sim", xalign=0)
    lbl_t.get_style_context().add_class("title")
    lbl_m = Gtk.Label(
        label=f"Remove ZT47-8085-Sim, themes, shortcuts, and documentation from:\\n{PREFIX}",
        xalign=0,
    )
    lbl_m.set_line_wrap(True)
    lbl_m.get_style_context().add_class("muted")
    card.pack_start(lbl_t, False, False, 0)
    card.pack_start(lbl_m, False, False, 0)
    outer.pack_start(card, True, True, 0)

    btns = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10)
    btn_cancel = Gtk.Button(label="Cancel")
    btn_cancel.get_style_context().add_class("ghost")
    btn_cancel.connect("clicked", lambda *_: Gtk.main_quit())
    btn_rm = Gtk.Button(label="Uninstall")
    btn_rm.get_style_context().add_class("danger")

    def on_uninstall(_btn):
        do_remove()
        lbl_t.set_text("ZT47-8085-Sim Uninstalled")
        lbl_m.set_text("All simulator files and shortcuts have been cleanly removed.")
        btn_cancel.hide()
        btn_rm.set_label("Finish")
        btn_rm.get_style_context().remove_class("danger")
        btn_rm.get_style_context().add_class("primary")
        btn_rm.disconnect_by_func(on_uninstall)
        btn_rm.connect("clicked", lambda *_: Gtk.main_quit())

    btn_rm.connect("clicked", on_uninstall)
    btns.pack_end(btn_rm, False, False, 0)
    btns.pack_end(btn_cancel, False, False, 0)
    outer.pack_start(btns, False, False, 0)
    win.add(outer)
    win.connect("destroy", Gtk.main_quit)
    win.show_all()
    Gtk.main()

if __name__ == "__main__":
    if "--yes" in sys.argv or not (os.environ.get("DISPLAY") or os.environ.get("WAYLAND_DISPLAY")):
        n = do_remove()
        print(f"Uninstalled ZT47-8085-Sim ({n} items removed).")
    else:
        try:
            run_gtk_uninstaller()
        except Exception:
            n = do_remove()
            print(f"Uninstalled ZT47-8085-Sim ({n} items removed).")
"""


def perform_installation(
    src_dir: Path,
    caller_dir: Path,
    mode: str,
    install_prefix: Path,
    create_menu: bool,
    create_desktop: bool,
    register_mime: bool,
    auto_deps: bool,
    progress_cb,
    log_cb,
) -> dict:
    """
    mode: 'user' (install to install_prefix, e.g. ~/.local)
          'package' (build native .deb / .rpm into caller_dir & install system-wide)
    """
    result = {
        "ok": False,
        "binary": "",
        "guide": "",
        "packages": [],
        "uninstaller": "",
        "error": "",
    }

    progress_cb(0.08, "Checking GTK3 & Meson build environment...")
    missing = check_missing_build_tools()
    if missing:
        log_cb(f"Missing build prerequisites: {', '.join(missing)}")
        if auto_deps:
            progress_cb(0.15, "Installing Linux build dependencies...")
            if not install_linux_deps(log_cb):
                result["error"] = (
                    "Could not auto-install build dependencies. Please install meson, ninja, gcc, "
                    "gtk3-dev, and gtksourceview3-dev."
                )
                return result
            missing = check_missing_build_tools()
        if missing:
            result["error"] = f"Still missing prerequisites: {', '.join(missing)}"
            return result

    if mode == "package":
        progress_cb(0.28, "Building native Linux .deb / .rpm package...")
        pkg_script = src_dir / "installer" / "linux" / "build-linux-packages.sh"
        os.chmod(pkg_script, 0o755)
        proc = subprocess.Popen(
            ["bash", str(pkg_script)],
            cwd=str(src_dir),
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )
        assert proc.stdout is not None
        for line in proc.stdout:
            log_cb(line.rstrip())
        if proc.wait() != 0:
            result["error"] = "Native Linux package build failed. Check build output above."
            return result

        built_dist = src_dir / "dist"
        out_pkgs = []
        if built_dist.is_dir():
            for pkg in sorted(built_dist.iterdir()):
                if pkg.suffix in (".deb", ".rpm"):
                    dest_pkg = caller_dir / pkg.name
                    try:
                        shutil.copy2(pkg, dest_pkg)
                        out_pkgs.append(dest_pkg)
                        log_cb(f"Saved package: {dest_pkg}")
                    except OSError:
                        out_pkgs.append(pkg)

        progress_cb(0.75, "Installing native system package...")
        priv = privilege_prefix()
        fam = detect_pkg_family()
        deb_files = [p for p in out_pkgs if p.suffix == ".deb"]
        rpm_files = [p for p in out_pkgs if p.suffix == ".rpm"]
        install_cmd = None
        if fam == "deb" and deb_files:
            install_cmd = priv + ["dpkg", "-i", str(deb_files[0])]
        elif rpm_files and shutil.which("dnf"):
            install_cmd = priv + ["dnf", "install", "-y", str(rpm_files[0])]
        elif rpm_files and shutil.which("rpm"):
            install_cmd = priv + ["rpm", "-Uvh", "--force", str(rpm_files[0])]
        elif deb_files and shutil.which("dpkg"):
            install_cmd = priv + ["dpkg", "-i", str(deb_files[0])]

        if install_cmd:
            log_cb("Running: " + " ".join(install_cmd))
            p2 = subprocess.Popen(
                install_cmd,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
            )
            assert p2.stdout is not None
            for line in p2.stdout:
                log_cb(line.rstrip())
            if p2.wait() != 0:
                result["error"] = (
                    f"Package built ({', '.join(str(p) for p in out_pkgs)}), "
                    "but system installation was cancelled or failed."
                )
                return result

        prefix_final = Path("/usr")
        result["packages"] = [str(p) for p in out_pkgs]
    else:
        prefix_final = install_prefix.expanduser().resolve()
        build_dir = src_dir / "build-user-wizard"
        progress_cb(0.28, f"Configuring Meson build for {prefix_final}...")
        cmd_setup = [
            "meson",
            "setup",
            str(build_dir),
            str(src_dir),
            f"--prefix={prefix_final}",
            "--buildtype=release",
        ]
        p_setup = subprocess.Popen(
            cmd_setup, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True
        )
        assert p_setup.stdout is not None
        for line in p_setup.stdout:
            log_cb(line.rstrip())
        if p_setup.wait() != 0:
            result["error"] = "Meson configuration failed."
            return result

        progress_cb(0.52, "Compiling ZT47-8085-Sim native ELF binary...")
        p_comp = subprocess.Popen(
            ["ninja", "-C", str(build_dir)],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )
        assert p_comp.stdout is not None
        for line in p_comp.stdout:
            log_cb(line.rstrip())
        if p_comp.wait() != 0:
            result["error"] = "Compilation failed."
            return result

        progress_cb(0.76, "Installing application, 17 themes, icons & HTML guide...")
        stage_check = src_dir / "build-manifest-stage"
        env_stage = os.environ.copy()
        env_stage["DESTDIR"] = str(stage_check)
        subprocess.run(
            ["ninja", "-C", str(build_dir), "install"],
            env=env_stage,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )

        p_inst = subprocess.Popen(
            ["ninja", "-C", str(build_dir), "install"],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )
        assert p_inst.stdout is not None
        for line in p_inst.stdout:
            log_cb(line.rstrip())
        if p_inst.wait() != 0:
            result["error"] = "Installation to target directory failed."
            return result

        bin_dir = prefix_final / "bin"
        bin_dir.mkdir(parents=True, exist_ok=True)
        link_bin = bin_dir / "zt47-8085-sim"
        if link_bin.exists() or link_bin.is_symlink():
            link_bin.unlink()
        link_bin.symlink_to("gnusim8085")

        # Multi-size hicolor icons
        for sz in (16, 32, 48, 128, 256):
            ic_dir = prefix_final / "share" / "icons" / "hicolor" / f"{sz}x{sz}" / "apps"
            ic_dir.mkdir(parents=True, exist_ok=True)
            if shutil.which("rsvg-convert"):
                subprocess.run(
                    [
                        "rsvg-convert",
                        "-w",
                        str(sz),
                        "-h",
                        str(sz),
                        str(src_dir / "pixmaps" / "gnusim8085.svg"),
                        "-o",
                        str(ic_dir / "gnusim8085.png"),
                    ],
                    check=False,
                )
            else:
                shutil.copy2(
                    src_dir / "pixmaps" / "gnusim8085.png", ic_dir / "gnusim8085.png"
                )

        # Write manifest & graphical uninstaller
        manifest_files = []
        if stage_check.exists():
            for root, _dirs, files in os.walk(stage_check):
                for f in files:
                    rel = Path(root, f).relative_to(stage_check)
                    manifest_files.append("/" + str(rel))
        share_app = prefix_final / "share" / "gnusim8085"
        share_app.mkdir(parents=True, exist_ok=True)
        (share_app / "install-manifest.txt").write_text(
            "\n".join(manifest_files) + "\n", encoding="utf-8"
        )

        uninst_path = bin_dir / "zt47-8085-sim-uninstall"
        uninst_path.write_text(
            UNINSTALLER_TEMPLATE.replace("__PREFIX_REPR__", repr(str(prefix_final))),
            encoding="utf-8",
        )
        uninst_path.chmod(0o755)
        result["uninstaller"] = str(uninst_path)

        apps_dir = prefix_final / "share" / "applications"
        apps_dir.mkdir(parents=True, exist_ok=True)
        desktop_file = apps_dir / "GNUSim8085.desktop"
        if not create_menu and desktop_file.exists():
            desktop_file.unlink()
        elif create_menu:
            desktop_content = (
                "[Desktop Entry]\n"
                "Version=1.0\n"
                "Type=Application\n"
                "Name=ZT47-8085-Sim\n"
                "Comment=Intel 8085 Microprocessor Simulator, Assembler & Debugger\n"
                f"Exec={bin_dir / 'zt47-8085-sim'} %F\n"
                f"Icon={prefix_final / 'share' / 'icons' / 'hicolor' / '256x256' / 'apps' / 'gnusim8085.png'}\n"
                "Terminal=false\n"
                "StartupNotify=true\n"
                "StartupWMClass=gnusim8085\n"
                "Categories=Development;Electronics;Education;\n"
                "MimeType=text/x-asm;\n"
            )
            desktop_file.write_text(desktop_content, encoding="utf-8")
            desktop_file.chmod(0o755)

    # Desktop shortcut & MIME association for current user
    progress_cb(0.90, "Configuring desktop launcher & file associations...")
    exec_bin = prefix_final / "bin" / "zt47-8085-sim"
    if not exec_bin.exists():
        exec_bin = prefix_final / "bin" / "gnusim8085"

    if create_desktop:
        desk_dir = Path.home() / "Desktop"
        if desk_dir.is_dir():
            desk_entry = desk_dir / "ZT47-8085-Sim.desktop"
            icon_ref = (
                "gnusim8085"
                if mode == "package"
                else str(
                    prefix_final
                    / "share"
                    / "icons"
                    / "hicolor"
                    / "256x256"
                    / "apps"
                    / "gnusim8085.png"
                )
            )
            desk_entry.write_text(
                "[Desktop Entry]\n"
                "Version=1.0\n"
                "Type=Application\n"
                "Name=ZT47-8085-Sim\n"
                "Comment=Intel 8085 Microprocessor Simulator\n"
                f"Exec={exec_bin} %F\n"
                f"Icon={icon_ref}\n"
                "Terminal=false\n"
                "StartupWMClass=gnusim8085\n"
                "Categories=Development;Electronics;\n",
                encoding="utf-8",
            )
            desk_entry.chmod(0o755)
            if shutil.which("gio"):
                subprocess.run(
                    ["gio", "set", str(desk_entry), "metadata::trusted", "true"],
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                )

    if register_mime:
        mime_pkg_dir = Path.home() / ".local" / "share" / "mime" / "packages"
        mime_pkg_dir.mkdir(parents=True, exist_ok=True)
        (mime_pkg_dir / "zt47-8085-sim.xml").write_text(
            '<?xml version="1.0" encoding="UTF-8"?>\n'
            '<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">\n'
            '  <mime-type type="text/x-asm">\n'
            "    <comment>Intel 8085 Assembly Source</comment>\n"
            '    <glob pattern="*.asm"/>\n'
            "  </mime-type>\n"
            "</mime-info>\n",
            encoding="utf-8",
        )
        if shutil.which("update-mime-database"):
            subprocess.run(
                ["update-mime-database", str(Path.home() / ".local" / "share" / "mime")],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )

    for cache_cmd in (
        ["gtk-update-icon-cache", "-f", "-t", str(prefix_final / "share" / "icons" / "hicolor")],
        ["update-desktop-database", "-q", str(prefix_final / "share" / "applications")],
    ):
        if shutil.which(cache_cmd[0]):
            subprocess.run(cache_cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    guide_file = prefix_final / "share" / "doc" / "gnusim8085" / "help" / "userguide.htm"
    progress_cb(1.0, "Installation complete!")
    result["ok"] = True
    result["binary"] = str(exec_bin)
    result["guide"] = str(guide_file) if guide_file.exists() else ""
    return result


# ===========================================================================
# GTK 3 Dark-Emerald Glassy Graphical Setup Wizard (Primary Linux GUI)
# ===========================================================================
def run_gtk_wizard(src_dir: Path, caller_dir: Path) -> int:
    import gi

    gi.require_version("Gtk", "3.0")
    from gi.repository import Gtk, Gdk, GdkPixbuf, GLib

    settings = Gtk.Settings.get_default()
    if settings:
        settings.set_property("gtk-application-prefer-dark-theme", True)

    css = b"""
    window {
        background-color: #05130d;
        color: #ecfdf5;
    }
    headerbar {
        background-image: linear-gradient(to right, #061810, #092419);
        border-bottom: 1px solid #184e35;
        color: #ecfdf5;
    }
    .sidebar {
        background-image: linear-gradient(to bottom, #071b12, #04100b);
        border-right: 1px solid #174932;
        padding: 22px 18px;
    }
    .glass-card {
        background-color: #092016;
        border: 1px solid #1b593c;
        border-radius: 14px;
        padding: 16px 18px;
    }
    .hero-title {
        font-size: 21px;
        font-weight: 800;
        color: #f0fdf4;
    }
    .section-title {
        font-size: 16px;
        font-weight: 700;
        color: #d1fae5;
    }
    .muted {
        color: #8ab8a3;
        font-size: 12.5px;
    }
    .step-active {
        background-color: #103b28;
        border: 1px solid #28865b;
        border-radius: 10px;
        padding: 9px 12px;
        color: #ecfdf5;
        font-weight: 700;
    }
    .step-idle {
        background-color: transparent;
        border: 1px solid transparent;
        border-radius: 10px;
        padding: 9px 12px;
        color: #6c9a85;
    }
    .step-done {
        background-color: #092419;
        border: 1px solid #184f36;
        border-radius: 10px;
        padding: 9px 12px;
        color: #6ee7b7;
    }
    entry, textview, textview text {
        background-color: #04110b;
        color: #d1fae5;
        border: 1px solid #1b593c;
        border-radius: 8px;
    }
    button.primary {
        background-image: linear-gradient(to bottom, #10b981, #059669);
        color: #ffffff;
        font-weight: 700;
        border-radius: 10px;
        padding: 9px 22px;
        border: 1px solid #34d399;
    }
    button.primary:disabled {
        background-image: none;
        background-color: #113224;
        color: #557d6b;
        border: 1px solid #194431;
    }
    button.ghost {
        background-image: none;
        background-color: #0b271b;
        color: #d1fae5;
        border-radius: 10px;
        padding: 9px 18px;
        border: 1px solid #1c583c;
    }
    progressbar trough {
        background-color: #04110b;
        border-radius: 8px;
        min-height: 12px;
    }
    progressbar progress {
        background-image: linear-gradient(to right, #059669, #34d399);
        border-radius: 8px;
        min-height: 12px;
    }
    """
    provider = Gtk.CssProvider()
    provider.load_from_data(css)
    Gtk.StyleContext.add_provider_for_screen(
        Gdk.Screen.get_default(), provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
    )

    win = Gtk.Window(title=f"{APP_TITLE} {APP_VERSION} — Setup")
    win.set_default_size(840, 560)
    win.set_position(Gtk.WindowPosition.CENTER)
    win.set_resizable(False)

    svg_path = src_dir / "pixmaps" / "gnusim8085.svg"
    png_path = src_dir / "pixmaps" / "gnusim8085.png"
    icon_file = svg_path if svg_path.exists() else png_path

    if icon_file.exists():
        try:
            win.set_icon_from_file(str(icon_file))
        except Exception:
            pass

    hbar = Gtk.HeaderBar()
    hbar.set_show_close_button(True)
    hbar.set_title(f"{APP_TITLE} Setup")
    hbar.set_subtitle(f"Version {APP_VERSION} • Linux ({platform.machine()})")
    win.set_titlebar(hbar)

    root_box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=0)
    win.add(root_box)

    # Sidebar (clean, no clutter info pills)
    sidebar = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
    sidebar.set_size_request(235, -1)
    sidebar.get_style_context().add_class("sidebar")

    brand_row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=12)
    if icon_file.exists():
        try:
            pb_small = GdkPixbuf.Pixbuf.new_from_file_at_scale(
                str(icon_file), 44, 44, True
            )
            brand_row.pack_start(Gtk.Image.new_from_pixbuf(pb_small), False, False, 0)
        except Exception:
            pass
    brand_txt = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2)
    b_name = Gtk.Label(label=APP_TITLE, xalign=0)
    b_name.get_style_context().add_class("section-title")
    b_ver = Gtk.Label(label=f"v{APP_VERSION} • Linux", xalign=0)
    b_ver.get_style_context().add_class("muted")
    brand_txt.pack_start(b_name, False, False, 0)
    brand_txt.pack_start(b_ver, False, False, 0)
    brand_row.pack_start(brand_txt, True, True, 0)
    sidebar.pack_start(brand_row, False, False, 6)

    step_titles = [
        "1.  Welcome & License",
        "2.  Install Options",
        "3.  Installing",
        "4.  Ready to Launch",
    ]
    step_labels = []
    for st_title in step_titles:
        lbl = Gtk.Label(label=st_title, xalign=0)
        lbl.get_style_context().add_class("step-idle")
        sidebar.pack_start(lbl, False, False, 0)
        step_labels.append(lbl)

    root_box.pack_start(sidebar, False, False, 0)

    # Right content area
    right_col = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=14)
    right_col.set_margin_top(22)
    right_col.set_margin_bottom(18)
    right_col.set_margin_start(24)
    right_col.set_margin_end(24)
    root_box.pack_start(right_col, True, True, 0)

    stack = Gtk.Stack()
    stack.set_transition_type(Gtk.StackTransitionType.SLIDE_LEFT_RIGHT)
    stack.set_transition_duration(180)
    right_col.pack_start(stack, True, True, 0)

    # ---------------- Page 0: Welcome & License ----------------
    p0 = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=14)
    hero_card = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=16)
    hero_card.get_style_context().add_class("glass-card")
    if icon_file.exists():
        try:
            pb_hero = GdkPixbuf.Pixbuf.new_from_file_at_scale(
                str(icon_file), 68, 68, True
            )
            hero_card.pack_start(Gtk.Image.new_from_pixbuf(pb_hero), False, False, 0)
        except Exception:
            pass
    hero_txt = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
    h_title = Gtk.Label(label=f"Welcome to {APP_TITLE}", xalign=0)
    h_title.get_style_context().add_class("hero-title")
    h_desc = Gtk.Label(
        label=(
            "Modern Intel 8085 Microprocessor Simulator, Macro Assembler, and Live Bus "
            "Debugger with dark-green highlights, 17 themes, and interactive offline HTML guide."
        ),
        xalign=0,
    )
    h_desc.set_line_wrap(True)
    h_desc.get_style_context().add_class("muted")
    hero_txt.pack_start(h_title, False, False, 0)
    hero_txt.pack_start(h_desc, False, False, 0)
    hero_card.pack_start(hero_txt, True, True, 0)
    p0.pack_start(hero_card, False, False, 0)

    lic_card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
    lic_card.get_style_context().add_class("glass-card")
    lic_hdr = Gtk.Label(label="GNU General Public License (GPL-2.0-or-later)", xalign=0)
    lic_hdr.get_style_context().add_class("section-title")
    lic_card.pack_start(lic_hdr, False, False, 0)

    lic_scroll = Gtk.ScrolledWindow()
    lic_scroll.set_min_content_height(185)
    lic_tv = Gtk.TextView()
    lic_tv.set_editable(False)
    lic_tv.set_wrap_mode(Gtk.WrapMode.WORD_CHAR)
    lic_tv.set_left_margin(10)
    lic_tv.set_right_margin(10)
    lic_tv.set_top_margin(8)
    copying_file = src_dir / "COPYING"
    lic_text = (
        copying_file.read_text(encoding="utf-8", errors="ignore")
        if copying_file.exists()
        else "GNU General Public License v2.0 or later."
    )
    lic_tv.get_buffer().set_text(lic_text)
    lic_scroll.add(lic_tv)
    lic_card.pack_start(lic_scroll, True, True, 0)

    chk_accept = Gtk.CheckButton(
        label="I accept the terms of the GNU General Public License (GPL-2.0+)"
    )
    chk_accept.set_active(True)
    lic_card.pack_start(chk_accept, False, False, 0)
    p0.pack_start(lic_card, True, True, 0)
    stack.add_named(p0, "p0")

    # ---------------- Page 1: Install Options ----------------
    p1 = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
    scope_card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
    scope_card.get_style_context().add_class("glass-card")
    sc_hdr = Gtk.Label(label="Installation Mode & Destination", xalign=0)
    sc_hdr.get_style_context().add_class("section-title")
    scope_card.pack_start(sc_hdr, False, False, 0)

    fam = detect_pkg_family()
    pkg_badge = ".deb" if fam == "deb" else (".rpm" if fam == "rpm" else ".deb / .rpm")
    rb_user = Gtk.RadioButton.new_with_label_from_widget(
        None, "Current User (~/.local) — Fast install without root privileges"
    )
    rb_pkg = Gtk.RadioButton.new_with_label_from_widget(
        rb_user,
        f"System-Wide Native Package ({pkg_badge}) — Build & install native distro package",
    )
    scope_card.pack_start(rb_user, False, False, 0)
    scope_card.pack_start(rb_pkg, False, False, 0)

    path_row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
    ent_prefix = Gtk.Entry()
    ent_prefix.set_text(str(Path.home() / ".local"))
    btn_browse = Gtk.Button(label="Browse...")
    btn_browse.get_style_context().add_class("ghost")
    path_row.pack_start(ent_prefix, True, True, 0)
    path_row.pack_start(btn_browse, False, False, 0)
    scope_card.pack_start(path_row, False, False, 2)

    lbl_disk = Gtk.Label(label="", xalign=0)
    lbl_disk.get_style_context().add_class("muted")
    scope_card.pack_start(lbl_disk, False, False, 0)
    p1.pack_start(scope_card, False, False, 0)

    def refresh_disk_label(*_args):
        target = "/usr" if rb_pkg.get_active() else ent_prefix.get_text().strip()
        free_b = detect_free_space(target or str(Path.home()))
        lbl_disk.set_text(
            f"Required space: ~18.5 MB   •   Available on target volume: {human_bytes(free_b)}"
        )
        ent_prefix.set_sensitive(rb_user.get_active())
        btn_browse.set_sensitive(rb_user.get_active())

    def on_browse(_btn):
        dlg = Gtk.FileChooserDialog(
            title="Choose Installation Prefix",
            parent=win,
            action=Gtk.FileChooserAction.SELECT_FOLDER,
        )
        dlg.add_buttons(
            Gtk.STOCK_CANCEL,
            Gtk.ResponseType.CANCEL,
            Gtk.STOCK_OPEN,
            Gtk.ResponseType.OK,
        )
        if dlg.run() == Gtk.ResponseType.OK:
            ent_prefix.set_text(dlg.get_filename())
        dlg.destroy()
        refresh_disk_label()

    btn_browse.connect("clicked", on_browse)
    rb_user.connect("toggled", refresh_disk_label)
    ent_prefix.connect("changed", refresh_disk_label)
    refresh_disk_label()

    opt_card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
    opt_card.get_style_context().add_class("glass-card")
    op_hdr = Gtk.Label(label="Desktop Integration", xalign=0)
    op_hdr.get_style_context().add_class("section-title")
    opt_card.pack_start(op_hdr, False, False, 0)

    chk_menu = Gtk.CheckButton(label="Create Application Menu Launcher")
    chk_menu.set_active(True)
    chk_desk = Gtk.CheckButton(label="Create Desktop Shortcut")
    chk_desk.set_active(True)
    chk_mime = Gtk.CheckButton(label="Associate .asm 8085 Assembly Source Files")
    chk_mime.set_active(True)
    chk_deps = Gtk.CheckButton(
        label="Automatically install missing GTK3 build packages if needed"
    )
    chk_deps.set_active(True)

    for c in (chk_menu, chk_desk, chk_mime, chk_deps):
        opt_card.pack_start(c, False, False, 0)
    p1.pack_start(opt_card, True, True, 0)
    stack.add_named(p1, "p1")

    # ---------------- Page 2: Installing ----------------
    p2 = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
    prog_card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
    prog_card.get_style_context().add_class("glass-card")
    lbl_prog_title = Gtk.Label(label="Installing ZT47-8085-Sim...", xalign=0)
    lbl_prog_title.get_style_context().add_class("section-title")
    lbl_prog_step = Gtk.Label(label="Preparing build environment...", xalign=0)
    lbl_prog_step.get_style_context().add_class("muted")
    pbar = Gtk.ProgressBar()
    prog_card.pack_start(lbl_prog_title, False, False, 0)
    prog_card.pack_start(lbl_prog_step, False, False, 0)
    prog_card.pack_start(pbar, False, False, 2)
    p2.pack_start(prog_card, False, False, 0)

    log_card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
    log_card.get_style_context().add_class("glass-card")
    log_scroll = Gtk.ScrolledWindow()
    log_scroll.set_min_content_height(250)
    log_tv = Gtk.TextView()
    log_tv.set_editable(False)
    log_tv.set_monospace(True)
    log_tv.set_left_margin(8)
    log_tv.set_top_margin(6)
    log_scroll.add(log_tv)
    log_card.pack_start(log_scroll, True, True, 0)
    p2.pack_start(log_card, True, True, 0)
    stack.add_named(p2, "p2")

    # ---------------- Page 3: Finish ----------------
    p3 = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=14)
    fin_card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
    fin_card.get_style_context().add_class("glass-card")
    lbl_fin_title = Gtk.Label(label=f"{APP_TITLE} is Ready!", xalign=0)
    lbl_fin_title.get_style_context().add_class("hero-title")
    lbl_fin_summary = Gtk.Label(label="", xalign=0)
    lbl_fin_summary.set_line_wrap(True)
    lbl_fin_summary.get_style_context().add_class("muted")
    fin_card.pack_start(lbl_fin_title, False, False, 0)
    fin_card.pack_start(lbl_fin_summary, False, False, 0)
    p3.pack_start(fin_card, False, False, 0)

    act_card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
    act_card.get_style_context().add_class("glass-card")
    chk_launch = Gtk.CheckButton(label="Launch ZT47-8085-Sim immediately")
    chk_launch.set_active(True)
    chk_guide = Gtk.CheckButton(label="Open HTML User Guide & Full Options Tour")
    chk_guide.set_active(False)
    act_card.pack_start(chk_launch, False, False, 0)
    act_card.pack_start(chk_guide, False, False, 0)
    p3.pack_start(act_card, False, False, 0)
    stack.add_named(p3, "p3")

    # Navigation footer
    nav_row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10)
    btn_back = Gtk.Button(label="Back")
    btn_back.get_style_context().add_class("ghost")
    btn_cancel = Gtk.Button(label="Cancel")
    btn_cancel.get_style_context().add_class("ghost")
    btn_next = Gtk.Button(label="Continue")
    btn_next.get_style_context().add_class("primary")

    nav_row.pack_start(btn_cancel, False, False, 0)
    nav_row.pack_end(btn_next, False, False, 0)
    nav_row.pack_end(btn_back, False, False, 0)
    right_col.pack_start(nav_row, False, False, 0)

    state = {"step": 0, "result": {}}

    def update_sidebar(idx: int):
        state["step"] = idx
        for i, lbl in enumerate(step_labels):
            ctx = lbl.get_style_context()
            for cls in ("step-active", "step-idle", "step-done"):
                ctx.remove_class(cls)
            if i < idx:
                ctx.add_class("step-done")
            elif i == idx:
                ctx.add_class("step-active")
            else:
                ctx.add_class("step-idle")

        stack.set_visible_child_name(f"p{idx}")
        if idx == 0:
            btn_back.set_visible(False)
            btn_cancel.set_visible(True)
            btn_next.set_label("Continue")
            btn_next.set_sensitive(chk_accept.get_active())
        elif idx == 1:
            btn_back.set_visible(True)
            btn_cancel.set_visible(True)
            btn_next.set_label("Install Now")
            btn_next.set_sensitive(True)
        elif idx == 2:
            btn_back.set_visible(False)
            btn_cancel.set_sensitive(False)
            btn_next.set_sensitive(False)
            btn_next.set_label("Installing...")
        elif idx == 3:
            btn_back.set_visible(False)
            btn_cancel.set_visible(False)
            btn_next.set_sensitive(True)
            sync_finish_label()

    def sync_finish_label(*_args):
        if state["step"] == 3:
            if chk_launch.get_active() or chk_guide.get_active():
                btn_next.set_label("Finish & Launch")
            else:
                btn_next.set_label("Finish")

    chk_launch.connect("toggled", sync_finish_label)
    chk_guide.connect("toggled", sync_finish_label)
    chk_accept.connect(
        "toggled",
        lambda b: btn_next.set_sensitive(b.get_active()) if state["step"] == 0 else None,
    )

    def append_log_ui(line: str):
        buf = log_tv.get_buffer()
        end_it = buf.get_end_iter()
        buf.insert(end_it, line + "\n")
        adj = log_scroll.get_vadjustment()
        adj.set_value(adj.get_upper())
        return False

    def set_prog_ui(frac: float, msg: str):
        pbar.set_fraction(max(0.0, min(1.0, frac)))
        lbl_prog_step.set_text(msg)
        return False

    def on_install_finished(res: dict):
        state["result"] = res
        if not res.get("ok"):
            lbl_prog_title.set_text("Installation Encountered an Error")
            lbl_prog_step.set_text(res.get("error", "Unknown error"))
            btn_cancel.set_sensitive(True)
            btn_cancel.set_label("Close")
            btn_back.set_visible(True)
            return False

        lines = [f"Installed executable: {res.get('binary')}"]
        if res.get("packages"):
            lines.append("Generated native packages: " + ", ".join(res["packages"]))
        if res.get("uninstaller"):
            lines.append(f"Uninstaller command: {res['uninstaller']}")
        lines.append("Press F1 inside ZT47-8085-Sim anytime to open the HTML User Guide.")
        lbl_fin_summary.set_text("\n".join(lines))
        update_sidebar(3)
        return False

    def start_install_worker():
        mode = "package" if rb_pkg.get_active() else "user"
        prefix = Path(ent_prefix.get_text().strip() or str(Path.home() / ".local"))
        c_menu = chk_menu.get_active()
        c_desk = chk_desk.get_active()
        c_mime = chk_mime.get_active()
        c_deps = chk_deps.get_active()

        def worker():
            res = perform_installation(
                src_dir=src_dir,
                caller_dir=caller_dir,
                mode=mode,
                install_prefix=prefix,
                create_menu=c_menu,
                create_desktop=c_desk,
                register_mime=c_mime,
                auto_deps=c_deps,
                progress_cb=lambda f, m: GLib.idle_add(set_prog_ui, f, m),
                log_cb=lambda ln: GLib.idle_add(append_log_ui, ln),
            )
            GLib.idle_add(on_install_finished, res)

        threading.Thread(target=worker, daemon=True).start()

    def on_next(_btn):
        idx = state["step"]
        if idx == 0:
            update_sidebar(1)
        elif idx == 1:
            update_sidebar(2)
            start_install_worker()
        elif idx == 3:
            res = state["result"]
            if chk_guide.get_active() and res.get("guide"):
                webbrowser.open(Path(res["guide"]).as_uri())
            if chk_launch.get_active() and res.get("binary"):
                subprocess.Popen([res["binary"]], start_new_session=True)
            Gtk.main_quit()

    btn_next.connect("clicked", on_next)
    btn_back.connect("clicked", lambda *_: update_sidebar(max(0, state["step"] - 1)))
    btn_cancel.connect("clicked", lambda *_: Gtk.main_quit())
    win.connect("destroy", Gtk.main_quit)

    update_sidebar(0)
    win.show_all()
    update_sidebar(0)
    Gtk.main()
    return 0


# ===========================================================================
# Tkinter Dark-Emerald Fallback GUI (When python3-gi is not installed)
# ===========================================================================
def run_tk_wizard(src_dir: Path, caller_dir: Path) -> int:
    import tkinter as tk
    from tkinter import filedialog, ttk

    root = tk.Tk()
    root.title(f"{APP_TITLE} {APP_VERSION} — Setup")
    root.geometry("820x530")
    root.configure(bg="#05130d")
    root.resizable(False, False)

    png_path = src_dir / "pixmaps" / "gnusim8085.png"
    logo_img = None
    if png_path.exists():
        try:
            raw = tk.PhotoImage(file=str(png_path))
            factor = max(1, raw.width() // 56)
            logo_img = raw.subsample(factor, factor)
            root.iconphoto(True, raw)
        except Exception:
            pass

    sidebar = tk.Frame(root, bg="#071b12", width=220, padx=16, pady=20)
    sidebar.pack(side="left", fill="y")
    sidebar.pack_propagate(False)

    if logo_img is not None:
        tk.Label(sidebar, image=logo_img, bg="#071b12").pack(anchor="w", pady=(0, 6))
    tk.Label(
        sidebar, text=APP_TITLE, bg="#071b12", fg="#ecfdf5", font=("Sans", 13, "bold")
    ).pack(anchor="w")
    tk.Label(
        sidebar,
        text=f"v{APP_VERSION} • Linux",
        bg="#071b12",
        fg="#8ab8a3",
        font=("Sans", 9),
    ).pack(anchor="w", pady=(0, 18))

    step_names = [
        "1. Welcome & License",
        "2. Install Options",
        "3. Installing",
        "4. Ready to Launch",
    ]
    step_lbls = []
    for s in step_names:
        l = tk.Label(
            sidebar,
            text=s,
            bg="#071b12",
            fg="#6c9a85",
            font=("Sans", 10, "bold"),
            padx=10,
            pady=8,
            anchor="w",
        )
        l.pack(fill="x", pady=3)
        step_lbls.append(l)

    main = tk.Frame(root, bg="#05130d", padx=24, pady=20)
    main.pack(side="right", fill="both", expand=True)

    content = tk.Frame(main, bg="#05130d")
    content.pack(fill="both", expand=True)

    footer = tk.Frame(main, bg="#05130d")
    footer.pack(fill="x", pady=(12, 0))

    var_accept = tk.BooleanVar(value=True)
    var_mode = tk.StringVar(value="user")
    var_prefix = tk.StringVar(value=str(Path.home() / ".local"))
    var_menu = tk.BooleanVar(value=True)
    var_desk = tk.BooleanVar(value=True)
    var_mime = tk.BooleanVar(value=True)
    var_deps = tk.BooleanVar(value=True)
    var_launch = tk.BooleanVar(value=True)
    var_guide = tk.BooleanVar(value=False)

    state = {"step": 0, "res": {}}

    btn_cancel = tk.Button(
        footer,
        text="Cancel",
        bg="#0b271b",
        fg="#d1fae5",
        relief="flat",
        padx=16,
        pady=7,
        command=root.destroy,
    )
    btn_cancel.pack(side="left")
    btn_next = tk.Button(
        footer,
        text="Continue",
        bg="#0e9f6e",
        fg="#ffffff",
        activebackground="#10b981",
        relief="flat",
        font=("Sans", 10, "bold"),
        padx=20,
        pady=7,
    )
    btn_next.pack(side="right")
    btn_back = tk.Button(
        footer,
        text="Back",
        bg="#0b271b",
        fg="#d1fae5",
        relief="flat",
        padx=16,
        pady=7,
    )
    btn_back.pack(side="right", padx=8)

    def render_step(idx: int):
        state["step"] = idx
        for w in content.winfo_children():
            w.destroy()
        for i, l in enumerate(step_lbls):
            if i == idx:
                l.configure(bg="#103b28", fg="#ecfdf5")
            elif i < idx:
                l.configure(bg="#092419", fg="#6ee7b7")
            else:
                l.configure(bg="#071b12", fg="#6c9a85")

        if idx == 0:
            btn_back.pack_forget()
            btn_next.configure(
                text="Continue", state="normal" if var_accept.get() else "disabled"
            )
            card = tk.Frame(content, bg="#092016", padx=16, pady=14)
            card.pack(fill="x", pady=(0, 12))
            tk.Label(
                card,
                text=f"Welcome to {APP_TITLE}",
                bg="#092016",
                fg="#f0fdf4",
                font=("Sans", 16, "bold"),
            ).pack(anchor="w")
            tk.Label(
                card,
                text="Modern Intel 8085 Simulator, Assembler & Debugger with 17 themes and HTML guide.",
                bg="#092016",
                fg="#8ab8a3",
                wraplength=510,
                justify="left",
            ).pack(anchor="w", pady=(4, 0))

            lcard = tk.Frame(content, bg="#092016", padx=16, pady=12)
            lcard.pack(fill="both", expand=True)
            txt = tk.Text(
                lcard,
                height=11,
                bg="#04110b",
                fg="#d1fae5",
                relief="flat",
                wrap="word",
            )
            copying = src_dir / "COPYING"
            txt.insert(
                "1.0",
                copying.read_text(encoding="utf-8", errors="ignore")
                if copying.exists()
                else "GNU GPL v2.0+",
            )
            txt.configure(state="disabled")
            txt.pack(fill="both", expand=True, pady=(0, 8))
            tk.Checkbutton(
                lcard,
                text="I accept the GNU General Public License (GPL-2.0+)",
                variable=var_accept,
                bg="#092016",
                fg="#ecfdf5",
                selectcolor="#04110b",
                activebackground="#092016",
                command=lambda: btn_next.configure(
                    state="normal" if var_accept.get() else "disabled"
                ),
            ).pack(anchor="w")

        elif idx == 1:
            btn_back.pack(side="right", padx=8)
            btn_next.configure(text="Install Now", state="normal")
            sc = tk.Frame(content, bg="#092016", padx=16, pady=12)
            sc.pack(fill="x", pady=(0, 12))
            tk.Label(
                sc,
                text="Installation Mode",
                bg="#092016",
                fg="#d1fae5",
                font=("Sans", 12, "bold"),
            ).pack(anchor="w", pady=(0, 6))
            tk.Radiobutton(
                sc,
                text="Current User (~/.local) — No root required",
                variable=var_mode,
                value="user",
                bg="#092016",
                fg="#ecfdf5",
                selectcolor="#04110b",
            ).pack(anchor="w")
            tk.Radiobutton(
                sc,
                text="System-Wide Native Package (.deb / .rpm) — Build & install distro package",
                variable=var_mode,
                value="package",
                bg="#092016",
                fg="#ecfdf5",
                selectcolor="#04110b",
            ).pack(anchor="w")
            prow = tk.Frame(sc, bg="#092016")
            prow.pack(fill="x", pady=6)
            tk.Entry(
                prow, textvariable=var_prefix, bg="#04110b", fg="#ecfdf5", relief="flat"
            ).pack(side="left", fill="x", expand=True, ipady=4)
            tk.Button(
                prow,
                text="Browse...",
                bg="#0b271b",
                fg="#d1fae5",
                relief="flat",
                command=lambda: var_prefix.set(
                    filedialog.askdirectory() or var_prefix.get()
                ),
            ).pack(side="left", padx=(6, 0))
            free_b = detect_free_space(var_prefix.get())
            tk.Label(
                sc,
                text=f"Required: ~18.5 MB  •  Available: {human_bytes(free_b)}",
                bg="#092016",
                fg="#8ab8a3",
            ).pack(anchor="w")

            oc = tk.Frame(content, bg="#092016", padx=16, pady=12)
            oc.pack(fill="both", expand=True)
            for label_t, var_b in (
                ("Create Application Menu Launcher", var_menu),
                ("Create Desktop Shortcut", var_desk),
                ("Associate .asm Assembly Files", var_mime),
                ("Auto-install missing GTK3 build packages if needed", var_deps),
            ):
                tk.Checkbutton(
                    oc,
                    text=label_t,
                    variable=var_b,
                    bg="#092016",
                    fg="#ecfdf5",
                    selectcolor="#04110b",
                ).pack(anchor="w", pady=2)

        elif idx == 2:
            btn_back.pack_forget()
            btn_cancel.configure(state="disabled")
            btn_next.configure(text="Installing...", state="disabled")
            pc = tk.Frame(content, bg="#092016", padx=16, pady=14)
            pc.pack(fill="both", expand=True)
            lbl_st = tk.Label(
                pc, text="Preparing build...", bg="#092016", fg="#d1fae5"
            )
            lbl_st.pack(anchor="w")
            pb = ttk.Progressbar(pc, maximum=100)
            pb.pack(fill="x", pady=8)
            log_t = tk.Text(pc, bg="#04110b", fg="#a7f3d0", relief="flat", height=14)
            log_t.pack(fill="both", expand=True)

            def wk():
                res = perform_installation(
                    src_dir=src_dir,
                    caller_dir=caller_dir,
                    mode=var_mode.get(),
                    install_prefix=Path(var_prefix.get()),
                    create_menu=var_menu.get(),
                    create_desktop=var_desk.get(),
                    register_mime=var_mime.get(),
                    auto_deps=var_deps.get(),
                    progress_cb=lambda f, m: root.after(
                        0,
                        lambda: (
                            pb.configure(value=int(f * 100)),
                            lbl_st.configure(text=m),
                        ),
                    ),
                    log_cb=lambda ln: root.after(
                        0, lambda: (log_t.insert("end", ln + "\n"), log_t.see("end"))
                    ),
                )
                state["res"] = res
                root.after(
                    0,
                    lambda: render_step(3)
                    if res.get("ok")
                    else (
                        lbl_st.configure(text="Error: " + res.get("error", "")),
                        btn_cancel.configure(state="normal", text="Close"),
                    ),
                )

            threading.Thread(target=wk, daemon=True).start()

        elif idx == 3:
            btn_cancel.pack_forget()
            res = state["res"]
            fc = tk.Frame(content, bg="#092016", padx=16, pady=16)
            fc.pack(fill="x", pady=(0, 12))
            tk.Label(
                fc,
                text=f"{APP_TITLE} is Ready!",
                bg="#092016",
                fg="#f0fdf4",
                font=("Sans", 16, "bold"),
            ).pack(anchor="w")
            tk.Label(
                fc,
                text=f"Executable: {res.get('binary', '')}",
                bg="#092016",
                fg="#8ab8a3",
                wraplength=500,
                justify="left",
            ).pack(anchor="w", pady=(6, 0))

            ac = tk.Frame(content, bg="#092016", padx=16, pady=14)
            ac.pack(fill="x")

            def upd_btn():
                btn_next.configure(
                    text="Finish & Launch"
                    if (var_launch.get() or var_guide.get())
                    else "Finish",
                    state="normal",
                )

            tk.Checkbutton(
                ac,
                text="Launch ZT47-8085-Sim immediately",
                variable=var_launch,
                bg="#092016",
                fg="#ecfdf5",
                selectcolor="#04110b",
                command=upd_btn,
            ).pack(anchor="w", pady=3)
            tk.Checkbutton(
                ac,
                text="Open HTML User Guide & Full Options Tour",
                variable=var_guide,
                bg="#092016",
                fg="#ecfdf5",
                selectcolor="#04110b",
                command=upd_btn,
            ).pack(anchor="w", pady=3)
            upd_btn()

    def on_next():
        s = state["step"]
        if s == 0:
            render_step(1)
        elif s == 1:
            render_step(2)
        elif s == 3:
            res = state["res"]
            if var_guide.get() and res.get("guide"):
                webbrowser.open(Path(res["guide"]).as_uri())
            if var_launch.get() and res.get("binary"):
                subprocess.Popen([res["binary"]], start_new_session=True)
            root.destroy()

    btn_next.configure(command=on_next)
    btn_back.configure(command=lambda: render_step(max(0, state["step"] - 1)))
    render_step(0)
    root.mainloop()
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=f"{APP_TITLE} Linux Installer")
    parser.add_argument("--src", required=True, help="Extracted payload source root")
    parser.add_argument("--caller-dir", default=os.getcwd(), help="Caller working dir")
    parser.add_argument("--silent", action="store_true", help="Non-interactive install")
    parser.add_argument(
        "--prefix",
        default=str(Path.home() / ".local"),
        help="Target prefix for --silent mode",
    )
    parser.add_argument(
        "--build-packages",
        action="store_true",
        help="Build native .deb and .rpm packages into caller directory",
    )
    parser.add_argument(
        "--install-deps",
        action="store_true",
        help="Auto-install GTK3 build dependencies if missing",
    )
    args, _unknown = parser.parse_known_args()

    src_dir = Path(args.src).resolve()
    caller_dir = Path(args.caller_dir).resolve()

    if args.build_packages:
        if args.install_deps and check_missing_build_tools():
            install_linux_deps(print)
        pkg_script = src_dir / "installer" / "linux" / "build-linux-packages.sh"
        os.chmod(pkg_script, 0o755)
        rc = subprocess.call(["bash", str(pkg_script)], cwd=str(src_dir))
        if rc == 0 and (src_dir / "dist").is_dir():
            for p in (src_dir / "dist").iterdir():
                if p.suffix in (".deb", ".rpm"):
                    dest = caller_dir / p.name
                    shutil.copy2(p, dest)
                    print(f"==> Exported package: {dest}")
        return rc

    has_display = bool(
        os.environ.get("DISPLAY") or os.environ.get("WAYLAND_DISPLAY")
    )
    if args.silent or not has_display:
        res = perform_installation(
            src_dir=src_dir,
            caller_dir=caller_dir,
            mode="user",
            install_prefix=Path(args.prefix),
            create_menu=True,
            create_desktop=True,
            register_mime=True,
            auto_deps=args.install_deps,
            progress_cb=lambda f, m: print(f"[{int(f*100):3d}%] {m}"),
            log_cb=print,
        )
        if not res.get("ok"):
            print("ERROR:", res.get("error"), file=sys.stderr)
            return 1
        print(f"Successfully installed {APP_TITLE} -> {res.get('binary')}")
        return 0

    try:
        import gi

        gi.require_version("Gtk", "3.0")
        return run_gtk_wizard(src_dir, caller_dir)
    except Exception:
        return run_tk_wizard(src_dir, caller_dir)


if __name__ == "__main__":
    sys.exit(main())
