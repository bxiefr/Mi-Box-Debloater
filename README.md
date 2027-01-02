<div align="center">

<img width="300" height="300" alt="logo" src="https://github.com/user-attachments/assets/df5cbc5c-ae15-4703-9751-b50fcd97082a" />

# Mi Box Debloater

**Debloater & optimizer for Xiaomi Mi Box / Android TV, with a simple desktop GUI. Rust + egui, single binary.**

[![Release](https://img.shields.io/github/v/release/bxiefr/Mi-Box-Debloater?logo=github&color=2ea44f)](https://github.com/bxiefr/Mi-Box-Debloater/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/bxiefr/Mi-Box-Debloater/build.yml?logo=githubactions&logoColor=white&label=build)](https://github.com/bxiefr/Mi-Box-Debloater/actions/workflows/build.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-2024-orange?logo=rust)](https://www.rust-lang.org/)

**English** · [Türkçe](README.tr.md)

[Download](https://github.com/bxiefr/Mi-Box-Debloater/releases/latest) · [Report a bug](https://github.com/bxiefr/Mi-Box-Debloater/issues)

<br>

<p align="center">
  <img src="docs/box1.png" alt="Xiaomi Mi Box 1" height="110">
  &nbsp;
  <img src="docs/box2.png" alt="Xiaomi Mi Box 2" height="110">
  &nbsp;
  <img src="docs/box3.png" alt="Xiaomi Mi Box 3" height="110">
  &nbsp;
  <img src="docs/stick1.png" alt="Xiaomi Mi TV Stick 1" height="110">
  &nbsp;
  <img src="docs/stick2.png" alt="Xiaomi Mi TV Stick 2" height="110">
  &nbsp;
  <img src="docs/stick3.png" alt="Xiaomi Mi TV Stick 3" height="110">
</p>
<p align="center"><sub>Representative device images.</sub></p>

</div>

---

## Why?

Mi Box ships with apps you never asked for: Mi TV+, Mi Music, analytics services, preinstalled streaming apps and more. This tool removes or freezes them over your network, without root and without cables, and keeps a backup you can restore any time.

<p align="center">
  <img src="docs/ui-debloat.png" alt="Debloat tab" width="49%"> <img src="docs/ui-remote.png" alt="Remote tab" width="49%">
</p>
<p align="center"><sub>Interface screenshots captured against a simulated device.</sub></p>

## Features

- **Remove or Freeze.** Remove uninstalls for the current user (`pm uninstall -k --user 0`). Freeze only disables the app (`pm disable-user --user 0`) and is fully reversible.
- **Presets.** Light, Telemetry and Max Perf pick a sensible set in one click. You can also tick packages by hand, grouped by category with a Safe / Optional label.
- **JSON profiles.** Save your selection as `mibox_profile_*.json` and load it on another box. Protected packages are filtered out on load.
- **Backup and restore.** A JSON backup lists removed and frozen packages separately plus your animation scales. It is written right after each run (even if you cancel) and **Quick restore** in the top bar undoes the last run.
- **Leftover cleanup.** After a removal the app scans `/sdcard/Download` for `.apk`, `.apkm`, `.xapk`, `.tmp` and `.log` files and the `Android/data`, `obb` and `media` folders of the removed packages. You choose what to delete, and every path is checked against an allow-list first.
- **Safety net.** Protected packages (launcher, settings, Play Services, `com.droidlogic*` and more) can never be removed. Dry-run, a confirmation dialog and a cancel button are included.
- **Devices.** Save several boxes with labels in `mibox_devices.json` and find them with **Scan LAN** (looks for ADB on port 5555 in your /24 network).
- **Device info and tuning.** Model, Android version, free `/data` and live RAM, cache trimming, animation speed (0.0x / 0.5x / 1.0x), optional dexopt and an optional reboot afterwards.
- **Remote tab.** D-Pad, system and media keys, text input and PNG screenshots (`mibox_screenshot_*.png`).
- **Package list.** Search, Safe / Optional filter, show packages that are not on the device, export to a text file, and copy unknown packages for a GitHub issue.
- **Update check.** The app tells you when a newer release is available.
- **Live log** panel, also written to `mibox_debloater.log`. Turkish and English interface, powered by [Project Fluent](https://projectfluent.org/).

## Quick start

1. **Enable debugging on your Mi Box:** Settings, Device Preferences, About, tap *Build* 7 times. Then Developer options and turn on **Network debugging**.
2. **Find the Mi Box IP address** in the network settings (or use **Scan LAN** in the app).
3. **Download** the build for your system from the [latest release](https://github.com/bxiefr/Mi-Box-Debloater/releases/latest) and run it on a computer in the same network. Release archives include ADB (`platform-tools`), so there is nothing else to install. Keep the `platform-tools` folder next to the app.
  - Windows: `Mi-Box-Debloater-vX.Y.Z-windows-x64.zip`
  - Linux: `...-linux-x64.tar.gz`
  - macOS (Apple silicon): `...-macos-arm64.tar.gz`
4. Enter the IP, press **Connect** and accept the debugging prompt on the TV the first time.
5. Pick a preset or your own selection, then press **Debloat**.

## How removal works

Packages are removed for the current user only, the APK stays on the system partition and a factory reset brings every system app back. **Restore** brings packages back with `cmd package install-existing` (removed) or `pm enable` (frozen). Apps you installed yourself may need to be reinstalled from the Play Store, and the app tells you which ones. Use it at your own risk; starting with the Light preset and Dry-run is a good idea.

## Where files are saved

Everything is written to the folder you launch the app from: `mibox_backup_*.json`, `mibox_profile_*.json`, `mibox_screenshot_*.png`, `mibox_packages_*.txt`, `mibox_devices.json` and `mibox_debloater.log`.

## Translations

Translations are split by purpose (Fluent format):

- **App:** `src/locales/<lang>/*.ftl`, one file per screen: `common`, `debloat`, `restore`, `device`, `remote`, `leftovers` and `log` (the live log lines). They are compiled into the binary.
- **Website:** `docs/i18n/<lang>.ftl` (`site-*` keys). The site is served from `docs/`, so it keeps its own files; the few app labels it quotes live in `site-ref-*` messages and a test fails if they drift from the app.

The app picks your system language on first launch (English if it is not supported) and remembers a manual choice in `mibox_settings.json`. If a translation is missing some texts, those fall back to English and the app shows how many. Package names on the site live in the same `.ftl` files (`site-pkg-*`).

To fix a translation, edit the matching `.ftl` file. To add a language, copy `src/locales/en/` and `docs/i18n/en.ftl`, translate the values (keep the keys), add a variant to `Lang` in `src/i18n.rs` (plus its file list), a button entry in `src/main.rs` and the code in `LANGS` in `docs/index.html`. To preview the site locally run `python3 -m http.server -d docs` (the page fetches the `.ftl` files). `cargo test` checks that every language has the same keys, that no message is duplicated or unused and that every key used in the app and the website exists. Non-Latin scripts (Arabic, CJK) also need a font added to egui.

## Contributing packages

Found a package that is missing from the list? Use **Copy unknown packages** in the Package list tab and paste it into an [issue](https://github.com/bxiefr/Mi-Box-Debloater/issues). The package table lives in `src/data.rs`.

## Build from source

```
cargo run --release
cargo test
```

Needs a recent stable Rust toolchain. On Linux you also need the usual X11/Wayland and OpenGL libraries, and ADB on your `PATH` or in a `platform-tools` folder next to the binary.

## Releases

Pushing a tag like `v1.2.0` runs the GitHub Actions workflow, which runs clippy and tests, builds for Windows, Linux and macOS (Apple silicon) with `platform-tools` bundled and publishes a release. It can also be started manually from the Actions tab.

## License

[MIT](LICENSE)
