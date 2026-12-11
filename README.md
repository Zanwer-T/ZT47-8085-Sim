<div align="center">

<img src="https://github.com/user-attachments/assets/f291befd-2f4f-46dd-9829-65d0600d0c9b" alt="ZT47-8085-Sim Logo" width="136" height="136" />

# ZT47-8085-Sim

**Modern Intel 8085 Microprocessor Simulator, Two-Pass Macro Assembler & Live Bus Debugger**

[![Version](https://img.shields.io/badge/version-1.4.1-10b981?style=for-the-badge)](../../releases/latest)
[![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-059669?style=for-the-badge)](#cross-platform-installers)
[![Themes](https://img.shields.io/badge/themes-17%20Built--In-047857?style=for-the-badge)](#17-built-in-themes--titlebar-sync)
[![License](https://img.shields.io/badge/license-GPL--2.0%2B-065f46?style=for-the-badge)](COPYING)

[**⬇ Download Installers**](https://github.com/Zanwer-T/ZT47-8085-Sim/releases/latest) · [**🌐 Live Website & Tour**](https://zanwer-t.github.io/ZT47-8085-Sim/) · [**📘 Interactive User Guide**](https://zanwer-t.github.io/ZT47-8085-Sim/userguide.htm) · [**🎨 Theme Matrix**](#17-built-in-themes--titlebar-sync) · [**⌨️ Keyboard Shortcuts**](#keyboard-shortcuts) · [**🛠 Build from Source**](#building-from-source)

</div>

---

## Overview

**ZT47-8085-Sim** is a native cross-platform desktop workbench for writing, assembling, tracing, and debugging **Intel 8085** microprocessor programs. Built upon the classic GNUSim8085 simulation core and re-engineered with a dark-emerald crystal visual identity, ZT47-8085-Sim delivers:

- **Fast Two-Pass 8085 Macro Assembler** with `ORG`, `EQU`, `DB`, `DS`, symbolic labels, hex/decimal/binary literals, inline error diagnostics, and full machine-code address/opcode listing output.
- **Dark-Green Selection & Execution Trace Highlights** across Light, Dark, and System modes, plus the signature **ZT47 Emerald** and pure `#000000` **Pitch-Black High Contrast** themes.
- **Native Theme-Synced Window Titlebars** across **Windows 10/11** (DWM), **Linux** (GTK3 X11 & Wayland), and **macOS** (Cocoa `NSWindow` RGB appearance).
- **Live Register, Flag & Bus Inspector** highlighting mutated registers (`A`, `B`, `C`, `D`, `E`, `H`, `L`, `PC`, `SP`) and PSW flags (`S`, `Z`, `AC`, `P`, `CY`) on every single-step.
- **64 KB Memory & 256 I/O Port Watch/Batch Writer**, Stack Inspector, 2-Click Visual 8085 Opcode Keypad, and 10 ready-to-run `.asm` example programs.
- **Offline Interactive HTML User Guide (`F1`)** featuring filterable pro tips, 8085 directive & idiom cheat-sheets, and an interactive 7-stop App Options Tour.

---

## Cross-Platform Installers

Every platform ships with a matching **dark-emerald 4-step Graphical Setup Wizard** and dedicated **Uninstaller**:

| Operating System | Installer Package | Architecture & Package Formats | Direct Download |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11** | `ZT47-8085-Sim-Installer.exe` | `x64` standalone GUI Setup Wizard + `Uninstall-ZT47.exe` (bundled GTK3 runtime, zero external dependencies, Current User or All Users scope) | [**Download `.exe`**](../../releases/latest/download/ZT47-8085-Sim-Installer.exe) |
| **Linux** | `ZT47-8085-Sim-Linux-Installer.run` | GTK3 GUI Setup Wizard supporting rootless `~/.local` install **or** automatic native **`.deb`** (Ubuntu/Debian) & **`.rpm`** (Fedora/RHEL/openSUSE) package build & install | [**Download `.run`**](../../releases/latest/download/ZT47-8085-Sim-Linux-Installer.run) |
| **macOS** | `ZT47-8085-Sim-macOS-Installer.command` | Finder double-clickable GUI Setup Wizard for **Apple Silicon (`arm64`)** & **Intel (`x86_64`)** — installs signed `ZT47-8085-Sim.app`, or exports native **`.pkg`** & **`.dmg`** | [**Download `.command`**](../../releases/latest/download/ZT47-8085-Sim-macOS-Installer.command) |

### Quick Install Commands

<details>
<summary><strong>Windows (GUI or Silent CLI)</strong></summary>

Double-click `ZT47-8085-Sim-Installer.exe` to launch the graphical wizard, or run silently from PowerShell / CMD:

```powershell
# Default per-user silent install (%LOCALAPPDATA%\Programs\ZT47-8085-Sim)
.\ZT47-8085-Sim-Installer.exe /SILENT

# System-wide install with .asm association and PATH registration
.\ZT47-8085-Sim-Installer.exe /SILENT /ALLUSERS /ASSOC /ADDPATH
```
</details>

<details>
<summary><strong>Linux (GUI Setup Wizard, .deb, or .rpm)</strong></summary>

```bash
chmod +x ZT47-8085-Sim-Linux-Installer.run

# Launch the dark-emerald GTK3 Graphical Setup Wizard
./ZT47-8085-Sim-Linux-Installer.run

# Or build standalone native .deb (Debian/Ubuntu) & .rpm (Fedora/RHEL/openSUSE) packages
./ZT47-8085-Sim-Linux-Installer.run --build-packages
```
</details>

<details>
<summary><strong>macOS (Finder GUI Wizard, .app, .pkg, or .dmg)</strong></summary>

Double-click `ZT47-8085-Sim-macOS-Installer.command` in **Finder**, or run from Terminal:

```bash
chmod +x ZT47-8085-Sim-macOS-Installer.command

# Launch the dark-emerald macOS Setup Wizard (/Applications or ~/Applications)
./ZT47-8085-Sim-macOS-Installer.command

# Or export standalone ZT47-8085-Sim.pkg Wizard & ZT47-8085-Sim.dmg Disk Image
./ZT47-8085-Sim-macOS-Installer.command --build-pkg-dmg
```
</details>

---

## Workbench Highlights

| ZT47 Emerald Workbench & Live Execution Trace | Pure `#000000` Pitch-Black High Contrast Mode |
| :---: | :---: |
| ![ZT47 Emerald Workbench](https://github.com/user-attachments/assets/159a0b19-d5df-477c-ae30-f5785b4242d6) | ![Pitch-Black High Contrast](https://github.com/user-attachments/assets/e91dad71-8de5-465f-bd57-630e51c4257e) |
| **Two-Pass Machine-Code Listing & 64 KB RAM Watch** | **Cross-Platform Dark-Emerald Setup Wizard** |
| ![Assembler Listing & 64 KB Memory](https://github.com/user-attachments/assets/5846e721-c8ab-4fad-9815-d47b11c225e5) | ![Cross-Platform Setup Wizard](https://github.com/user-attachments/assets/61043e36-a333-47e9-a087-1c155bf5cf54) |

---

## 17 Built-In Themes & Titlebar Sync

Switch themes live under **`View → Theme`**. Every preset updates the editor syntax highlighting, execution trace bar, register diff cards, and native OS top titlebar simultaneously:

| Order | Theme Name | Palette Profile | Style Scheme |
| :---: | :--- | :--- | :--- |
| 1 | **System** | Follows OS light/dark preference with dark-green `#165b37` highlights | Adaptive |
| 2 | **Light** | Clean daylight surface (`#fcfdfd`) with crisp dark-green `#165b37` accents | `az47-light.xml` |
| 3 | **Dark** | Neutral charcoal studio (`#14171a`) with dark-green `#185c37` selection & trace | `az47-dark.xml` |
| 4 | **ZT47** | Signature deep emerald crystal glass (`#04110b` / `#071b12` / `#34d399`) | `zt47-emerald.xml` |
| 5 | **High Contrast** | Pure pitch-black `#000000` canvas with razor-sharp neon green `#39ff7a` text | `az47-contrast.xml` |
| 6–17 | **Studio Presets** | *Midnight Blue*, *Amber Terminal*, *Solarized Light*, *Forest*, *Plum*, *Rosewood*, *Arctic*, *Coffee*, *Nordic Frost*, *Gruvbox Warm*, *Phosphor Green*, *Paper Sepia* | `zt47-*.xml` |

---

## Keyboard Shortcuts

| Action | Shortcut | Action | Shortcut |
| :--- | :--- | :--- | :--- |
| **Assemble Program** | `F8` | **Toggle Breakpoint** | `Ctrl + B` |
| **Assemble & Execute** | `F9` | **View Assembler Listing** | `Ctrl + L` |
| **Step In** | `F5` | **Reset All CPU / Memory State** | `Ctrl + R` |
| **Step Over (`CALL`)** | `F6` | **Zoom Editor Font Size** | `Ctrl + Scroll` / `Ctrl + +` / `Ctrl + -` |
| **Step Out** | `F7` | **Interactive HTML User Guide** | `F1` |

---

## Building from Source

### Prerequisites
- **GTK 3** (`>= 3.10.0`) & **GtkSourceView 3** (`>= 3.10.0`)
- **Meson**, **Ninja**, **GCC / Clang**, **pkg-config**, and **gettext**

### Compile & Install (Meson)

```bash
meson setup builddir --buildtype=release
ninja -C builddir
sudo ninja -C builddir install
```

### Build All Platform Installers

- **Windows (`.exe` + cross-platform `.run` & `.command` wizards)**:
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\installer\build-installer.ps1
  powershell -NoProfile -ExecutionPolicy Bypass -File .\installer\build-cross-installers.ps1
  ```
- **Linux Native `.deb` & `.rpm` Packages**:
  ```bash
  ./installer/linux/build-linux-packages.sh --install-deps
  ```
- **macOS Native `.app`, `.pkg` Wizard & `.dmg` Disk Image**:
  ```bash
  ./installer/macos/build-macos-packages.sh --install-deps
  ```
- **GitHub Actions Multi-OS CI**: [`.github/workflows/build-all-installers.yml`](.github/workflows/build-all-installers.yml) builds Windows `.exe`, Linux `.deb`/`.rpm`, and macOS `.pkg`/`.dmg` artifacts automatically on tag push or manual dispatch.

---

## Repository Structure

```text
├── src/                  # C simulator core, 2-pass 8085 assembler, GTK3 UI & cross-platform theme engine
├── data/                 # 8085 GtkSourceView syntax grammar & 16 XML color schemes (17 modes with System)
├── pixmaps/              # ZT47 green IC chip vector (.svg), desktop (.png), Windows (.ico) & macOS (.icns) icons
├── doc/                  # Manpage, assembly reference, 10 example .asm programs & offline HTML guide
├── docs/                 # Dark-emerald glassmorphism GitHub Pages showcase & online Interactive Options Tour
├── macos/                # macOS .app bundle Info.plist template & launcher script
└── installer/            # Windows WPF Setup/Uninstaller (.cs), Linux (.deb/.rpm/.run) & macOS (.pkg/.dmg/.command)
```

---

## License

**ZT47-8085-Sim** is free software distributed under the terms of the **[GNU General Public License v2.0 or later (GPL-2.0-or-later)](COPYING)**.  
Original simulator engine & heritage: [GNUSim8085](https://www.gnusim8085.org/) contributors ([AUTHORS](AUTHORS)).
