# ZT47-8085-Sim Cross-Platform Installers (Windows, Linux & macOS)

Dark-emerald glassy Setup Wizards, native OS package builders, and graphical uninstallers for **ZT47-8085-Sim v1.4.1**.

## Generated Installers (`dist/`)

- **Windows (x64)**: `dist/ZT47-8085-Sim-Installer.exe`
  - Standalone 64-bit dark-emerald WPF Setup Wizard & `Uninstall-ZT47.exe` with embedded GTK3 runtime, 17 editor themes (`ZT47` Emerald, pitch-black `High Contrast`, Dark/Light with dark-green highlights, and more), new green-chip logo, 10 example `.asm` programs, and offline HTML User Guide & Options Tour.
- **Linux (Graphical Wizard + `.deb` / `.rpm`)**: `dist/ZT47-8085-Sim-Linux-Installer.run`
  - Self-extracting dark-emerald GTK 3 Graphical Setup Wizard (with Tkinter & headless CLI fallbacks) and `zt47-8085-sim-uninstall` graphical uninstaller.
  - Supports **Current User (`~/.local`)** installation without root or **System-Wide Native Package (`.deb` / `.rpm`)** build & installation.
  - Can also emit standalone `.deb` and `.rpm` packages directly via `./ZT47-8085-Sim-Linux-Installer.run --build-packages` or `./installer/linux/build-linux-packages.sh`.
- **macOS (Apple Silicon & Intel Graphical Wizard + `.app` / `.pkg` / `.dmg`)**: `dist/ZT47-8085-Sim-macOS-Installer.command`
  - Double-clickable macOS Finder dark-emerald Graphical Setup Wizard (with native Cocoa `osascript` fallback) and `Uninstall ZT47-8085-Sim.command`.
  - Compiles and signs `ZT47-8085-Sim.app` with Retina `gnusim8085.icns`, theme-synced macOS Cocoa titlebar, 17 themes, and offline HTML guide into `/Applications` or `~/Applications`.
  - Can also export native macOS `.pkg` Graphical Setup Wizard and `.dmg` Disk Image via `./ZT47-8085-Sim-macOS-Installer.command --build-pkg-dmg` or `./installer/macos/build-macos-packages.sh`.

---

## Building the Installers

### 1. From Windows (Builds Windows `.exe` + Self-Extracting Linux `.run` & macOS `.command`)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\installer\build-installer.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\installer\build-cross-installers.ps1
```

### 2. Native Linux `.deb` & `.rpm` Binary Packages (on Debian/Ubuntu or Fedora/RHEL/openSUSE)

```bash
chmod +x installer/linux/build-linux-packages.sh
./installer/linux/build-linux-packages.sh --install-deps
```

Outputs `dist/zt47-8085-sim_1.4.1-1_<arch>.deb` and `dist/zt47-8085-sim-1.4.1-1.<arch>.rpm`.

### 3. Native macOS `.app`, `.pkg` Setup Wizard & `.dmg` Disk Image (on macOS arm64 / x86_64)

```bash
chmod +x installer/macos/build-macos-packages.sh
./installer/macos/build-macos-packages.sh --install-deps
```

Outputs `dist/ZT47-8085-Sim-1.4.1-macOS-<arch>.pkg` and `dist/ZT47-8085-Sim-1.4.1-macOS-<arch>.dmg`.

### 4. Automated Multi-OS CI Builds (GitHub Actions)

`.github/workflows/build-all-installers.yml` builds precompiled binaries for all three platforms in parallel (`ubuntu-latest` for `.deb` & `.rpm`, `macos-latest` for `.pkg` & `.dmg`, and `windows-latest` for `ZT47-8085-Sim-Installer.exe`).
