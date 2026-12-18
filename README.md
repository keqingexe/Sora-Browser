<div align="center">

# SORA BROWSER

**[🇬🇧 English](./README.md)** · **[🇹🇷 Türkçe](./README.tr.md)**

**A privacy-first, Zen-inspired desktop web browser built for calm focus, effortless tab management, transparent tracker protection, native Chrome extensions, smart automatic updates, and modern web hardware support.**

[![License](https://img.shields.io/badge/License-GPL--3.0-10B981?style=for-the-badge)](./LICENSE)
[![Source](https://img.shields.io/badge/Source-Open--Source-8B5CF6?style=for-the-badge)](#license--distribution)
[![Platform](https://img.shields.io/badge/Platform-Linux-FF9966?style=for-the-badge)](#installation)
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

Official Linux builds are published on the [Releases](https://github.com/keqingexe/Sora-Browser/releases) page.

### Ubuntu / Debian (`.deb`)
1. Download `Sora-Browser-*-linux-amd64.deb` from [Releases](https://github.com/keqingexe/Sora-Browser/releases).
2. Install via terminal:
   ```bash
   sudo apt install ./Sora-Browser-*-linux-amd64.deb
   ```

### Fedora / RHEL / openSUSE (`.rpm`)
1. Download `Sora-Browser-*-linux-x86_64.rpm` from [Releases](https://github.com/keqingexe/Sora-Browser/releases).
2. Install via terminal:
   ```bash
   sudo dnf install ./Sora-Browser-*-linux-x86_64.rpm
   ```

### Arch Linux & Other Distros (`.AppImage`)
1. Download `Sora-Browser-*-x86_64.AppImage` from [Releases](https://github.com/keqingexe/Sora-Browser/releases).
2. Move it to a permanent directory and make it executable:
   ```bash
   mkdir -p ~/Applications
   mv ~/Downloads/Sora-Browser-*-x86_64.AppImage ~/Applications/SoraBrowser.AppImage
   chmod +x ~/Applications/SoraBrowser.AppImage
   ```
3. **Default Browser & Menu Integration:**
   - Open **Sora Browser → Settings** and click **Set as Default** (move the `.AppImage` to its permanent folder first so the launcher path stays valid).
   - *Tip for Arch / Wayland users:* You can also integrate the AppImage into your application menu with **Gear Lever** or **AppImageLauncher**.

---

## Key Features

| Area | Highlights |
| :--- | :--- |
| **Zen Interface & Live Themes** | Floating viewport frame, collapsible animated sidebar, compact sidebar mode, animated omnibox with inline autocomplete, quick command palette (`Ctrl+K`), and 4 live switchable themes (*Midnight Ember & Electric Coral*, *Cyber Violet & Amethyst*, *Emerald & Liquid Gold*, *Zen Noir & Cream*). |
| **Tabs, Workspaces & Memory Saver** | Vertical tab list with drag-to-reorder, workspaces, persistent pinned tabs, automatic tab hibernation to keep memory usage low, multi-window (`Ctrl+N`), private incognito windows (`Ctrl+Shift+N`), and a live Task Manager (`Shift+Esc`). |
| **Reading & Browsing Comfort** | Built-in distraction-free **Reader Mode**, per-site **Force Dark Mode** for bright pages, and integrated **PDF**, **DOCX**, and local media/file viewers. |
| **Privacy Shield & AdBlocker** | Built-in ad, tracker, telemetry, and crypto-miner blocking; automatic tracking parameter cleanup (`utm_*`, `fbclid`, `gclid`, and more); live per-tab blocked counter with category breakdown; and one-click per-site shield toggle. |
| **Security & Password Vault** | Local encrypted **Password Manager** with smart save & autofill prompts, automatic HTTPS-Only upgrade, WebRTC IP leak protection, third-party cookie blocking, clickable **SSL/TLS Certificate Viewer**, certificate management, and one-click browsing data cleanup. |
| **Easy Migration** | Import bookmarks, browsing history, cookies, and saved logins from Chrome, Firefox, Brave, Zen, Edge, Chromium, Vivaldi, or Opera in one click. |
| **Media, Codecs & Audio Engine** | Full modern web media playback with Widevine DRM support plus a floating media control panel featuring a **0%–300% Volume Booster**, **150Hz Bass Boost**, Audio-Only mode, per-tab mute, and Picture-in-Picture (PiP). |
| **Chrome Web Store Extensions** | Install `.crx` extensions from the Chrome Web Store, paste an extension URL/ID, or load local `.crx` packages with popup and content-script support. |
| **Web Hardware Drivers** | Out-of-the-box support for browser-based keyboard, mouse, and peripheral configurators via **WebHID**, **WebUSB**, **WebSerial**, and **WebBluetooth**. |
| **Smart Auto-Updater** | Automatically detects your installation format (`.AppImage`, `.deb`, or `.rpm`) and notifies you with a discreet one-click update button when a new release is available. |
| **24 Languages + RTL Support** | Automatic system language detection on first launch, full right-to-left (RTL) layout for Arabic, and instant switching across 24 translated languages without restarting. |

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
