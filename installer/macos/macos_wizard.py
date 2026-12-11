#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""
ZT47-8085-Sim — Dark-Emerald Graphical Setup Wizard & Packager for macOS
Supports:
  - Apple Silicon (arm64 /opt/homebrew) & Intel (x86_64 /usr/local)
  - Dark-Emerald Graphical 4-Step Setup Wizard (Tkinter / PyGObject GTK3 / Native Cocoa osascript fallback)
  - Installs standalone ZT47-8085-Sim.app to /Applications or ~/Applications
  - Optional one-click export of native macOS .pkg Setup Wizard & .dmg Disk Image
  - Dedicated Uninstaller (Uninstall ZT47-8085-Sim.command)
"""

import argparse
import os
import platform
import shutil
import subprocess
import sys
import threading
import webbrowser
from pathlib import Path

APP_TITLE = "ZT47-8085-Sim"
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


def find_brew() -> str:
    for candidate in (
        shutil.which("brew"),
        "/opt/homebrew/bin/brew",
        "/usr/local/bin/brew",
    ):
        if candidate and Path(candidate).is_file():
            return str(candidate)
    return ""


def setup_brew_env() -> str:
    brew = find_brew()
    prefix = "/opt/homebrew" if Path("/opt/homebrew").is_dir() else "/usr/local"
    if brew:
        try:
            out = subprocess.check_output([brew, "--prefix"], text=True).strip()
            if out:
                prefix = out
        except Exception:
            pass
    extra_paths = [f"{prefix}/bin", f"{prefix}/opt/gettext/bin"]
    os.environ["PATH"] = ":".join(extra_paths) + ":" + os.environ.get("PATH", "")
    pkg_cfg = f"{prefix}/lib/pkgconfig:{prefix}/share/pkgconfig"
    if os.environ.get("PKG_CONFIG_PATH"):
        pkg_cfg += ":" + os.environ["PKG_CONFIG_PATH"]
    os.environ["PKG_CONFIG_PATH"] = pkg_cfg
    return prefix


def check_macos_deps() -> list:
    setup_brew_env()
    missing = []
    for tool in ("meson", "ninja", "pkg-config", "clang"):
        if not shutil.which(tool):
            missing.append(tool)
    if shutil.which("pkg-config"):
        for pc in ("gtk+-3.0", "gtksourceview-3.0"):
            if (
                subprocess.run(
                    ["pkg-config", "--exists", pc],
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                ).returncode
                != 0
            ):
                missing.append(pc)
    return missing


def install_brew_deps(log_cb) -> bool:
    brew = find_brew()
    if not brew:
        log_cb(
            "Homebrew was not found. Install Homebrew from https://brew.sh first, "
            "or use the prebuilt ZT47-8085-Sim .pkg / .dmg installer."
        )
        return False
    cmd = [
        brew,
        "install",
        "meson",
        "ninja",
        "pkg-config",
        "gettext",
        "gtk+3",
        "gtksourceview3",
        "librsvg",
        "adwaita-icon-theme",
        "dylibbundler",
    ]
    log_cb("Installing GTK3 & GtkSourceView3 via Homebrew...")
    proc = subprocess.Popen(
        cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True
    )
    assert proc.stdout is not None
    for line in proc.stdout:
        log_cb(line.rstrip())
    ok = proc.wait() == 0
    setup_brew_env()
    return ok


MACOS_UNINSTALLER_SH = """#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
set -e
APP_PATH=__APP_QUOTED__
DESK_LINK="$HOME/Desktop/ZT47-8085-Sim.app"

if [ -t 0 ] && [ -z "${ZT47_AUTO_YES:-}" ]; then
  osascript -e 'display dialog "Uninstall ZT47-8085-Sim.app and remove shortcuts?" buttons {"Cancel", "Uninstall"} default button "Uninstall" with title "Uninstall ZT47-8085-Sim"' >/dev/null 2>&1 || exit 0
fi

