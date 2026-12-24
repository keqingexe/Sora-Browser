<div align="center">

# SORA BROWSER

**[🇬🇧 English](./README.md)** · **[🇹🇷 Türkçe](./README.tr.md)**

**A privacy-first, open-source Linux desktop web browser built with Rust and CEF 158 — featuring Glance floating link previews, a 5-band Sora Audio Studio equalizer, a local Ollama & BYOK AI sidebar, vertical workspaces, transparent tracker blocking, Chrome extension support, and modern web hardware drivers.**

[![License](https://img.shields.io/badge/License-GPL--3.0-10B981?style=for-the-badge)](./LICENSE)
[![Source](https://img.shields.io/badge/Source-Open--Source-8B5CF6?style=for-the-badge)](#license--distribution)
[![Platform](https://img.shields.io/badge/Platform-Linux-FF9966?style=for-the-badge)](#installation)
[![Engine](https://img.shields.io/badge/Engine-Rust%20%2B%20CEF%20158-38BDF8?style=for-the-badge)](#linux-compatibility--sandboxing)
[![Languages](https://img.shields.io/badge/Languages-24%20Languages%20%2B%20RTL-10B981?style=for-the-badge)](#localization--accessibility)
[![Hardware](https://img.shields.io/badge/Web%20Drivers-WebHID%20%7C%20WebUSB%20%7C%20WebSerial%20%7C%20WebBT-38BDF8?style=for-the-badge)](#web-hardware-drivers)

Created and maintained by **[Yuheng Keqing (`@keqingexe`)](https://github.com/keqingexe)**

</div>

---

## Overview

**Sora Browser** combines a clean, distraction-free desktop workspace with a fast, GPU-accelerated **Rust + CEF 158 (Chromium)** browsing engine and built-in privacy protection. Built around the signature **Midnight Ember & Electric Coral** visual language, Sora keeps your tabs and workspaces organized, enhances audio and video playback with a dedicated studio equalizer, gives you an optional private AI assistant powered by your own Ollama instance or API key, and shows every blocked tracker at a glance.

> **Open-Source (GPL-3.0):** Sora Browser is free and open-source software licensed under the **GNU General Public License v3.0**. Official Linux packages are built via GitHub Actions and published directly on **[Releases](https://github.com/keqingexe/Sora-Browser/releases)**.

![Sora Browser](./screenshots/sora-main.png)

---

## Installation

Official Linux builds are published on the [Releases](https://github.com/keqingexe/Sora-Browser/releases) page, complete with `SHA256SUMS.txt` verification hashes.

### Ubuntu / Debian (`.deb`)
1. Download `Sora-Browser-*-linux-amd64.deb` from [Releases](https://github.com/keqingexe/Sora-Browser/releases).
2. Install via terminal:
   ```bash
   sudo apt install ./Sora-Browser-*-linux-amd64.deb
   ```

### Fedora / RHEL / openSUSE (`.rpm`)
1. Download `Sora-Browser-*-linux-x86_64.rpm` from [Releases](https://github.com/keqingexe/Sora-Browser/releases).
2. Install via terminal:
   - **Fedora / RHEL / Nobara / Rocky / Alma:**
     ```bash
     sudo dnf install ./Sora-Browser-*-linux-x86_64.rpm
     ```
   - **openSUSE:**
     ```bash
     sudo zypper install ./Sora-Browser-*-linux-x86_64.rpm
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

### Portable Archive (`.tar.gz`)
1. Download `Sora-Browser-*-linux-x86_64.tar.gz` from [Releases](https://github.com/keqingexe/Sora-Browser/releases).
2. Extract and run:
   ```bash
   tar -xzf Sora-Browser-*-linux-x86_64.tar.gz -C ~/Applications/sora-browser
   ~/Applications/sora-browser/sora-app
   ```

### Flatpak / Flathub
A Flatpak manifest and wrapper scripts are maintained under [`packaging/flathub/`](./packaging/flathub/) in this repository. Sora is actively improving Flatpak/bubblewrap compatibility in preparation for Flathub review and listing.

---

## Key Features

| Area | Highlights |
| :--- | :--- |
| **Clean Interface & Live Themes** | Frameless window with a draggable top title bar and native controls, collapsible animated sidebar, compact sidebar mode, animated omnibox with inline autocomplete, quick command palette (`Ctrl+K`), persistent window geometry, and 4 live switchable themes (*Midnight Ember & Electric Coral*, *Cyber Violet & Amethyst*, *Emerald & Liquid Gold*, *Noir & Cream*). |
| **Glance Link Preview** | Preview any link in a floating overlay without leaving your current tab (`Alt+Click` or right-click → *Open in Glance*). Dismiss with `Esc` or promote the preview directly into a full tab. |
| **Sora AI Sidebar** | Built-in optional AI panel supporting both **local Ollama models** (auto-discovered from your local endpoint) and **Bring-Your-Own-Key (BYOK) APIs** (*Gemini*, *Claude*, *OpenAI*, or any OpenAI-compatible custom endpoint) with optional active-page context extraction. |
| **Tabs, Workspaces & Multi-Window** | Vertical tab list with drag-to-reorder, workspaces, persistent pinned tabs, automatic tab hibernation to keep memory usage low, unlimited simultaneous windows (`Ctrl+N`), private incognito windows (`Ctrl+Shift+N`), and a live Task Manager (`Shift+Esc`). |
| **Sora Audio Studio 2.0** | Floating media control panel with a **5-band equalizer**, one-click audio presets (*Flat*, *Music*, *Bass*, *Voice*, *Gaming*), **0%–400% Volume Booster**, **150Hz Bass Boost**, Audio-Only mode, per-tab mute, and Picture-in-Picture (PiP). |
| **Reading & Built-in Viewers** | Distraction-free **Reader Mode**, per-site **Force Dark Mode** for bright pages, global page zoom (`Ctrl+` / `Ctrl-`), and integrated **PDF**, **DOCX**, JSON/CSV/code/image/media viewers. |
| **Privacy Shield & AdBlocker** | Built-in `adblock-rust` ad, tracker, telemetry, and crypto-miner blocking; automatic tracking parameter cleanup (`utm_*`, `fbclid`, `gclid`, and more); live per-tab blocked counter with category breakdown; and one-click per-site shield toggle. |
| **Security & Password Vault** | Local encrypted **Password Manager** with smart save & autofill prompts, automatic HTTPS-Only upgrade, WebRTC IP leak protection, third-party cookie blocking, clickable **SSL/TLS Certificate Viewer**, certificate management, and one-click browsing data cleanup. |
| **Easy Migration** | Import bookmarks, browsing history, cookies, and saved logins from Chrome, Firefox, Brave, Edge, Chromium, Vivaldi, Opera, and other compatible Chromium/Firefox profiles in one click. |
| **Media & Proprietary Codecs** | Full modern web media playback (H.264/AAC/MP3 via CEF 158) with Widevine DRM auto-detection support (`UserData/WidevineCdm`). |
| **Chrome Web Store Extensions** | Install `.crx` extensions from the Chrome Web Store, paste an extension URL/ID, or load local `.crx` packages with popup and content-script support. |
| **Web Hardware Drivers** | Out-of-the-box support for browser-based keyboard, mouse, and peripheral configurators via **WebHID**, **WebUSB**, **WebSerial**, and **WebBluetooth**. |
| **Smart Auto-Updater** | Automatically detects your installation format (`.AppImage`, `.deb`, or `.rpm`), verifies `SHA256SUMS.txt`, and offers a discreet one-click update button when a new release is available. |
| **24 Languages + RTL Support** | Automatic system language detection on first launch, full right-to-left (RTL) layout for Arabic, and instant switching across 24 translated languages without restarting. |

---

## Interface & Workspace Experience

- **Draggable Top Title Bar:** Clean frameless header bar that lets you move the window naturally, toggle the sidebar (`Ctrl+B`), open the Sora AI panel, and access minimize, maximize/restore, and close controls.
- **Persistent Window Geometry:** Opens maximized on first launch and remembers your exact last window size, position, and maximized state on subsequent launches across single and multi-monitor setups.
- **Collapsible Vertical Sidebar:** Keeps navigation, Media & Audio Studio, Workspaces, Bookmarks & Folders, Pinned Tabs, Vertical Tabs, Privacy Shield, Downloads, History, Extensions, and Settings within effortless reach.
- **Smart Top Address Bar:** Inline autocomplete combining frequent sites, browsing history, and past searches, plus one-click SSL inspection and bookmarking.
- **Glance Floating Preview:** Quick floating overlay for checking references, articles, and links without cluttering your tab bar.

---

## Sora AI & Privacy

The **Sora AI** sidebar is completely optional and designed around user control:

- **Local Ollama Mode:** Connect directly to your local Ollama server, automatically list installed models, and chat with zero cloud dependency.
- **BYOK API Mode:** Bring your own API key for **Google Gemini**, **Anthropic Claude**, **OpenAI**, or any **custom OpenAI-compatible HTTPS endpoint**.
- **Privacy Safeguards:** API keys are masked in the UI and never logged in full. Plain HTTP is blocked for remote endpoints so credentials are never sent unencrypted over the network.
- **Active Page Context:** Optionally extract readable text from the active tab when you ask Sora AI to summarize or answer questions about a page.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+B` | Toggle sidebar |
| `Ctrl+K` | Open quick command palette |
| `Ctrl+N` | Open a new independent window |
| `Ctrl+Shift+N` | Open a new incognito window |
| `Alt+Click` | Open link in **Glance** floating preview |
| `Esc` | Close **Glance** preview |
| `Shift+Esc` | Open live Task Manager |
| `Ctrl++` / `Ctrl+-` | Zoom active page in / out |

---

## Localization & Accessibility

Sora automatically detects your system language on first launch (defaulting to English if unmatched) and includes complete built-in support for **24 languages**:

`Türkçe` · `English` · `Deutsch` · `Français` · `Español` · `Italiano` · `Português` · `Русский` · `日本語` · `한국어` · `中文 (简体)` · `العربية (RTL)` · `हिन्दी` · `Nederlands` · `Polski` · `Svenska` · `Norsk` · `Dansk` · `Suomi` · `Українська` · `Čeština` · `Ελληνικά` · `Bahasa Indonesia` · `Tiếng Việt`

---

## Web Hardware Drivers

Sora supports browser-based hardware configurators (such as *Wooting Wootility*, *VIA/QMK*, *Vial*, *Keychron Launcher*, *Lamzu*, *Pulsar*, *VGN*, and *Attack Shark*) through built-in **WebHID**, **WebUSB**, **WebSerial**, and **WebBluetooth** device pickers. On Linux, make sure standard `udev` rules are configured for your peripheral so non-root access is permitted.

---

## Linux Compatibility & Sandboxing

Sora is engineered to install and launch reliably across modern Linux distributions:

- **`.deb` (Ubuntu / Debian):** Declares complete runtime dependencies with dual `t64` alternatives (compatible with Ubuntu 22.04, Ubuntu 24.04+, Debian 12/13, Linux Mint, and Pop!_OS), plus `postinst` / `postrm` desktop and icon cache integration.
- **`.rpm` (Fedora / RHEL / openSUSE):** Uses complete, distro-agnostic ELF soname `Requires` (`lib*.so.*()(64bit)`) verified in CI via `rpm -qpR`, working cleanly across Fedora, RHEL, Rocky, AlmaLinux, Nobara, Bazzite, and openSUSE.
- **`.AppImage` & `.tar.gz`:** Bundles `RPATH=$ORIGIN` so renderer and GPU subprocesses always locate `libcef.so` cleanly, and ships full desktop action entries.
- **Automatic Sandbox Detection:** On Linux, Sora automatically enables Chromium's sandbox when a setuid `chrome-sandbox` or unprivileged user namespaces are available, and gracefully falls back to `--no-sandbox --no-zygote` inside **Flatpak** (bubblewrap), **AppImage** (`nosuid` FUSE), **Ubuntu 24.04+** (AppArmor userns restrictions), hardened Debian kernels, root sessions, or containers — preventing startup crashes while keeping `SORA_NO_SANDBOX=1` / `SORA_ENABLE_SANDBOX=1` overrides available.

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
