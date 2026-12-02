<div align="center">

# VELLUM BROWSER

**[🇬🇧 English](./README.md)** · **[🇹🇷 Türkçe](./README.tr.md)**

**A privacy-first, Zen-inspired desktop web browser built for calm focus, effortless tab management, transparent tracker protection, native Chrome extensions, and modern web hardware support.**

[![License](https://img.shields.io/badge/License-Proprietary%20%7C%20All%20Rights%20Reserved-FF5E5B?style=for-the-badge)](./LICENSE)
[![Distribution](https://img.shields.io/badge/Source-Closed--Source-131620?style=for-the-badge)](#license--distribution)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20Linux-FF9966?style=for-the-badge)](#installation)
[![Languages](https://img.shields.io/badge/Languages-24%20Languages%20%2B%20RTL-10B981?style=for-the-badge)](#localization--accessibility)
[![Hardware](https://img.shields.io/badge/Web%20Drivers-WebHID%20%7C%20WebUSB%20%7C%20WebSerial%20%7C%20WebBT-38BDF8?style=for-the-badge)](#web-hardware-drivers)

Created and maintained by **[Yuheng Keqing (`@keqingexe`)](https://github.com/keqingexe)**

</div>

---

## Overview

**Vellum Browser** pairs a distraction-free, floating-frame Zen workspace with a fast modern browsing engine and built-in privacy protection. Crafted around the signature **Midnight Ember & Electric Coral** visual language, Vellum keeps your tabs cleanly organized, your audio and video uninterrupted, and every blocked tracker visible at a glance.

> **Proprietary Software Notice:** Vellum Browser is **closed-source software** (**All Rights Reserved**). Source code is not public, and external pull requests, forks, or unofficial redistributions are not accepted. Official builds are distributed exclusively through the **[Releases](https://github.com/keqingexe/Vellum-Browser/releases)** page.

---

## Installation

### Windows
1. Download the `Vellum Browser Setup *.exe` installer (or the Portable `.exe`) from the [Releases](https://github.com/keqingexe/Vellum-Browser/releases) page.
2. Run the installer and set Vellum Browser as your default browser from **Settings**.

### Linux (Ubuntu / Debian)
1. Download the `.deb` package from [Releases](https://github.com/keqingexe/Vellum-Browser/releases).
2. Install via terminal:
   ```bash
   sudo apt install ./vellum-browser-desktop_*.deb
   ```

### Linux (Arch Linux / Other Distros — AppImage)
1. Download the `.AppImage` file from [Releases](https://github.com/keqingexe/Vellum-Browser/releases).
2. Move it to a permanent directory and make it executable:
   ```bash
   mkdir -p ~/Applications
   mv ~/Downloads/Vellum-Browser-*.AppImage ~/Applications/VellumBrowser.AppImage
   chmod +x ~/Applications/VellumBrowser.AppImage
   ```
3. **Default Browser & Menu Integration:**
   - Open **Vellum Browser → Settings** and click **Make Default Browser** (make sure the `.AppImage` is in its permanent folder first so the launcher path stays valid).
   - *Tip for Arch / Wayland users:* You can also integrate the AppImage cleanly into your application menu with **Gear Lever** or **AppImageLauncher**.

---

## Key Features

| Area | Highlights |
| :--- | :--- |
| **Zen Interface & Live Themes** | Floating viewport frame, collapsible animated sidebar, compact sidebar mode, quick command palette (`Ctrl+K`), and 4 live switchable themes (*Midnight Ember & Electric Coral*, *Cyber Violet & Amethyst*, *Emerald & Liquid Gold*, *Zen Noir & Cream*). |
| **Seamless Multi-Tab Experience** | Smooth vertical tab list with drag-to-reorder, automatic background preservation so music and YouTube videos never reload or stutter when switching tabs, and clean single-tab reset when closing the last tab. |
| **Pinned Tabs & Bookmarks** | Persistent horizontal **Zen Pinned Tabs** grid with accidental-close protection, right-click pin/unpin controls, one-click address bar star (`★`) folder picker, and a collapsible **Bookmarks & Folders** drawer. |
| **Privacy Shield & AdBlocker** | Built-in ad, tracker, telemetry, and crypto-miner blocking; automatic tracking parameter cleanup (`utm_*`, `fbclid`, `gclid`, and more); live per-tab blocked counter with category breakdown (*Ads / Trackers / Telemetry*); per-site shield toggle; and YouTube ad protection. |
| **Security & Data Control** | Automatic HTTPS-Only upgrade, WebRTC IP leak protection, third-party cookie blocking, Global Privacy Control (`Sec-GPC`), built-in **SSL/TLS Certificate Viewer**, and one-click Browsing Data Cleaner. |
| **Floating Media & Audio Engine** | Dedicated top-layer media control panel that floats above the page without shifting your layout — featuring a **0%–300% Volume Booster**, **150Hz Bass Boost**, Audio-Only mode, Picture-in-Picture (PiP), and playback controls. |
| **Chrome Web Store Extensions** | Install extensions directly from the Chrome Web Store with one-click **"Install to Vellum"** detection, paste an extension URL/ID, or load unpacked extensions — complete with extension popups and proxy/privacy extension compatibility. |
| **Web Hardware Drivers** | Out-of-the-box support for browser-based keyboard, mouse, and peripheral configurators via **WebHID**, **WebUSB**, **WebSerial**, and **WebBluetooth**. |
| **Downloads & Browsing History** | Real-time floating download manager with live progress, pause/resume/cancel, and *"Show in Folder"* integration; plus a searchable chronological history manager. |
| **24 Languages + RTL Support** | Automatic operating system language detection on first launch, full right-to-left (RTL) layout for Arabic, and instant language switching from Settings without restarting. |

---

## Interface & Workspace Experience

- **Minimal Title Bar:** Clean frameless header with quick sidebar toggle (`Ctrl+B`) and window controls.
- **Collapsible Zen Sidebar:** Keeps navigation, URL/Command Bar (`Ctrl+K`), Media & Audio Engine, Workspaces, Bookmarks & Folders, Pinned Tabs, Vertical Tabs, Privacy Shield, Downloads, History, Extensions, and Settings within effortless reach.
- **Floating Viewport:** Frames every webpage cleanly with rounded edges (or full edge-to-edge mode via Settings) alongside native pages for New Tab, Settings, History, Extensions, and About.

---

## Localization & Accessibility

Vellum automatically detects your system language on first launch (defaulting to English if unmatched) and includes built-in support for **24 languages**:

`Türkçe` · `English` · `Deutsch` · `Français` · `Español` · `Italiano` · `Português` · `Русский` · `日本語` · `한국어` · `中文 (简体)` · `العربية (RTL)` · `हिन्दी` · `Nederlands` · `Polski` · `Svenska` · `Norsk` · `Dansk` · `Suomi` · `Українська` · `Čeština` · `Ελληνικά` · `Bahasa Indonesia` · `Tiếng Việt`

---

## Web Hardware Drivers

Vellum supports browser-based hardware configurators (such as *Wooting Wootility*, *VIA/QMK*, *Vial*, *Keychron Launcher*, *Lamzu*, *Pulsar*, *VGN*, and *Attack Shark*) through built-in **WebHID**, **WebUSB**, **WebSerial**, and **WebBluetooth** device pickers. On Linux, make sure standard `udev` rules are configured for your peripheral so non-root access is permitted.

---

## Developer

- **Author & Maintainer:** Yuheng Keqing (`@keqingexe`)
- **GitHub:** [https://github.com/keqingexe](https://github.com/keqingexe)

---

## License & Distribution

**Proprietary Software — All Rights Reserved.**

Copyright © 2026 **Yuheng Keqing (`@keqingexe`)**.

Vellum Browser is **closed-source proprietary software**:
- Unauthorized copying, redistribution, modification, reverse engineering, decompilation, or creation of derivative works is strictly prohibited.
- External pull requests, community forks, and unofficial repackaged builds are **not accepted**.
- Official binaries are distributed **exclusively through official [Releases](https://github.com/keqingexe/Vellum-Browser/releases)** published by the copyright holder.

See the full legal terms in [LICENSE](./LICENSE).
