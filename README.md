<div align="center">

# SORA BROWSER

**[🇬🇧 English](./README.md)** · **[🇹🇷 Türkçe](./README.tr.md)**

**A privacy-first, Zen-inspired desktop web browser built for calm focus, effortless tab management, transparent tracker protection, native Chrome extensions, smart automatic updates, and modern web hardware support.**

[![License](https://img.shields.io/badge/License-GPL--3.0-10B981?style=for-the-badge)](./LICENSE)
[![Source](https://img.shields.io/badge/Source-Open--Source-8B5CF6?style=for-the-badge)](#license--distribution)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20Linux-FF9966?style=for-the-badge)](#installation)
[![Languages](https://img.shields.io/badge/Languages-24%20Languages%20%2B%20RTL-10B981?style=for-the-badge)](#localization--accessibility)
[![Hardware](https://img.shields.io/badge/Web%20Drivers-WebHID%20%7C%20WebUSB%20%7C%20WebSerial%20%7C%20WebBT-38BDF8?style=for-the-badge)](#web-hardware-drivers)

Created and maintained by **[Yuheng Keqing (`@keqingexe`)](https://github.com/keqingexe)**

</div>

---

## Overview

**Sora Browser** pairs a distraction-free, floating-frame Zen workspace with a fast, GPU-accelerated modern browsing engine and built-in privacy protection. Crafted around the signature **Midnight Ember & Electric Coral** visual language, Sora keeps your tabs cleanly organized, your audio and video uninterrupted, and every blocked tracker visible at a glance.

> **Open-Source (GPL-3.0):** Sora Browser is free and open-source software licensed under the **GNU General Public License v3.0**. Official builds are published directly on **[Releases](https://github.com/keqingexe/Sora-Browser/releases)**.

![Sora Browser](./screenshots/sora-main.png)

---

## Installation

### Windows
1. Download `Sora-Browser-*-Setup.exe` from the [Releases](https://github.com/keqingexe/Sora-Browser/releases) page.
2. Run the installer and set **Sora Browser** as your default browser from **Settings**.
   > **Note on Windows SmartScreen:** Because Sora Browser is an independent open-source project without a paid EV code-signing certificate, Windows Defender SmartScreen may show *"Windows protected your PC"* on first launch. Click **More info → Run anyway** (all builds are compiled transparently from this repository via GitHub Actions).

### Linux (Ubuntu / Debian — `.deb`)
1. Download `Sora-Browser-*-linux-amd64.deb` from [Releases](https://github.com/keqingexe/Sora-Browser/releases).
2. Install via terminal:
   ```bash
   sudo apt install ./Sora-Browser-*-linux-amd64.deb
   ```

### Linux (Fedora / RHEL / openSUSE — `.rpm`)
1. Download `Sora-Browser-*-linux-x86_64.rpm` from [Releases](https://github.com/keqingexe/Sora-Browser/releases).
2. Install via terminal:
   ```bash
   sudo dnf install ./Sora-Browser-*-linux-x86_64.rpm
   ```

### Linux (Arch Linux / Other Distros — AppImage)
1. Download `Sora-Browser-*-x86_64.AppImage` from [Releases](https://github.com/keqingexe/Sora-Browser/releases).
2. Move it to a permanent directory and make it executable:
   ```bash
   mkdir -p ~/Applications
   mv ~/Downloads/Sora-Browser-*-x86_64.AppImage ~/Applications/SoraBrowser.AppImage
   chmod +x ~/Applications/SoraBrowser.AppImage
   ```
3. **Default Browser & Menu Integration:**
   - Open **Sora Browser → Settings** and click **Set as Default** (make sure the `.AppImage` is in its permanent folder first so the launcher path stays valid).
   - *Tip for Arch / Wayland users:* You can also integrate the AppImage cleanly into your application menu with **Gear Lever** or **AppImageLauncher**.

---

## Key Features

| Area | Highlights |
| :--- | :--- |
| **Zen Interface & Live Themes** | Floating viewport frame, collapsible animated sidebar, compact sidebar mode, animated omnibox with inline autocomplete, quick command palette (`Ctrl+K`), and 4 live switchable themes (*Midnight Ember & Electric Coral*, *Cyber Violet & Amethyst*, *Emerald & Liquid Gold*, *Zen Noir & Cream*). |
| **Seamless Multi-Tab Experience** | Smooth vertical tab list with drag-to-reorder, automatic background preservation so music and YouTube videos never reload or stutter when switching tabs, and clean single-tab reset when closing the last tab. |
| **Pinned Tabs & Bookmarks** | Persistent horizontal **Zen Pinned Tabs** grid with accidental-close protection, right-click pin/unpin controls, one-click address bar star (`★`) folder picker, inline bookmark renaming, and a collapsible **Bookmarks & Folders** drawer. |
| **Privacy Shield & AdBlocker** | Built-in ad, tracker, telemetry, and crypto-miner blocking; automatic tracking parameter cleanup (`utm_*`, `fbclid`, `gclid`, and more); live per-tab blocked counter with category breakdown (*Ads / Trackers / Telemetry*); per-site shield toggle; and YouTube ad protection. |
| **Security, Certificates & Backup** | Automatic HTTPS-Only upgrade, WebRTC IP leak protection, third-party cookie blocking, Global Privacy Control (`Sec-GPC`), clickable address-bar **SSL/TLS Certificate Viewer**, encrypted bookmarks & history backup/sync, and one-click Browsing Data Cleaner. |
| **Floating Media & Audio Engine** | Dedicated top-layer media control panel that floats above the page without shifting your layout — featuring a **0%–300% Volume Booster**, **150Hz Bass Boost**, Audio-Only mode, Picture-in-Picture (PiP), and playback controls. |
| **Chrome Web Store Extensions** | Install `.crx` extensions directly from the Chrome Web Store with one-click **"Install to Sora"** detection, paste an extension URL/ID, or load local `.crx` packages — complete with extension popups and content-script support. |
| **Web Hardware Drivers** | Out-of-the-box support for browser-based keyboard, mouse, and peripheral configurators via **WebHID**, **WebUSB**, **WebSerial**, and **WebBluetooth**. |
| **Smart Auto-Updater** | Automatically checks for updates matching your exact installation type (`.AppImage`, `.deb`, or `Setup.exe`) every 10 minutes — displaying a discreet one-click update button only when a newer release is available. |
| **Site Notifications & Modern Sound** | Built-in crystal notification chime with per-site notification permission controls inside **Settings**. |
| **24 Languages + RTL Support** | Automatic operating system language detection on first launch, full right-to-left (RTL) layout for Arabic, and instant language switching across 24 fully translated languages without restarting. |

---

## Interface & Workspace Experience

- **Minimal Title Bar:** Clean frameless header with quick sidebar toggle (`Ctrl+B`) and window controls.
- **Collapsible Zen Sidebar:** Keeps navigation, Media & Audio Engine, Workspaces, Bookmarks & Folders, Pinned Tabs, Vertical Tabs, Privacy Shield, Downloads, History, Extensions, and Settings within effortless reach.
- **Animated Top Address Bar:** Smart inline autocomplete combining frequent sites, browsing history, and past searches, plus one-click SSL inspection and bookmarking.

---

## Localization & Accessibility

Sora automatically detects your system language on first launch (defaulting to English if unmatched) and includes complete built-in support for **24 languages**:

`Türkçe` · `English` · `Deutsch` · `Français` · `Español` · `Italiano` · `Português` · `Русский` · `日本語` · `한국어` · `中文 (简体)` · `العربية (RTL)` · `हिन्दी` · `Nederlands` · `Polski` · `Svenska` · `Norsk` · `Dansk` · `Suomi` · `Українська` · `Čeština` · `Ελληνικά` · `Bahasa Indonesia` · `Tiếng Việt`

---

## Web Hardware Drivers

Sora supports browser-based hardware configurators (such as *Wooting Wootility*, *VIA/QMK*, *Vial*, *Keychron Launcher*, *Lamzu*, *Pulsar*, *VGN*, and *Attack Shark*) through built-in **WebHID**, **WebUSB**, **WebSerial**, and **WebBluetooth** device pickers. On Linux, make sure standard `udev` rules are configured for your peripheral so non-root access is permitted.

---

## Developer

- **Author & Maintainer:** Yuheng Keqing (`@keqingexe`)
- **Instagram:** [@kaiser.der_nacht](https://www.instagram.com/kaiser.der_nacht/)
- **Contact:** `yuhengkeqing.exe@gmail.com`

---

## License & Distribution

**GNU General Public License v3.0 (GPL-3.0-or-later)**

Copyright © 2026 **Yuheng Keqing (`@keqingexe`)**.

Sora Browser is free, open-source software:
- You are free to inspect, study, modify, and redistribute the source code under the terms of the **GNU GPL v3.0**.
- Contributions and issue reports are welcome on **[keqingexe/Sora-Browser](https://github.com/keqingexe/Sora-Browser)**.
- Official binaries are published automatically via GitHub Actions on **[Releases](https://github.com/keqingexe/Sora-Browser/releases)**.

See the full license text in [LICENSE](./LICENSE).
