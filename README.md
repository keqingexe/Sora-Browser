<div align="center">

# VELLUM BROWSER

**A privacy-first, Zen-inspired desktop web browser engineered for fluid multi-tab isolation, transparent tracking protection, native Chromium extension support, and hardware web drivers.**

[![License](https://img.shields.io/badge/License-Proprietary%20%7C%20All%20Rights%20Reserved-FF5E5B?style=for-the-badge)](./LICENSE)
[![Distribution](https://img.shields.io/badge/Source-Closed--Source-131620?style=for-the-badge)](#license--distribution)
[![Engine](https://img.shields.io/badge/Engine-Electron%20%2B%20Chromium%20%2B%20Rust-FF9966?style=for-the-badge)](#architecture--technology-stack)
[![Languages](https://img.shields.io/badge/i18n-24%20Languages%20%2B%20RTL-10B981?style=for-the-badge)](#localization--accessibility)
[![Hardware](https://img.shields.io/badge/Drivers-WebHID%20%7C%20WebUSB%20%7C%20WebSerial%20%7C%20WebBT-38BDF8?style=for-the-badge)](#web-hardware-drivers)

Created and maintained by **[Yuheng Keqing (`@keqingexe`)](https://github.com/keqingexe)**

</div>

---

## Overview

**Vellum Browser** combines a distraction-free, floating-frame Zen workspace with deep Chromium engine capabilities and a Rust core foundation. Designed around the signature **Midnight Ember & Electric Coral** (`#0B0C10` → `#131620` canvas with `#FF5E5B` → `#FF9966` coral accents) aesthetic, Vellum keeps every tab isolated, every media stream uninterrupted, and every blocked network tracker transparently auditable in real time.

> **Proprietary Notice:** Vellum Browser is **closed-source software** (**All Rights Reserved**). Source contributions, public forks, and unauthorized redistributions are not accepted. Authorized builds are provided exclusively via official **Releases**.

---

## Feature Matrix

| Pillar | Capabilities |
| :--- | :--- |
| **Zen Workspace & Themes** | 8px floating viewport frame, collapsible animated sidebar, 4 live switchable themes (*Midnight Ember & Electric Coral*, *Cyber Violet & Amethyst*, *Emerald & Liquid Gold*, *Zen Noir & Cream*), compact sidebar mode, crisp no-blur search input. |
| **True Multi-Tab Isolation** | Dedicated `WebContentsView` per tab stored in a persistent map; switching tabs detaches/attaches views without reloading or interrupting background YouTube/media playback. Atomic last-tab close guarantees a single clean New Tab. |
| **Pinned Tabs & Bookmarks** | Persistent horizontal **Zen Pinned Tabs** grid with site favicons, accidental-close protection, right-click pin/unpin menu, address-bar star (`★`) folder picker, and collapsible **Bookmarks & Folders** drawer. |
| **Privacy Shield & AdBlocker** | `webRequest.onBeforeRequest` blocking across 200+ ad, tracker, telemetry, and crypto-miner domains; URL tracking parameter stripping (`utm_*`, `fbclid`, `gclid`, etc.); live per-tab blocked domain log & category breakdown (*Ads / Trackers / Telemetry*); per-site toggle; YouTube ad-skip & general cosmetic CSS filtering. |
| **Security & Certificates** | Automatic HTTPS-Only upgrade, WebRTC IP leak protection (`default_public_interface_only`), third-party cookie stripping, `Sec-GPC: 1`, built-in **SSL/TLS Certificate Viewer** (`tls.rootCertificates`), and one-click Browsing Data Cleaner. |
| **Floating Media & Audio Engine** | Transparent top-layer overlay that floats above the active page without shifting or shrinking the viewport; Web Audio API **0%–300% Volume Booster** (`GainNode`), **150Hz Bass Boost** (`BiquadFilterNode`), Audio-Only mode, Picture-in-Picture (`requestPictureInPicture`), and media transport controls. |
| **Chromium Extensions & `.crx` Installer** | Zero-dependency Node.js CRX2/CRX3 downloader & ZIP extractor; install directly via Chrome Web Store URL/ID, one-click **"Install to Vellum"** detection on `chromewebstore.google.com/detail/`, or Unpacked folder loader; frameless blur-to-dismiss `default_popup` windows; Chrome Extension API compatibility layer (`chrome.proxy` → `session.setProxy`, `chrome.privacy`, `chrome.notifications`, `chrome.browsingData`, `chrome.management`, `chrome.alarms`, etc.). |
| **Web Hardware Drivers** | Native permission & device pickers for **WebHID**, **WebUSB**, **WebSerial**, and **WebBluetooth** — enabling browser-based keyboard & mouse configurators (Wooting Wootility, VIA/QMK, Vial, Keychron Launcher, Lamzu, Pulsar, VGN, Attack Shark, etc.). |
| **Native Context Menu & Downloads** | Dynamic right-click context menu (links, images, selected text search, editable inputs, page navigation, `view-source:`, Inspect Element) and a real `will-download` manager with live progress, pause/cancel, and OS *"Show in Folder"* integration. |
| **Search & Browsing History** | Automatic visit tracking (`did-navigate`, `did-navigate-in-page`, `page-title-updated`), deduplicated chronological history, New Tab search dropdown, and searchable `vellum://history` manager. |
| **24-Language i18n + RTL** | Zero-dependency typed translation engine covering **24 languages** with automatic OS locale detection (`app.getLocale()`), full Arabic RTL (`dir="rtl"`) layout support, and live Wayland-friendly custom dropdown switching. |

---

## Architecture & Technology Stack

Vellum separates its frameless desktop shell, native Chromium views, privacy/extension runtime, and Rust core into clean layers:

```text
VellumBrowser/
├── Cargo.toml                     # Rust workspace manifest
├── crates/                        # Rust core modules (IPC, tab lifecycle, SQLite storage, runtime)
├── electron/
│   ├── main.cjs                   # BaseWindow host, multi-WebContentsView manager, context menu,
│   │                              # download engine, WebHID/USB/Serial/BT, & extension runtime
│   ├── preload.cjs                # Isolated contextBridge IPC layer
│   ├── privacy.cjs                # 200+ rule AdBlocker, tracking param stripper & cosmetic CSS
│   ├── crxInstaller.cjs           # Pure Node.js CRX2/CRX3 downloader & Central-Directory ZIP extractor
│   ├── extensionPreload.cjs       # Chrome Extension API bridge (chrome.proxy, privacy, notifications...)
│   ├── mediaScript.cjs            # Injected Web Audio API (GainNode + 150Hz BiquadFilter) & PiP script
│   ├── mediaPopover.html          # Transparent top-layer floating Media & Audio Engine
│   └── downloadsPopover.html      # Transparent top-layer floating Downloads panel
└── ui/
    └── src/
        ├── App.tsx                # Workspace orchestration, tab lifecycle & IPC state
        ├── components/            # ZenSidebar, NewTabView, WebViewport, SettingsView, CommandPalette...
        ├── hooks/                 # useSettings, useSearchHistory, useTopSites
        ├── i18n/                  # 24-language dictionary & LanguageContext (RTL-aware)
        ├── ipc/                   # Typed bridge (vesperBridge.ts)
        └── styles/                # Live CSS custom properties for all 4 themes
```

### Core Technologies
- **Desktop & Browser Engine:** Electron (`BaseWindow` + `WebContentsView`), Chromium Runtime (MV3 / MV2), Rust Core
- **UI & Motion:** React 18, TypeScript, Tailwind CSS, Framer Motion, Lucide Icons
- **Media & Hardware:** Web Audio API, Picture-in-Picture API, WebHID, WebUSB, WebSerial, WebBluetooth

---

## Workspace & Interface Layout

1. **Frameless Title Strip (`36px`):** Minimal window drag bar, sidebar collapse toggle (`Ctrl+B`), `VELLUM` wordmark, and OS window controls.
2. **Collapsible Zen Sidebar (`230px` / `56px`):**
   - Navigation controls, Media & Audio Engine trigger, glass URL pill (`Ctrl+K`), and Star (`★`) bookmark button.
   - Contextual **Chrome Web Store** one-click install card when browsing extension pages.
   - Workspace switcher (**General** + **GitHub** quick shortcut) and collapsible **Bookmarks & Folders** drawer.
   - **Zen Pinned Tabs** grid above the spring-animated, drag-to-reorder vertical tab list.
   - Live **Privacy Shield** badge & expandable detail card (per-site toggle, category counters, live blocked domains) plus **Downloads**, **History**, **Extensions**, and **Settings** triggers.
3. **Floating Viewport (`rounded-2xl`):** Hosts isolated `WebContentsView` web pages and native internal pages (`vellum://newtab`, `vellum://settings`, `vellum://history`, `vellum://extensions`, `vellum://about`).

---

## Localization & Accessibility

Vellum ships with built-in support for **24 languages** and automatically detects the operating system language on first launch (falling back to English if unmatched):

`Türkçe` · `English` · `Deutsch` · `Français` · `Español` · `Italiano` · `Português` · `Русский` · `日本語` · `한국어` · `中文 (简体)` · `العربية (RTL)` · `हिन्दी` · `Nederlands` · `Polski` · `Svenska` · `Norsk` · `Dansk` · `Suomi` · `Українська` · `Čeština` · `Ελληνικά` · `Bahasa Indonesia` · `Tiếng Việt`

Language switching in `vellum://settings` applies instantaneously across the React UI, internal tabs, and floating Electron overlays without requiring a reload.

---

## Web Hardware Drivers

Vellum enables browser-based hardware configurators out of the box via Electron session permission and device-selection hooks for **WebHID**, **WebUSB**, **WebSerial**, and **WebBluetooth**. On Linux systems, ensure standard `udev` rules are configured for your keyboard or mouse vendor ID to allow non-root `/dev/hidraw*` access.

---

## Developer & Author

- **Author:** Yuheng Keqing (`@keqingexe`)
- **GitHub:** [https://github.com/keqingexe](https://github.com/keqingexe)

---

## License & Distribution

**Proprietary Software — All Rights Reserved.**

Copyright © 2026 **Yuheng Keqing (`@keqingexe`)**.

Vellum Browser is **closed-source software**:
- Unauthorized copying, redistribution, modification, reverse engineering, decompilation, or creation of derivative works is strictly prohibited.
- External pull requests, community forks, and unofficial repackaged builds are **not accepted**.
- Official builds are distributed **exclusively through official Releases** published by the copyright holder.

See the full legal terms in [LICENSE](./LICENSE).
