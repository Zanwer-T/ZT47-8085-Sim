<div align="center">

<img src="docs/logo.png" alt="ZT47-8085-Sim Logo" width="136" height="136" />

# ZT47-8085-Sim

**100% Pure-Rust Intel 8085 Microprocessor Simulator, Two-Pass Macro Assembler & Live Bus Debugger**

[![Version](https://img.shields.io/badge/version-1.5.0-10b981?style=for-the-badge)](https://github.com/Zanwer-T/ZT47-8085-Sim/releases/latest)
[![Engine](https://img.shields.io/badge/engine-100%25%20Pure%20Rust%20(Zero%20GTK)-059669?style=for-the-badge)](#performance--footprint-v150-pure-rust)
[![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-047857?style=for-the-badge)](#cross-platform-installers)
[![Themes](https://img.shields.io/badge/themes-25%20Built--In-065f46?style=for-the-badge)](#25-built-in-themes--titlebar-sync)
[![License](https://img.shields.io/badge/license-GPL--2.0%2B-064e3b?style=for-the-badge)](COPYING)

[**⬇ Download Installers**](https://github.com/Zanwer-T/ZT47-8085-Sim/releases/latest) · [**🌐 Live Website & Tour**](https://zanwer-t.github.io/ZT47-8085-Sim/) · [**📘 Interactive User Guide**](https://zanwer-t.github.io/ZT47-8085-Sim/userguide.htm) · [**🎨 Theme Matrix**](#25-built-in-themes--titlebar-sync) · [**⌨️ Keyboard Shortcuts**](#keyboard-shortcuts) · [**🛠 Build from Source**](#building-from-source)

</div>

---

## Overview

**ZT47-8085-Sim `v1.5.0`** is a 100% pure, crash-proof **Rust** native desktop studio for writing, assembling, tracing, and debugging **Intel 8085** microprocessor programs — completely eliminating C, GTK3, GLib, GtkSourceView, .NET/WPF, WebView2, and Electron runtime dependencies across Windows, Linux, and macOS:

- **Hardware-Accurate 246-Opcode Intel 8085 Engine (`#![forbid(unsafe_code)]`)** running at **59+ MIPS / 325 MHz** simulated 8085 clock speed with exact PSW flag bits (`S, Z, 0, AC, 0, P, 1, CY`), `RIM`/`SIM`, `DAA`, T-state cycle counter, `8 KB` O(1) memory watchpoint bitset, and a 160-step bounded `InstructionTrace` ring buffer.
- **Two-Pass 8085 Macro Assembler & Disassembler (`#![forbid(unsafe_code)]`)** supporting `ORG`, `EQU`, `DB`, `DS`, `END`, `;@` automatic breakpoints, `+`/`-`/`$` arithmetic expressions, hex/binary/octal/decimal/ASCII literals, non-destructive cursor validation, live 24-row disassembly, and exportable machine-code listings.
- **Zero-Allocation O(1) Virtualized 64 KB RAM & 256 I/O Views** rendering only the ~25 visible rows per frame directly from `[u8; 65536]` and `[u8; 256]` arrays, with inline hex/decimal cell editing and bulk `Hex` / `Decimal` / `UTF-8 Text` memory writer.
- **3-Way Resizable Workbench & 25 Native Themes** matching the classic C/GTK3 studio layout 1:1 (`Registers / Flags / Utilities` | `Load address + Source Editor + Diagnostics` | `Memory / Trace / I/O / More`), including `System`, `Light`, `Dark`, **`ZT47`** (default deep web-emerald crystal glass), **`High Contrast`** (`#000000` pitch-black + `#39ff7a` neon green), the **Top 10 Famous Themes**, and **10 Studio Presets**, with crisp high-contrast selected-token rendering and dynamic OS window titlebar sync.
- **Toggleable Native Vim Mode (`Alt+V` / 1-Click Toolbar & Status Pill / `:novim`)** supporting `NORMAL` (live block cursor), `INSERT`, `REPLACE` (`R`), `VISUAL` (`v`/`V`), text objects (`ciw`, `di"`), `gcc` `; ` comment toggle, `gUU` uppercase mnemonics, and 8085 Ex commands (`:asm`, `:run`, `:dbg`, `:bp`, `:list`, `:reset`).
- **Windows 11 DWM Desktop Acrylic Setup Wizard & Cross-Platform Installers** (`2.59 MB` `LZX:21` dark-emerald glass Windows installer + `Uninstall-ZT47.exe` bundling the `4.71 MB` pure-Rust `ZT47-Simulator.exe` — zero external GTK/C DLLs) plus the offline **Interactive HTML User Guide & Options Tour (`F1`)**.

---

## Performance & Footprint (`v1.5.0` Pure Rust)

| Metric | Previous C / GTK3 + Bundle (`v1.4.x`) | New 100% Pure Rust (`v1.5.0`) | Improvement |
| :--- | :--- | :--- | :--- |
| **External App Runtime DLLs** | 40+ GTK / GLib / Cairo / Pango DLLs | **0 external DLLs** (OS system libs only) | **100% eliminated** |
| **Standalone App Binary** | `66.73 MB` bundle (`2,293` files) | **`4.71 MB`** single `ZT47-Simulator.exe` | **92.9% smaller** |
| **Windows Setup Installer** | `20.62 MB` (`2,293`-file archive) | **`2.59 MB`** (`LZX:21` DWM Acrylic Setup + Uninstaller) | **87.4% smaller** |
| **Idle App Private Heap** | `22.36 MB` Private RAM | **`3.50 MB`** Rust Private Heap | **84.3% less RAM** |
| **Total OS Working Set** | `51.32 MB` Working Set | **`15.6 – 19.9 MB`** Working Set | **61% – 70% less RAM** |
| **Simulated 8085 Speed** | GTK callback bound | **`59.09 MIPS` / `324.99 MHz`** | **> 108× real 3 MHz 8085** |

---

## Cross-Platform Installers

Every platform ships with a **dark-emerald 4-step Graphical Setup Wizard**, clean **Uninstaller**, all **25 built-in themes**, bundled `.asm` labs, and offline **Interactive HTML User Guide**:

| Operating System | Installer Package | Architecture & Package Formats | Direct Download |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11** | `ZT47-8085-Sim-Installer.exe` (`2.6 MB`) | `x64` Windows 11 DWM Desktop Acrylic Setup Wizard + `Uninstall-ZT47.exe` (`4.7 MB` standalone pure-Rust `ZT47-Simulator.exe`, **0 external DLLs**, Current User or All Users scope, `.asm` association, PATH, silent CLI) | [**⬇ Download `.exe` (2.6 MB)**](https://github.com/Zanwer-T/ZT47-8085-Sim/releases/latest/download/ZT47-8085-Sim-Installer.exe) |
| **Linux** | `ZT47-8085-Sim-Linux-Installer.run` (`1.2 MB`) | Pure-Rust GUI Setup Wizard supporting rootless `~/.local` install **or** zero-GTK native **`.deb`** (Ubuntu/Debian) & **`.rpm`** (Fedora/RHEL/openSUSE) packages | [**⬇ Download `.run` (1.2 MB)**](https://github.com/Zanwer-T/ZT47-8085-Sim/releases/latest/download/ZT47-8085-Sim-Linux-Installer.run) |
| **macOS** | `ZT47-8085-Sim-macOS-Installer.command` (`1.2 MB`) | Finder double-clickable pure-Rust Setup Wizard for **Apple Silicon (`arm64`)** & **Intel (`x86_64`)** — builds signed `ZT47-8085-Sim.app`, **`.pkg`**, & **`.dmg`** (zero Homebrew GTK) | [**⬇ Download `.command` (1.2 MB)**](https://github.com/Zanwer-T/ZT47-8085-Sim/releases/latest/download/ZT47-8085-Sim-macOS-Installer.command) |

### Quick Install Commands

<details>
<summary><strong>Windows (GUI or Silent CLI)</strong></summary>

Double-click `ZT47-8085-Sim-Installer.exe` to launch the pure-Rust graphical wizard, or run silently from PowerShell / CMD:

```powershell
# Default per-user silent install (%LOCALAPPDATA%\Programs\ZT47-8085-Sim)
.\ZT47-8085-Sim-Installer.exe /SILENT

# System-wide install with .asm association and PATH registration
.\ZT47-8085-Sim-Installer.exe /SILENT /ALLUSERS /ASSOC /ADDPATH
```
</details>

<details>
<summary><strong>Linux (Pure-Rust GUI Setup Wizard, .deb, or .rpm)</strong></summary>

```bash
chmod +x ZT47-8085-Sim-Linux-Installer.run

# Launch the dark-emerald Pure-Rust Graphical Setup Wizard
./ZT47-8085-Sim-Linux-Installer.run

# Or build standalone zero-GTK native .deb (Debian/Ubuntu) & .rpm (Fedora/RHEL/openSUSE) packages
./ZT47-8085-Sim-Linux-Installer.run --build-packages
```
</details>

<details>
<summary><strong>macOS (Finder Pure-Rust Wizard, .app, .pkg, or .dmg)</strong></summary>

Double-click `ZT47-8085-Sim-macOS-Installer.command` in **Finder**, or run from Terminal:

```bash
chmod +x ZT47-8085-Sim-macOS-Installer.command

# Launch the dark-emerald Pure-Rust macOS Setup Wizard (/Applications or ~/Applications)
./ZT47-8085-Sim-macOS-Installer.command

# Or export standalone ZT47-8085-Sim.pkg Wizard & ZT47-8085-Sim.dmg Disk Image
./ZT47-8085-Sim-macOS-Installer.command --build-pkg-dmg
```
</details>

---

## Workbench Highlights

| Signature ZT47 Emerald — 3-Way Resizable Studio & Vim Mode | Light Mode — Neutral Surfaces & Emerald Highlights |
| :---: | :---: |
| ![ZT47 Emerald Workbench](docs/showcase_zt47.png) | ![Light Mode Workbench](docs/showcase_light.png) |
| **Pure `#000000` Pitch-Black High Contrast Mode** | **Dark-Emerald DWM Desktop Acrylic Setup Wizard (`v1.5.0`)** |
| ![Pitch-Black High Contrast](docs/showcase_contrast.png) | ![DWM Acrylic Setup Wizard](docs/showcase_installer.png) |

---

## 25 Built-In Themes & Titlebar Sync

Switch instantly under **`View → Theme`** (or open **`View → Theme → All Themes in Settings…`** to search and preview all **25 native themes**), with automatic OS window titlebar color synchronization:

| Order | Theme | Palette Highlights |
| :---: | :--- | :--- |
| **1** | **System** | Follows OS dark/light preference with dark-green `#165b37` selection & trace highlights |
| **2** | **Light** | Clean neutral `#fcfdfd` / `#f1f3f5` surfaces with dark-green `#165b37` selection & `#cde8d8` trace |
| **3** | **Dark** | Neutral `#14171a` / `#1e2226` charcoal surfaces with dark-green `#185c37` selection & `#164a2e` trace |
| **4** | **ZT47** *(Default)* | Deep web-emerald crystal glass (`#04110b` editor, `#071b12` titlebar, `#0a2519` cards, `#34d399` accents) |
| **5** | **High Contrast** | Pure pitch-black `#000000` canvas, cards & titlebar with neon green `#39ff7a` text & `#00e65c` highlights |
| **6–15** | **Top 10 Famous** | *One Dark Pro*, *Dracula*, *Tokyo Night*, *Catppuccin*, *GitHub Theme*, *Gruvbox*, *Nord*, *Monokai Pro*, *Solarized*, *Night Owl* |
| **16–25** | **Studio Presets** | *Midnight Blue*, *Amber Terminal*, *Solarized Light*, *Forest*, *Plum*, *Rosewood*, *Arctic*, *Coffee*, *Phosphor Green*, *Paper Sepia* |

---

## Keyboard Shortcuts (Fully Remappable via `Edit → Keybindings…`)

| Action | Shortcut | Action | Shortcut |
| :--- | :--- | :--- | :--- |
| **Assemble Program** | `F8` | **Run to Cursor** | `F4` |
| **Assemble & Execute** | `Ctrl + X` / `F9` | **Toggle Breakpoint** | `Ctrl + B` |
| **Start Live Debug** | `Ctrl + D` | **Memory Watchpoints** | `Ctrl + Shift + W` |
| **Step In** | `F5` | **View Assembler Listing** | `Ctrl + L` |
| **Step Over (`CALL`)** | `F6` | **Reset All CPU / Memory State** | `Ctrl + R` |
| **Step Out** | `F7` | **Zoom Editor Font Size** | `Ctrl + Scroll` / `Ctrl + +` / `Ctrl + -` |
| **Stop Debug / Execution** | `Shift + F5` | **Toggle Vim Modal Editing** | `Alt + V` *(or 1-click toolbar pill / `:novim`)* |
| **Find / Go to Line** | `Ctrl + F` / `Ctrl + G` | **Interactive HTML User Guide** | `F1` |

### Built-In 1-Click Vim Mode (`Alt + V`)
Turn Vim Mode **ON or OFF** anytime with a single click on the **`Vim: OFF` / `VIM: NORMAL`** badge in the toolbar or bottom status bar, via **`Edit → Vim Mode`**, by pressing **`Alt + V`**, or by running **`:novim`**:
- **Modes & Cursors**: `NORMAL` (live block cursor), `INSERT`, `REPLACE` (`R` underline cursor), `VISUAL` (`v`), `V-LINE` (`V`), and `COMMAND` / `SEARCH` (`:`, `/`, `?`).
- **Motions, Operators & 8085 Helpers**: Counts (`5j`, `2dd`), word/line/bracket motions (`hjkl`, `w/b/e`, `0/^/$`, `gg/G`, `f/t/;`, `%`, `{/}`), text objects (`ciw`, `di"`, `yi(`), **`gcc`** (`; ` 8085 comment toggle), **`gUU` / `~`** (uppercase mnemonics), `*` / `/` smartcase label search, `u` / `U` (`Ctrl+Y`) undo/redo, and `.` dot-repeat.
- **8085 Ex (`:`) Commands**: `:w`, `:q`, `:wq`, `:<line>`, `:%s/old/new/g`, `:asm` (Assemble), `:run` (Execute), `:dbg` (Start Debug), `:bp` (Toggle Breakpoint), `:list` (Opcode Listing), `:reset`, and `:novim`.

---

## Building from Source

### Prerequisites
- **Rust Toolchain** (`stable`, Edition 2021 — install via [rustup.rs](https://rustup.rs/))
- **Zero** GTK, GLib, GtkSourceView, .NET, or CMake dependencies required!

### Compile, Test & Run

```bash
# Run full test suite (all 246 opcodes, bundled examples, watchpoints & 5,000-input fuzzing)
cargo test --workspace --release

# Build standalone stripped release binary (target/release/ZT47-Simulator)
cargo build --release -p zt47-app --bin ZT47-Simulator
```

### Build All Platform Installers (`dist/`)

- **Windows (`dist/ZT47-8085-Sim-Installer.exe`)**:
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\installer\build-installer.ps1
  ```
- **Linux (`dist/ZT47-8085-Sim-Linux-Installer`, `.deb` & `.rpm`)**:
  ```bash
  ./installer/linux/build-linux-packages.sh
  ```
- **macOS (`ZT47-8085-Sim.app`, `.pkg` Wizard & `.dmg` Disk Image)**:
  ```bash
  ./installer/macos/build-macos-packages.sh
  ```

---

## Workspace Structure

```text
├── Cargo.toml                # Pure-Rust workspace (lto = "fat", codegen-units = 1, panic = "abort", strip = "symbols")
├── crates/
│   ├── zt47-core/            # #![forbid(unsafe_code)] 246-opcode Intel 8085 CPU, 64 KB RAM, 8 KB watchpoints & 160-step trace
│   ├── zt47-asm/             # #![forbid(unsafe_code)] Two-pass 8085 macro assembler, linker map, disassembler & listing engine
│   ├── zt47-app/             # ZT47-Simulator native eframe/egui OpenGL studio, 25 themes, 3-way splitters & Vim mode
│   └── zt47-installer/       # Pure-Rust Frameless Glassy 4-step Setup Wizard & Graphical Uninstaller
├── pixmaps/                  # ZT47 green IC chip vector (.svg), desktop (.png), Windows (.ico) & macOS (.icns) icons
├── doc/                      # Assembly reference, bundled .asm example programs & offline HTML User Guide
├── docs/                     # Dark-emerald GitHub Pages website & online Interactive Options Tour
└── installer/                # Reproducible Windows (.ps1), Linux (.deb/.rpm/.run) & macOS (.app/.pkg/.dmg/.command) builders
```

---

## License

**ZT47-8085-Sim** is free software distributed under the terms of the **[GNU General Public License v2.0 or later (GPL-2.0-or-later)](COPYING)**.  
Original simulator heritage: [GNUSim8085](https://www.gnusim8085.org/) contributors ([AUTHORS](AUTHORS)).