rm -rf "$APP_PATH" "$DESK_LINK" "$HOME/.config/gnusim8085"
rm -f "$0"
osascript -e 'display dialog "ZT47-8085-Sim has been cleanly uninstalled." buttons {"Finish"} default button "Finish" with title "ZT47-8085-Sim Uninstalled"' >/dev/null 2>&1 || echo "ZT47-8085-Sim uninstalled."
"""


def perform_macos_install(
    src_dir: Path,
    caller_dir: Path,
    apps_dir: Path,
    create_desktop_alias: bool,
    export_pkg_dmg: bool,
    auto_deps: bool,
    progress_cb,
    log_cb,
) -> dict:
    res = {
        "ok": False,
        "app_bundle": "",
        "guide": "",
        "exported": [],
        "uninstaller": "",
        "error": "",
    }

    progress_cb(0.08, "Checking macOS Xcode CLI & GTK3 build tools...")
    missing = check_macos_deps()
    if missing:
        log_cb(f"Missing build tools/libraries: {', '.join(missing)}")
        if auto_deps:
            progress_cb(0.16, "Installing GTK3 packages via Homebrew...")
            if not install_brew_deps(log_cb):
                res["error"] = (
                    "Failed to install GTK3 dependencies via Homebrew. "
                    "Ensure Homebrew (https://brew.sh) is installed."
                )
                return res
            missing = check_macos_deps()
        if missing:
            res["error"] = f"Missing required build packages: {', '.join(missing)}"
            return res

    progress_cb(0.32, "Building standalone ZT47-8085-Sim.app, .pkg & .dmg...")
    pkg_script = src_dir / "installer" / "macos" / "build-macos-packages.sh"
    os.chmod(pkg_script, 0o755)

    if export_pkg_dmg:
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
            res["error"] = "macOS .app / .pkg / .dmg packaging failed."
            return res

        built_dist = src_dir / "dist"
        if built_dist.is_dir():
            for f in sorted(built_dist.iterdir()):
                if f.suffix in (".pkg", ".dmg"):
                    dest = caller_dir / f.name
                    shutil.copy2(f, dest)
                    res["exported"].append(str(dest))
                    log_cb(f"Exported installer: {dest}")

    # Assemble standalone .app directly into target Applications folder
    brew_prefix = setup_brew_env()
    apps_dir = apps_dir.expanduser().resolve()
    apps_dir.mkdir(parents=True, exist_ok=True)
    target_app = apps_dir / f"{APP_TITLE}.app"
    if target_app.exists():
        shutil.rmtree(target_app, ignore_errors=True)

    contents = target_app / "Contents"
    macos_bin = contents / "MacOS"
    res_dir = contents / "Resources"
    libs_dir = contents / "libs"
    build_dir = src_dir / "build-macos-app"

    progress_cb(0.55, f"Compiling {APP_TITLE}.app ({platform.machine()})...")
    p_setup = subprocess.Popen(
        [
            "meson",
            "setup",
            str(build_dir),
            str(src_dir),
            f"--prefix={res_dir}",
            f"--bindir={macos_bin}",
            f"--datadir={res_dir / 'share'}",
            f"--localedir={res_dir / 'share' / 'locale'}",
            "--buildtype=release",
        ],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    assert p_setup.stdout is not None
    for line in p_setup.stdout:
        log_cb(line.rstrip())
    if p_setup.wait() != 0:
        res["error"] = "Meson configuration failed on macOS."
        return res

    p_build = subprocess.Popen(
        ["ninja", "-C", str(build_dir), "install"],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    assert p_build.stdout is not None
    for line in p_build.stdout:
        log_cb(line.rstrip())
    if p_build.wait() != 0:
        res["error"] = "Compilation of ZT47-8085-Sim.app failed."
        return res

    progress_cb(0.80, "Bundling Retina .icns icon, themes & GTK3 runtime...")
    plist_tpl = (src_dir / "macos" / "Info.plist.in").read_text(encoding="utf-8")
    plist_out = (
        plist_tpl.replace("@PACKAGE@", "gnusim8085")
        .replace("@VERSION@", APP_VERSION)
        .replace(
            "@COPYRIGHT_STRING@",
            "Copyright (C) 2003-2026 GNUSim8085 &amp; ZT47 Contributors (GPL-2.0+)",
        )
    )
    (contents / "Info.plist").write_text(plist_out, encoding="utf-8")

    shutil.copy2(src_dir / "macos" / "gnusim8085.sh", macos_bin / "gnusim8085.sh")
    (macos_bin / "gnusim8085.sh").chmod(0o755)
    (macos_bin / "gnusim8085").chmod(0o755)
    shutil.copy2(src_dir / "pixmaps" / "gnusim8085.icns", res_dir / "gnusim8085.icns")

    schemas_dst = res_dir / "share" / "glib-2.0" / "schemas"
    schemas_dst.mkdir(parents=True, exist_ok=True)
    libs_dir.mkdir(parents=True, exist_ok=True)

    brew_schemas = Path(brew_prefix) / "share" / "glib-2.0" / "schemas"
    if brew_schemas.is_dir():
        for xml in brew_schemas.glob("*.xml"):
            shutil.copy2(xml, schemas_dst / xml.name)
        if shutil.which("glib-compile-schemas"):
            subprocess.run(["glib-compile-schemas", str(schemas_dst)], check=False)

    for rel_share in ("gtksourceview-3.0", "icons/Adwaita"):
        src_sh = Path(brew_prefix) / "share" / rel_share
        dst_sh = res_dir / "share" / rel_share
        if src_sh.is_dir() and not dst_sh.exists():
            dst_sh.parent.mkdir(parents=True, exist_ok=True)
            shutil.copytree(src_sh, dst_sh)

    if shutil.which("dylibbundler"):
        subprocess.run(
            [
                "dylibbundler",
                "-od",
                "-b",
                "-x",
                str(macos_bin / "gnusim8085"),
                "-d",
                str(libs_dir),
                "-p",
                "@executable_path/../libs/",
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        )

    if shutil.which("codesign"):
        subprocess.run(
            ["codesign", "--force", "--deep", "--sign", "-", str(target_app)],
            check=False,
        )

    if create_desktop_alias:
        desk_link = Path.home() / "Desktop" / f"{APP_TITLE}.app"
        if desk_link.exists() or desk_link.is_symlink():
            try:
                desk_link.unlink()
            except OSError:
                pass
        try:
            desk_link.symlink_to(target_app)
        except OSError:
            pass

    uninst_cmd = apps_dir / f"Uninstall {APP_TITLE}.command"
    uninst_cmd.write_text(
        MACOS_UNINSTALLER_SH.replace("__APP_QUOTED__", repr(str(target_app))),
        encoding="utf-8",
    )
    uninst_cmd.chmod(0o755)

    guide_file = res_dir / "share" / "doc" / "gnusim8085" / "help" / "userguide.htm"
    progress_cb(1.0, "ZT47-8085-Sim.app is installed and ready!")
    res["ok"] = True
    res["app_bundle"] = str(target_app)
    res["guide"] = str(guide_file) if guide_file.exists() else ""
    res["uninstaller"] = str(uninst_cmd)
    return res


# ===========================================================================
# Dark-Emerald Tkinter Graphical Setup Wizard (macOS Desktop Window)
# ===========================================================================
def run_macos_tk_wizard(src_dir: Path, caller_dir: Path) -> int:
    import tkinter as tk
    from tkinter import ttk

    root = tk.Tk()
    root.title(f"{APP_TITLE} {APP_VERSION} — macOS Setup")
    root.geometry("840x545")
    root.configure(bg="#05130d")
    root.resizable(False, False)

    png_path = src_dir / "pixmaps" / "gnusim8085.png"
    logo_img = None
    if png_path.exists():
        try:
            raw = tk.PhotoImage(file=str(png_path))
            factor = max(1, raw.width() // 58)
            logo_img = raw.subsample(factor, factor)
            root.iconphoto(True, raw)
        except Exception:
            pass

    sidebar = tk.Frame(root, bg="#071b12", width=230, padx=18, pady=22)
    sidebar.pack(side="left", fill="y")
    sidebar.pack_propagate(False)

    if logo_img is not None:
        tk.Label(sidebar, image=logo_img, bg="#071b12").pack(anchor="w", pady=(0, 8))
    tk.Label(
        sidebar,
        text=APP_TITLE,
        bg="#071b12",
        fg="#ecfdf5",
        font=("Helvetica", 14, "bold"),
    ).pack(anchor="w")
    tk.Label(
        sidebar,
        text=f"v{APP_VERSION} • macOS ({platform.machine()})",
        bg="#071b12",
        fg="#8ab8a3",
        font=("Helvetica", 10),
    ).pack(anchor="w", pady=(2, 20))

    steps = [
        "1.  Welcome & License",
        "2.  Install Options",
        "3.  Installing",
        "4.  Ready to Launch",
    ]
    step_widgets = []
    for s in steps:
        lbl = tk.Label(
            sidebar,
            text=s,
            bg="#071b12",
            fg="#6c9a85",
            font=("Helvetica", 11, "bold"),
            padx=10,
            pady=9,
            anchor="w",
        )
        lbl.pack(fill="x", pady=3)
        step_widgets.append(lbl)

    main = tk.Frame(root, bg="#05130d", padx=24, pady=20)
    main.pack(side="right", fill="both", expand=True)

    content = tk.Frame(main, bg="#05130d")
    content.pack(fill="both", expand=True)

    footer = tk.Frame(main, bg="#05130d")
    footer.pack(fill="x", pady=(12, 0))

    default_apps = (
        "/Applications"
        if os.access("/Applications", os.W_OK)
        else str(Path.home() / "Applications")
    )
    var_accept = tk.BooleanVar(value=True)
    var_apps_dir = tk.StringVar(value=default_apps)
    var_desk = tk.BooleanVar(value=True)
    var_export = tk.BooleanVar(value=False)
    var_deps = tk.BooleanVar(value=True)
    var_launch = tk.BooleanVar(value=True)
    var_guide = tk.BooleanVar(value=False)

    state = {"step": 0, "res": {}}

    btn_cancel = tk.Button(
        footer,
        text="Cancel",
        bg="#0b271b",
        fg="#d1fae5",
        highlightbackground="#05130d",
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
        highlightbackground="#05130d",
        font=("Helvetica", 11, "bold"),
        padx=20,
        pady=7,
    )
    btn_next.pack(side="right")
    btn_back = tk.Button(
        footer,
        text="Back",
        bg="#0b271b",
        fg="#d1fae5",
        highlightbackground="#05130d",
        padx=16,
        pady=7,
    )
    btn_back.pack(side="right", padx=8)

    def render(idx: int):
        state["step"] = idx
        for w in content.winfo_children():
            w.destroy()
        for i, l in enumerate(step_widgets):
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
            card = tk.Frame(
                content,
                bg="#092016",
                highlightbackground="#1b593c",
                highlightthickness=1,
                padx=16,
                pady=14,
            )
            card.pack(fill="x", pady=(0, 12))
            tk.Label(
                card,
                text=f"Welcome to {APP_TITLE}",
                bg="#092016",
                fg="#f0fdf4",
                font=("Helvetica", 17, "bold"),
            ).pack(anchor="w")
            tk.Label(
                card,
                text=(
                    "Modern Intel 8085 Microprocessor Simulator, Macro Assembler & Live "
                    "Debugger with theme-synced macOS titlebar, 17 themes, and offline HTML guide."
                ),
                bg="#092016",
                fg="#8ab8a3",
                wraplength=520,
                justify="left",
            ).pack(anchor="w", pady=(4, 0))

            lcard = tk.Frame(
                content,
                bg="#092016",
                highlightbackground="#1b593c",
                highlightthickness=1,
                padx=16,
                pady=12,
            )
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
                command=lambda: btn_next.configure(
                    state="normal" if var_accept.get() else "disabled"
                ),
            ).pack(anchor="w")

        elif idx == 1:
            btn_back.pack(side="right", padx=8)
            btn_next.configure(text="Install Now", state="normal")
            sc = tk.Frame(
                content,
                bg="#092016",
                highlightbackground="#1b593c",
                highlightthickness=1,
                padx=16,
                pady=14,
            )
            sc.pack(fill="x", pady=(0, 12))
            tk.Label(
                sc,
                text="Destination Applications Folder",
                bg="#092016",
                fg="#d1fae5",
                font=("Helvetica", 13, "bold"),
            ).pack(anchor="w", pady=(0, 6))
            tk.Radiobutton(
                sc,
                text="/Applications — System-wide macOS Applications folder",
                variable=var_apps_dir,
                value="/Applications",
                bg="#092016",
                fg="#ecfdf5",
                selectcolor="#04110b",
            ).pack(anchor="w")
            tk.Radiobutton(
                sc,
                text=f"{Path.home() / 'Applications'} — Current User Applications folder",
                variable=var_apps_dir,
                value=str(Path.home() / "Applications"),
                bg="#092016",
                fg="#ecfdf5",
                selectcolor="#04110b",
            ).pack(anchor="w")
            free_b = detect_free_space(var_apps_dir.get())
            tk.Label(
                sc,
                text=f"Required space: ~42 MB   •   Available on macOS disk: {human_bytes(free_b)}",
                bg="#092016",
                fg="#8ab8a3",
            ).pack(anchor="w", pady=(8, 0))

            oc = tk.Frame(
                content,
                bg="#092016",
                highlightbackground="#1b593c",
                highlightthickness=1,
                padx=16,
                pady=14,
            )
            oc.pack(fill="both", expand=True)
            for txt_l, v_b in (
                ("Create Desktop Shortcut Alias", var_desk),
                (
                    "Also export standalone macOS .pkg Wizard & .dmg Disk Image",
                    var_export,
                ),
                (
                    "Automatically install missing GTK3 packages via Homebrew if needed",
                    var_deps,
                ),
            ):
                tk.Checkbutton(
                    oc,
                    text=txt_l,
                    variable=v_b,
                    bg="#092016",
                    fg="#ecfdf5",
                    selectcolor="#04110b",
                ).pack(anchor="w", pady=3)

        elif idx == 2:
            btn_back.pack_forget()
            btn_cancel.configure(state="disabled")
            btn_next.configure(text="Installing...", state="disabled")
            pc = tk.Frame(
                content,
                bg="#092016",
                highlightbackground="#1b593c",
                highlightthickness=1,
                padx=16,
                pady=14,
            )
            pc.pack(fill="both", expand=True)
            lbl_st = tk.Label(
                pc, text="Preparing macOS app bundle...", bg="#092016", fg="#d1fae5"
            )
            lbl_st.pack(anchor="w")
            pb = ttk.Progressbar(pc, maximum=100)
            pb.pack(fill="x", pady=8)
            log_t = tk.Text(pc, bg="#04110b", fg="#a7f3d0", relief="flat", height=14)
            log_t.pack(fill="both", expand=True)

            def wk():
                res = perform_macos_install(
                    src_dir=src_dir,
                    caller_dir=caller_dir,
                    apps_dir=Path(var_apps_dir.get()),
                    create_desktop_alias=var_desk.get(),
                    export_pkg_dmg=var_export.get(),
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
                    lambda: render(3)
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
            fc = tk.Frame(
                content,
                bg="#092016",
                highlightbackground="#1b593c",
                highlightthickness=1,
                padx=16,
                pady=16,
            )
            fc.pack(fill="x", pady=(0, 12))
            tk.Label(
                fc,
                text=f"{APP_TITLE} is Ready!",
                bg="#092016",
                fg="#f0fdf4",
                font=("Helvetica", 17, "bold"),
            ).pack(anchor="w")
            summary = [f"Installed App Bundle: {res.get('app_bundle', '')}"]
            if res.get("exported"):
                summary.append("Exported: " + ", ".join(res["exported"]))
            if res.get("uninstaller"):
                summary.append(f"Uninstaller: {res['uninstaller']}")
            tk.Label(
                fc,
                text="\n".join(summary),
                bg="#092016",
                fg="#8ab8a3",
                wraplength=520,
                justify="left",
            ).pack(anchor="w", pady=(6, 0))

            ac = tk.Frame(
                content,
                bg="#092016",
                highlightbackground="#1b593c",
                highlightthickness=1,
                padx=16,
                pady=14,
            )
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
            render(1)
        elif s == 1:
            render(2)
        elif s == 3:
            res = state["res"]
            if var_guide.get() and res.get("guide"):
                webbrowser.open(Path(res["guide"]).as_uri())
            if var_launch.get() and res.get("app_bundle"):
                subprocess.Popen(["open", res["app_bundle"]])
            root.destroy()

    btn_next.configure(command=on_next)
    btn_back.configure(command=lambda: render(max(0, state["step"] - 1)))
    render(0)
    root.mainloop()
    return 0


# ===========================================================================
# Native macOS Cocoa osascript Wizard Fallback (Zero third-party Python deps)
# ===========================================================================
def run_cocoa_osascript_wizard(src_dir: Path, caller_dir: Path) -> int:
    icns = src_dir / "pixmaps" / "gnusim8085.icns"
    icon_clause = f' with icon POSIX file "{icns}"' if icns.exists() else ""

    welcome_script = (
        f'display dialog "Welcome to {APP_TITLE} v{APP_VERSION}\\n\\n'
        "Modern Intel 8085 Microprocessor Simulator, Macro Assembler & Live Debugger.\\n\\n"
        'By continuing, you accept the GNU General Public License (GPL-2.0+)." '
        f'buttons {{"Cancel", "Continue"}} default button "Continue" '
        f'with title "{APP_TITLE} Setup"{icon_clause}'
    )
    if subprocess.call(["osascript", "-e", welcome_script]) != 0:
        return 0

    dest_choice = subprocess.run(
        [
            "osascript",
            "-e",
            f'button returned of (display dialog "Choose installation destination for {APP_TITLE}.app:" '
            f'buttons {{"Cancel", "~/Applications", "/Applications"}} default button "/Applications" '
            f'with title "{APP_TITLE} Setup"{icon_clause})',
        ],
        capture_output=True,
        text=True,
    )
    if dest_choice.returncode != 0:
        return 0
    chosen = dest_choice.stdout.strip()
    apps_dir = (
        Path("/Applications")
        if chosen == "/Applications" and os.access("/Applications", os.W_OK)
        else Path.home() / "Applications"
    )

    res = perform_macos_install(
        src_dir=src_dir,
        caller_dir=caller_dir,
        apps_dir=apps_dir,
        create_desktop_alias=True,
        export_pkg_dmg=False,
        auto_deps=True,
        progress_cb=lambda f, m: print(f"[{int(f*100):3d}%] {m}"),
        log_cb=print,
    )
    if not res.get("ok"):
        err_msg = res.get("error", "Installation failed").replace('"', "'")
        subprocess.call(
            [
                "osascript",
                "-e",
                f'display alert "{APP_TITLE} Setup Error" message "{err_msg}" as critical',
            ]
        )
        return 1

    fin = subprocess.run(
        [
            "osascript",
            "-e",
            f'button returned of (display dialog "{APP_TITLE}.app is installed in {apps_dir}!" '
            f'buttons {{"Finish", "Open User Guide", "Finish & Launch"}} default button "Finish & Launch" '
            f'with title "{APP_TITLE} Ready"{icon_clause})',
        ],
        capture_output=True,
        text=True,
    )
    btn = fin.stdout.strip()
    if btn == "Open User Guide" and res.get("guide"):
        subprocess.Popen(["open", res["guide"]])
    elif btn == "Finish & Launch" and res.get("app_bundle"):
        subprocess.Popen(["open", res["app_bundle"]])
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=f"{APP_TITLE} macOS Installer")
    parser.add_argument("--src", required=True, help="Extracted payload source root")
    parser.add_argument("--caller-dir", default=os.getcwd(), help="Caller working dir")
    parser.add_argument("--silent", action="store_true", help="Non-interactive install")
    parser.add_argument(
        "--build-pkg-dmg",
        action="store_true",
        help="Build standalone .app, .pkg Wizard, and .dmg into caller directory",
    )
    parser.add_argument(
        "--install-deps",
        action="store_true",
        help="Auto-install GTK3 build dependencies via Homebrew",
    )
    args, _unknown = parser.parse_known_args()

    src_dir = Path(args.src).resolve()
    caller_dir = Path(args.caller_dir).resolve()

    if args.build_pkg_dmg:
        if args.install_deps and check_macos_deps():
            install_brew_deps(print)
        pkg_script = src_dir / "installer" / "macos" / "build-macos-packages.sh"
        os.chmod(pkg_script, 0o755)
        rc = subprocess.call(["bash", str(pkg_script)], cwd=str(src_dir))
        if rc == 0 and (src_dir / "dist").is_dir():
            for f in (src_dir / "dist").iterdir():
                if f.suffix in (".pkg", ".dmg"):
                    dest = caller_dir / f.name
                    shutil.copy2(f, dest)
                    print(f"==> Exported macOS installer: {dest}")
        return rc

    if args.silent:
        target = (
            Path("/Applications")
            if os.access("/Applications", os.W_OK)
            else Path.home() / "Applications"
        )
        res = perform_macos_install(
            src_dir=src_dir,
            caller_dir=caller_dir,
            apps_dir=target,
            create_desktop_alias=True,
            export_pkg_dmg=False,
            auto_deps=args.install_deps,
            progress_cb=lambda f, m: print(f"[{int(f*100):3d}%] {m}"),
            log_cb=print,
        )
        if not res.get("ok"):
            print("ERROR:", res.get("error"), file=sys.stderr)
            return 1
        print(f"Installed {res.get('app_bundle')}")
        return 0

    try:
        import tkinter as _tk  # noqa: F401

        return run_macos_tk_wizard(src_dir, caller_dir)
    except Exception:
        return run_cocoa_osascript_wizard(src_dir, caller_dir)


if __name__ == "__main__":
    sys.exit(main())
