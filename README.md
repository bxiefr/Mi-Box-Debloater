<img width="512" height="512" alt="logo" src="https://github.com/user-attachments/assets/df5cbc5c-ae15-4703-9751-b50fcd97082a" /><div align="center">

![<svg xmlns="http://www.w3.org/2000/svg" viewBox="-4 -3.125 40 40" width="512" height="512">
  <rect x="-4" y="-3.125" width="40" height="40" fill="#FFFFFF" />
  <rect x="2" y="5" width="28" height="18" rx="4.5" fill="#0E0F12" />
  <rect x="7" y="10" width="7" height="4.5" rx="1.4" fill="#FF5C1A" />
  <rect x="16" y="10" width="9" height="4.5" rx="1.4" fill="#F6F6F7" opacity=".32" />
  <path d="M11 27.5h10" stroke="#0E0F12" stroke-width="2.5" stroke-linecap="round" />
</svg>Uploading logo.svg…]()

# Mi Box Debloater

**Debloater & optimizer for Xiaomi Mi Box / Android TV, with a simple desktop GUI. Rust + egui, single binary.**

[![Release](https://img.shields.io/github/v/release/bxiefr/Mi-Box-Debloater?logo=github&color=2ea44f)](https://github.com/bxiefr/Mi-Box-Debloater/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/bxiefr/Mi-Box-Debloater/build.yml?logo=githubactions&logoColor=white&label=build)](https://github.com/bxiefr/Mi-Box-Debloater/actions/workflows/build.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-2024-orange?logo=rust)](https://www.rust-lang.org/)

**English** · [Türkçe](README.tr.md)

[Download](https://github.com/bxiefr/Mi-Box-Debloater/releases/latest) · [Report a bug](https://github.com/bxiefr/Mi-Box-Debloater/issues)

</div>

---

## Why?

Mi Box ships with apps you never asked for: Mi TV+, Mi Music, analytics services, preinstalled streaming apps and more. This tool removes them over the network with a backup you can restore any time.

## Features

- Pick exactly which packages to remove, grouped by category, with a safe / optional label on each one
- Live log panel (also written to `mibox_debloater.log`)
- Dry-run mode, confirmation dialog, cancel button
- Backup and restore. The backup format is plain JSON and is the same as the earlier Python version
- Protected packages (launcher, settings, Play Services, `com.droidlogic*`, ...) can never be removed
- Faster UI: animation speed tuning, optional dexopt
- Package list export
- Turkish and English interface

## Quick start

1. **Enable debugging on your Mi Box:** Settings, Device Preferences, About, tap *Build* 7 times. Then Developer options and turn on **Network debugging**.
2. **Find the Mi Box IP address** in the network settings.
3. **Download** the build for your system from the [latest release](https://github.com/bxiefr/Mi-Box-Debloater/releases/latest) and run it on a computer in the same network.
   - **Windows:** `Mi-Box-Debloater-vX.Y.Z-windows-x64.zip`. Extract it and keep the `platform-tools` folder next to the exe. ADB is included, nothing else to install.
   - **Linux / macOS:** the `.tar.gz` for your system. ADB (`platform-tools`) must be on your `PATH`, or put a `platform-tools` folder next to the binary.
4. Enter the IP, press **Connect** and accept the debugging prompt on the TV the first time.
5. Review the selection and press **Debloat**.

## How removal works

Packages are removed for the current user only (`pm uninstall -k --user 0`), the APK stays on the system partition. Every run writes a `mibox_backup_*.json` file, and **Restore** brings the packages back with `cmd package install-existing`. Apps you installed yourself may need to be reinstalled from the Play Store, and the app tells you which ones.

## Build from source

```
cargo run --release
cargo test
```

Needs a recent stable Rust toolchain. On Linux you also need the usual X11/Wayland and OpenGL libraries.

## Releases

Pushing a tag like `v1.2.0` runs the GitHub Actions workflow, which tests, builds for Windows, Linux and macOS (Apple silicon) and publishes a release. It can also be started manually from the Actions tab.

## License

[MIT](LICENSE)
