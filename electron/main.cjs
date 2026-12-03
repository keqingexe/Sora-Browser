'use strict';

const { execFile } = require('node:child_process');
const crypto = require('node:crypto');
const fs = require('node:fs');
const http = require('node:http');
const os = require('node:os');
const path = require('node:path');
const tls = require('node:tls');
const {
  app,
  BaseWindow,
  BrowserWindow,
  Menu,
  Notification,
  WebContentsView,
  clipboard,
  dialog,
  ipcMain,
  session,
  shell,
} = require('electron');
const { ElectronChromeExtensions } = require('electron-chrome-extensions');
const { attachPrivacyShield, GENERAL_AD_COSMETIC_CSS } = require('./privacy.cjs');
const { VESPER_CONTENT_MEDIA_SCRIPT } = require('./mediaScript.cjs');
const { downloadAndExtractCrx, extractExtensionId } = require('./crxInstaller.cjs');

// ---- 1. Persistent User Profile (Cookies, Logins, History, Bookmarks, Extensions) ----
const USER_DATA_DIR = path.join(app.getPath('appData'), 'VellumBrowser', 'UserData');
fs.mkdirSync(USER_DATA_DIR, { recursive: true });
app.setPath('userData', USER_DATA_DIR);

// ---- 2. Chromium GPU Video (4K/60fps Linux/Wayland) + Wayland/X11 Dock AppID + WebRTC IP Leak Protection ----
if (process.platform === 'linux') {
  if (typeof app.setDesktopName === 'function') {
    app.setDesktopName('vellum-browser.desktop');
  }
  app.commandLine.appendSwitch('class', 'vellum-browser');
}
app.commandLine.appendSwitch('ozone-platform-hint', 'auto');
app.commandLine.appendSwitch('enable-gpu-rasterization');
app.commandLine.appendSwitch('ignore-gpu-blocklist');
app.commandLine.appendSwitch('force-webrtc-ip-handling-policy', 'default_public_interface_only');
app.commandLine.appendSwitch('enable-web-bluetooth');
app.commandLine.appendSwitch('disable-blink-features', 'AutomationControlled');

function buildCleanChromeUserAgent() {
  const chromeVersion = process.versions.chrome || '135.0.0.0';
  const rawFallback = typeof app.userAgentFallback === 'string' ? app.userAgentFallback : '';
  if (rawFallback) {
    const cleaned = rawFallback
      .replace(/\s*Electron\/[^\s]+/gi, '')
      .replace(/\s*Vellum(?:Browser)?(?:-[^\s/]+)?\/[^\s]+/gi, '')
      .replace(/\s*vellum-browser-desktop\/[^\s]+/gi, '')
      .replace(/\s*vesper-browser-desktop\/[^\s]+/gi, '')
      .replace(/\s{2,}/g, ' ')
      .trim();
    if (/Chrome\/\d+/i.test(cleaned) && !/Electron|Vellum/i.test(cleaned)) {
      return cleaned;
    }
  }
  const osToken =
    process.platform === 'win32'
      ? 'Windows NT 10.0; Win64; x64'
      : process.platform === 'darwin'
        ? 'Macintosh; Intel Mac OS X 10_15_7'
        : 'X11; Linux x86_64';
  return `Mozilla/5.0 (${osToken}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/${chromeVersion} Safari/537.36`;
}

const CLEAN_CHROME_UA = buildCleanChromeUserAgent();
app.userAgentFallback = CLEAN_CHROME_UA;
app.on('web-contents-created', (_event, contents) => {
  try {
    contents.setUserAgent(CLEAN_CHROME_UA);
  } catch {
    // Ignore
  }
});

let pendingLaunchUrl = null;

function extractLaunchUrlFromArgv(argv) {
  if (!Array.isArray(argv)) return null;
  return argv.find((arg) => typeof arg === 'string' && /^https?:\/\//i.test(arg)) || null;
}

pendingLaunchUrl = extractLaunchUrlFromArgv(process.argv);

const gotSingleInstanceLock = app.requestSingleInstanceLock();
if (!gotSingleInstanceLock) {
  app.quit();
} else {
  app.on('second-instance', (_event, commandLine) => {
    if (mainWindow) {
      if (mainWindow.isMinimized()) mainWindow.restore();
      mainWindow.focus();
    }
    const url = extractLaunchUrlFromArgv(commandLine);
    if (url) {
      openUrlInNewTabFromHost(url);
    }
  });
}

function runExecFile(cmd, args, timeout = 3500) {
  return new Promise((resolve) => {
    execFile(cmd, args, { timeout }, (err, stdout, stderr) => {
      resolve({
        ok: !err,
        stdout: typeof stdout === 'string' ? stdout.trim() : '',
        stderr: typeof stderr === 'string' ? stderr.trim() : '',
      });
    });
  });
}

function updateLinuxMimeAppsList(desktopFileName) {
  try {
    const configDir = process.env.XDG_CONFIG_HOME || path.join(os.homedir(), '.config');
    fs.mkdirSync(configDir, { recursive: true });
    const mimeAppsPath = path.join(configDir, 'mimeapps.list');
    const existing = fs.existsSync(mimeAppsPath) ? fs.readFileSync(mimeAppsPath, 'utf8') : '';
    const lines = existing ? existing.split(/\r?\n/) : [];
    const targetMimes = [
      'x-scheme-handler/http',
      'x-scheme-handler/https',
      'text/html',
      'application/xhtml+xml',
    ];

    let sectionStart = lines.findIndex((l) => l.trim() === '[Default Applications]');
    if (sectionStart === -1) {
      if (lines.length > 0 && lines[lines.length - 1].trim() !== '') lines.push('');
      lines.push('[Default Applications]');
      sectionStart = lines.length - 1;
    }

    let sectionEnd = lines.length;
    for (let i = sectionStart + 1; i < lines.length; i += 1) {
      if (/^\s*\[.+\]\s*$/.test(lines[i])) {
        sectionEnd = i;
        break;
      }
    }

    const sectionLines = lines.slice(sectionStart + 1, sectionEnd);
    const updatedKeys = new Set();
    const nextSection = sectionLines.map((line) => {
      const idx = line.indexOf('=');
      if (idx === -1) return line;
      const key = line.slice(0, idx).trim();
      if (targetMimes.includes(key)) {
        updatedKeys.add(key);
        return `${key}=${desktopFileName}`;
      }
      return line;
    });

    for (const mime of targetMimes) {
      if (!updatedKeys.has(mime)) {
        nextSection.push(`${mime}=${desktopFileName}`);
      }
    }

    const finalLines = [
      ...lines.slice(0, sectionStart + 1),
      ...nextSection,
      ...lines.slice(sectionEnd),
    ];
    fs.writeFileSync(mimeAppsPath, finalLines.join('\n').replace(/\n*$/, '\n'), 'utf8');
  } catch {
    // Ignore mimeapps.list write errors
  }
}

function checkLinuxMimeAppsDefault() {
  try {
    const configDir = process.env.XDG_CONFIG_HOME || path.join(os.homedir(), '.config');
    const mimeAppsPath = path.join(configDir, 'mimeapps.list');
    if (!fs.existsSync(mimeAppsPath)) return false;
    const raw = fs.readFileSync(mimeAppsPath, 'utf8');
    return /x-scheme-handler\/http\s*=\s*[^\n]*vellum/i.test(raw);
  } catch {
    return false;
  }
}

async function checkIsDefaultBrowser() {
  if (process.platform === 'linux') {
    const xdgRes = await runExecFile('xdg-settings', ['get', 'default-web-browser'], 2500);
    if (xdgRes.ok && xdgRes.stdout) {
      return /vellum/i.test(xdgRes.stdout);
    }
    const mimeRes = await runExecFile('xdg-mime', ['query', 'default', 'x-scheme-handler/http'], 2500);
    if (mimeRes.ok && mimeRes.stdout) {
      return /vellum/i.test(mimeRes.stdout);
    }
    if (checkLinuxMimeAppsDefault()) {
      return true;
    }
    return app.isDefaultProtocolClient('http') && app.isDefaultProtocolClient('https');
  }
  return app.isDefaultProtocolClient('http') && app.isDefaultProtocolClient('https');
}

async function registerWindowsDefaultBrowserCapabilities() {
  const exePath = process.execPath;
  const openCmd = `"${exePath}" "%1"`;
  const iconVal = `${exePath},0`;
  const regOps = [
    ['add', 'HKCU\\Software\\Clients\\StartMenuInternet\\VellumBrowser', '/ve', '/d', 'Vellum Browser', '/f'],
    ['add', 'HKCU\\Software\\Clients\\StartMenuInternet\\VellumBrowser\\DefaultIcon', '/ve', '/d', iconVal, '/f'],
    ['add', 'HKCU\\Software\\Clients\\StartMenuInternet\\VellumBrowser\\shell\\open\\command', '/ve', '/d', `"${exePath}"`, '/f'],
    ['add', 'HKCU\\Software\\Clients\\StartMenuInternet\\VellumBrowser\\Capabilities', '/v', 'ApplicationName', '/d', 'Vellum Browser', '/f'],
    ['add', 'HKCU\\Software\\Clients\\StartMenuInternet\\VellumBrowser\\Capabilities', '/v', 'ApplicationDescription', '/d', 'Privacy-first Zen desktop web browser', '/f'],
    ['add', 'HKCU\\Software\\Clients\\StartMenuInternet\\VellumBrowser\\Capabilities', '/v', 'ApplicationIcon', '/d', iconVal, '/f'],
    ['add', 'HKCU\\Software\\Clients\\StartMenuInternet\\VellumBrowser\\Capabilities\\URLAssociations', '/v', 'http', '/d', 'VellumBrowserURL', '/f'],
    ['add', 'HKCU\\Software\\Clients\\StartMenuInternet\\VellumBrowser\\Capabilities\\URLAssociations', '/v', 'https', '/d', 'VellumBrowserURL', '/f'],
    ['add', 'HKCU\\Software\\Clients\\StartMenuInternet\\VellumBrowser\\Capabilities\\FileAssociations', '/v', '.htm', '/d', 'VellumBrowserHTML', '/f'],
    ['add', 'HKCU\\Software\\Clients\\StartMenuInternet\\VellumBrowser\\Capabilities\\FileAssociations', '/v', '.html', '/d', 'VellumBrowserHTML', '/f'],
    ['add', 'HKCU\\Software\\Clients\\StartMenuInternet\\VellumBrowser\\Capabilities\\FileAssociations', '/v', '.xhtml', '/d', 'VellumBrowserHTML', '/f'],
    ['add', 'HKCU\\Software\\Clients\\StartMenuInternet\\VellumBrowser\\Capabilities\\FileAssociations', '/v', '.webp', '/d', 'VellumBrowserHTML', '/f'],
    ['add', 'HKCU\\Software\\RegisteredApplications', '/v', 'Vellum Browser', '/d', 'Software\\Clients\\StartMenuInternet\\VellumBrowser\\Capabilities', '/f'],
    ['add', 'HKCU\\Software\\Classes\\VellumBrowserURL', '/ve', '/d', 'Vellum Browser URL', '/f'],
    ['add', 'HKCU\\Software\\Classes\\VellumBrowserURL', '/v', 'URL Protocol', '/d', '', '/f'],
    ['add', 'HKCU\\Software\\Classes\\VellumBrowserURL\\DefaultIcon', '/ve', '/d', iconVal, '/f'],
    ['add', 'HKCU\\Software\\Classes\\VellumBrowserURL\\shell\\open\\command', '/ve', '/d', openCmd, '/f'],
    ['add', 'HKCU\\Software\\Classes\\VellumBrowserHTML', '/ve', '/d', 'Vellum Browser HTML Document', '/f'],
    ['add', 'HKCU\\Software\\Classes\\VellumBrowserHTML\\DefaultIcon', '/ve', '/d', iconVal, '/f'],
    ['add', 'HKCU\\Software\\Classes\\VellumBrowserHTML\\shell\\open\\command', '/ve', '/d', openCmd, '/f'],
  ];
  for (const args of regOps) {
    await runExecFile('reg.exe', args, 2500);
  }
}

async function setAsDefaultBrowser() {
  try {
    app.setAsDefaultProtocolClient('http');
    app.setAsDefaultProtocolClient('https');
  } catch {
    // Ignore
  }

  if (process.platform === 'win32') {
    // Register full Windows 10/11 StartMenuInternet + RegisteredApplications capabilities
    // so "Set default" appears for Vellum Browser inside System Default Apps settings.
    await registerWindowsDefaultBrowserCapabilities();
    shell.openExternal('ms-settings:defaultapps').catch(() => {});
    return { ok: true, openedSettings: true };
  }

  if (process.platform === 'linux') {
    try {
      const appsDir = path.join(os.homedir(), '.local', 'share', 'applications');
      fs.mkdirSync(appsDir, { recursive: true });
      const desktopFileName = 'vellum-browser.desktop';
      const desktopPath = path.join(appsDir, desktopFileName);

      // Extract icon outside ASAR/AppImage mount so desktop environments always find it
      let resolvedIcon = 'web-browser';
      try {
        const srcIcon = path.join(__dirname, 'assets', 'icons', 'icon.png');
        if (fs.existsSync(srcIcon)) {
          const iconsDir = path.join(os.homedir(), '.local', 'share', 'icons', 'hicolor', '512x512', 'apps');
          fs.mkdirSync(iconsDir, { recursive: true });
          const destIcon = path.join(iconsDir, 'vellum-browser.png');
          fs.writeFileSync(destIcon, fs.readFileSync(srcIcon));
          resolvedIcon = destIcon;
        }
      } catch {
        // Keep fallback icon
      }

      const execCmd = process.env.APPIMAGE
        ? `"${process.env.APPIMAGE}" %U`
        : app.isPackaged
          ? `"${process.execPath}" %U`
          : `"${process.execPath}" "${path.resolve(__dirname)}" %U`;

      const desktopEntry = [
        '[Desktop Entry]',
        'Version=1.0',
        'Type=Application',
        'Name=Vellum Browser',
        'GenericName=Web Browser',
        'Comment=Privacy-focused Zen desktop web browser',
        `Exec=${execCmd}`,
        `Icon=${resolvedIcon}`,
        'Terminal=false',
        'Categories=Network;WebBrowser;',
        'MimeType=text/html;text/xml;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;',
        'StartupWMClass=vellum-browser',
        '',
      ].join('\n');

      fs.writeFileSync(desktopPath, desktopEntry, { encoding: 'utf8', mode: 0o644 });

      await runExecFile('update-desktop-database', [appsDir], 2500);
      await runExecFile('xdg-settings', ['set', 'default-web-browser', desktopFileName], 3500);
      await runExecFile(
        'xdg-mime',
        ['default', desktopFileName, 'x-scheme-handler/http', 'x-scheme-handler/https'],
        3500
      );
      await runExecFile(
        'xdg-mime',
        ['default', desktopFileName, 'text/html', 'application/xhtml+xml'],
        2500
      );
      await runExecFile('gio', ['mime', 'x-scheme-handler/http', desktopFileName], 2000);
      await runExecFile('gio', ['mime', 'x-scheme-handler/https', desktopFileName], 2000);
      await runExecFile(
        'kwriteconfig6',
        ['--file', 'kdeglobals', '--group', 'General', '--key', 'BrowserApplication', desktopFileName],
        2000
      );
      // Direct FreeDesktop mimeapps.list fallback for Arch / Hyprland / Sway / minimal WMs
      updateLinuxMimeAppsList(desktopFileName);

      const isDef = await checkIsDefaultBrowser();
      return { ok: true, isDefault: isDef, openedSettings: false };
    } catch {
      return { ok: false, isDefault: false, openedSettings: false };
    }
  }

  return { ok: true, isDefault: true, openedSettings: false };
}

let mainWindow = null;
let uiView = null;
let extensions = null;
let privacyShield = null;

/** @type {Map<string, WebContentsView>} */
const tabViews = new Map();
/** @type {Map<string, string>} */
const tabUrls = new Map();
/** @type {Map<string, Array<{ url: string, domain: string, category: string, timestamp: number }>>} */
const blockedLogsByTab = new Map();

const YOUTUBE_AD_COSMETIC_CSS = `
  .ytp-ad-module,
  .ytp-ad-overlay-container,
  ytd-ad-slot-renderer,
  #masthead-ad,
  ytd-promoted-sparkles-web-renderer,
  ytd-display-ad-renderer,
  ytd-in-feed-ad-layout-renderer,
  #player-ads {
    display: none !important;
  }
`;

const YOUTUBE_AD_SKIP_SCRIPT = `
(function() {
  if (window.__VELLUM_YT_ADSKIP__) return;
  window.__VELLUM_YT_ADSKIP__ = true;

  let prevMuted = null;
  let prevRate = null;

  function handleYouTubeAds() {
    const skipBtn = document.querySelector(
      '.ytp-skip-ad-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button'
    );
    if (skipBtn && typeof skipBtn.click === 'function') {
      skipBtn.click();
    }

    const player = document.querySelector('.html5-video-player');
    const video = document.querySelector('video.html5-main-video') || document.querySelector('video');
    if (!player || !video) return;

    const isAdShowing = player.classList.contains('ad-showing') || player.classList.contains('ad-interrupting');
    if (isAdShowing) {
      if (prevMuted === null) prevMuted = video.muted;
      if (prevRate === null) prevRate = video.playbackRate || 1;
      video.muted = true;
      try {
        video.playbackRate = 16;
      } catch (_) {}
      if (Number.isFinite(video.duration) && video.duration > 0 && video.currentTime < video.duration - 0.1) {
        try {
          video.currentTime = video.duration;
        } catch (_) {}
      }
    } else if (prevMuted !== null || prevRate !== null) {
      if (prevMuted !== null) video.muted = prevMuted;
      if (prevRate !== null) {
        try {
          video.playbackRate = prevRate;
        } catch (_) {}
      }
      prevMuted = null;
      prevRate = null;
    }
  }

  const observer = new MutationObserver(handleYouTubeAds);
  observer.observe(document.documentElement || document.body, {
    childList: true,
    subtree: true,
    attributes: true,
    attributeFilter: ['class'],
  });
  setInterval(handleYouTubeAds, 250);
  handleYouTubeAds();
})();
`;
/** @type {WebContentsView | null} */
let mountedTabView = null;
/** @type {WebContentsView | null} */
let mediaPopoverView = null;
let mediaPopoverMounted = false;
let mediaPopoverOpen = false;
let mediaPopoverSidebarWidth = 230;
let mediaPopoverState = null;

/** @type {WebContentsView | null} */
let downloadsPopoverView = null;
let downloadsPopoverMounted = false;
let downloadsPopoverOpen = false;
let downloadsPopoverSidebarWidth = 230;
let downloadsPopoverLabels = null;

/** @type {Map<string, { item: Electron.DownloadItem | null, meta: { id: string, filename: string, url: string, totalBytes: number, receivedBytes: number, savePath: string, speedBytesPerSec: number, state: 'inprogress' | 'paused' | 'completed' | 'cancelled' } }>} */
const downloadRecords = new Map();
/** @type {string[]} */
const downloadOrder = [];
let activeTabId = 'tab-welcome';
let overlayFocused = false;
let viewportBounds = { x: 246, y: 44, width: 1106, height: 808 };

function isExternalWebUrl(url) {
  return (
    typeof url === 'string' &&
    (url.startsWith('http://') || url.startsWith('https://') || url.startsWith('view-source:'))
  );
}

function clampBoundsToWindow(rect) {
  if (!mainWindow) return rect;
  const [winW, winH] = mainWindow.getContentSize();
  const x = Math.max(0, Math.round(rect.x));
  const y = Math.max(0, Math.round(rect.y));
  const width = Math.max(1, Math.min(Math.round(rect.width), Math.max(1, winW - x)));
  const height = Math.max(1, Math.min(Math.round(rect.height), Math.max(1, winH - y)));
  return { x, y, width, height };
}

function computeActiveViewportBounds() {
  return clampBoundsToWindow(viewportBounds);
}

function computeMediaPopoverBounds() {
  const x = Math.max(12, Math.round(mediaPopoverSidebarWidth) + 12);
  const y = 52;
  return clampBoundsToWindow({ x, y, width: 342, height: 396 });
}

function computeDownloadsPopoverBounds() {
  const x = Math.max(12, Math.round(downloadsPopoverSidebarWidth) + 12);
  const winH = mainWindow ? mainWindow.getContentSize()[1] : 860;
  const height = 360;
  const y = Math.max(44, winH - height - 12);
  return clampBoundsToWindow({ x, y, width: 340, height });
}

function getDownloadsSnapshot() {
  return downloadOrder
    .map((id) => downloadRecords.get(id)?.meta)
    .filter(Boolean);
}

function pushDownloadsToPopover() {
  if (!downloadsPopoverView || downloadsPopoverView.webContents.isDestroyed()) return;
  const snapshot = getDownloadsSnapshot();
  if (downloadsPopoverLabels) {
    downloadsPopoverView.webContents
      .executeJavaScript(
        `window.__VELLUM_SET_DOWNLOADS_LABELS__?.(${JSON.stringify(downloadsPopoverLabels)})`
      )
      .catch(() => {});
  }
  downloadsPopoverView.webContents
    .executeJavaScript(`window.__VELLUM_SET_DOWNLOADS__?.(${JSON.stringify(snapshot)})`)
    .catch(() => {});
}

function broadcastDownloads() {
  const snapshot = getDownloadsSnapshot();
  if (uiView && !uiView.webContents.isDestroyed()) {
    uiView.webContents.send('downloads-updated', snapshot);
  }
  pushDownloadsToPopover();
}

function getUniqueDownloadPath(downloadsDir, filename) {
  const safeName = path.basename(filename || 'download');
  let candidate = path.join(downloadsDir, safeName);
  if (!fs.existsSync(candidate)) return candidate;

  const ext = path.extname(safeName);
  const base = ext ? safeName.slice(0, -ext.length) : safeName;
  let counter = 1;
  while (fs.existsSync(candidate)) {
    candidate = path.join(downloadsDir, `${base} (${counter})${ext}`);
    counter += 1;
  }
  return candidate;
}

function attachDownloadManager(targetSession) {
  const downloadsDir = app.getPath('downloads');
  fs.mkdirSync(downloadsDir, { recursive: true });

  targetSession.on('will-download', (_event, item) => {
    const id = `dl-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    const filename = item.getFilename() || 'dosya';
    const savePath = getUniqueDownloadPath(downloadsDir, filename);
    item.setSavePath(savePath);

    const meta = {
      id,
      filename: path.basename(savePath),
      url: item.getURL(),
      totalBytes: item.getTotalBytes(),
      receivedBytes: item.getReceivedBytes(),
      savePath,
      speedBytesPerSec: 0,
      state: 'inprogress',
    };

    downloadRecords.set(id, { item, meta });
    downloadOrder.unshift(id);
    if (downloadOrder.length > 50) {
      const removedId = downloadOrder.pop();
      if (removedId) downloadRecords.delete(removedId);
    }

    let lastTime = Date.now();
    let lastBytes = meta.receivedBytes;

    broadcastDownloads();

    item.on('updated', (_e, state) => {
      const now = Date.now();
      const received = item.getReceivedBytes();
      const total = item.getTotalBytes();
      const elapsedSec = Math.max(0.2, (now - lastTime) / 1000);
      if (now - lastTime >= 250) {
        meta.speedBytesPerSec = Math.max(0, Math.round((received - lastBytes) / elapsedSec));
        lastTime = now;
        lastBytes = received;
      }
      meta.receivedBytes = received;
      meta.totalBytes = total;
      if (item.isPaused() || state === 'interrupted') {
        meta.state = 'paused';
        meta.speedBytesPerSec = 0;
      } else {
        meta.state = 'inprogress';
      }
      broadcastDownloads();
    });

    item.once('done', (_e, state) => {
      const received = item.getReceivedBytes();
      const total = item.getTotalBytes();
      meta.totalBytes = total || received;
      meta.receivedBytes = state === 'completed' ? meta.totalBytes : received;
      meta.speedBytesPerSec = 0;
      meta.state = state === 'completed' ? 'completed' : 'cancelled';
      const rec = downloadRecords.get(id);
      if (rec) rec.item = null;
      broadcastDownloads();
    });
  });
}

function detachMountedTabView() {
  if (!mainWindow || !mountedTabView) return;
  try {
    mainWindow.contentView.removeChildView(mountedTabView);
  } catch {
    // Ignore if already removed
  }
  mountedTabView = null;
}

function detachMediaPopoverView() {
  if (!mainWindow || !mediaPopoverView || !mediaPopoverMounted) return;
  try {
    mainWindow.contentView.removeChildView(mediaPopoverView);
  } catch {
    // Ignore if already removed
  }
  mediaPopoverMounted = false;
}

function detachDownloadsPopoverView() {
  if (!mainWindow || !downloadsPopoverView || !downloadsPopoverMounted) return;
  try {
    mainWindow.contentView.removeChildView(downloadsPopoverView);
  } catch {
    // Ignore if already removed
  }
  downloadsPopoverMounted = false;
}

function getOrCreateDownloadsPopoverView() {
  if (downloadsPopoverView && !downloadsPopoverView.webContents.isDestroyed()) {
    return downloadsPopoverView;
  }

  downloadsPopoverView = new WebContentsView({
    webPreferences: {
      preload: path.join(__dirname, 'preload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
    },
  });
  downloadsPopoverView.setBackgroundColor('#00000000');
  downloadsPopoverView.webContents.on('did-finish-load', () => {
    pushDownloadsToPopover();
  });
  downloadsPopoverView.webContents
    .loadFile(path.join(__dirname, 'downloadsPopover.html'))
    .catch(() => {});
  return downloadsPopoverView;
}

function syncDownloadsPopoverLayer() {
  if (!mainWindow) return;

  if (!downloadsPopoverOpen || overlayFocused) {
    detachDownloadsPopoverView();
    return;
  }

  const popView = getOrCreateDownloadsPopoverView();
  if (downloadsPopoverMounted) {
    try {
      mainWindow.contentView.removeChildView(popView);
    } catch {
      // Ignore
    }
  }
  mainWindow.contentView.addChildView(popView);
  downloadsPopoverMounted = true;
  popView.setVisible(true);
  popView.setBounds(computeDownloadsPopoverBounds());
  pushDownloadsToPopover();
}

function pushMediaPopoverState() {
  if (!mediaPopoverView || mediaPopoverView.webContents.isDestroyed() || !mediaPopoverState) return;
  mediaPopoverView.webContents
    .executeJavaScript(
      `window.__VELLUM_SET_MEDIA_STATE__?.(${JSON.stringify(mediaPopoverState)})`
    )
    .catch(() => {});
}

function getOrCreateMediaPopoverView() {
  if (mediaPopoverView && !mediaPopoverView.webContents.isDestroyed()) {
    return mediaPopoverView;
  }

  mediaPopoverView = new WebContentsView({
    webPreferences: {
      preload: path.join(__dirname, 'preload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
    },
  });
  mediaPopoverView.setBackgroundColor('#00000000');
  mediaPopoverView.webContents.on('did-finish-load', () => {
    pushMediaPopoverState();
  });
  mediaPopoverView.webContents.loadFile(path.join(__dirname, 'mediaPopover.html')).catch(() => {});
  return mediaPopoverView;
}

function syncMediaPopoverLayer() {
  if (!mainWindow) return;

  if (!mediaPopoverOpen || overlayFocused) {
    detachMediaPopoverView();
    return;
  }

  const popView = getOrCreateMediaPopoverView();
  if (mediaPopoverMounted) {
    try {
      mainWindow.contentView.removeChildView(popView);
    } catch {
      // Ignore
    }
  }
  mainWindow.contentView.addChildView(popView);
  mediaPopoverMounted = true;
  popView.setVisible(true);
  popView.setBounds(computeMediaPopoverBounds());
  pushMediaPopoverState();
}

function syncActiveTabVisibility() {
  if (!mainWindow) return;

  const activeUrl = tabUrls.get(activeTabId) || '';
  const shouldShowWeb = !overlayFocused && isExternalWebUrl(activeUrl);
  const candidate = shouldShowWeb ? (tabViews.get(activeTabId) || null) : null;
  const nextView = candidate && !candidate.webContents.isDestroyed() ? candidate : null;

  if (mountedTabView && mountedTabView !== nextView) {
    detachMountedTabView();
  }

  if (nextView) {
    if (mountedTabView !== nextView) {
      mainWindow.contentView.addChildView(nextView);
      mountedTabView = nextView;
    }
    nextView.setVisible(true);
    nextView.setBounds(computeActiveViewportBounds());
  }

  // Always keep floating Media & Downloads popovers on top of the active WebContentsView
  syncMediaPopoverLayer();
  syncDownloadsPopoverLayer();
}

function injectMediaEngine(webContents) {
  if (!webContents || webContents.isDestroyed()) return Promise.resolve();
  return webContents.executeJavaScript(VESPER_CONTENT_MEDIA_SCRIPT).catch(() => {});
}

async function runMediaCommand(webContents, jsExpression) {
  if (!webContents || webContents.isDestroyed()) return;
  await injectMediaEngine(webContents);
  await webContents.executeJavaScript(jsExpression).catch(() => {});
}

function injectGeneralAdCosmetics(webContents) {
  if (!webContents || webContents.isDestroyed()) return;
  const currentUrl = webContents.getURL() || '';
  if (!currentUrl.startsWith('http://') && !currentUrl.startsWith('https://')) return;
  try {
    const host = new URL(currentUrl).hostname;
    if (privacyShield && !privacyShield.isSiteEnabled(host)) return;
  } catch {
    return;
  }
  webContents.insertCSS(GENERAL_AD_COSMETIC_CSS).catch(() => {});
}

function injectYouTubeAdProtection(webContents) {
  if (!webContents || webContents.isDestroyed()) return;
  const currentUrl = webContents.getURL() || '';
  if (!/youtube\.com/i.test(currentUrl)) return;
  if (privacyShield && !privacyShield.isSiteEnabled('youtube.com')) return;

  webContents.insertCSS(YOUTUBE_AD_COSMETIC_CSS).catch(() => {});
  webContents.executeJavaScript(YOUTUBE_AD_SKIP_SCRIPT).catch(() => {});
}

function findTabInfoByWebContentsId(webContentsId) {
  for (const [id, view] of tabViews.entries()) {
    if (!view.webContents.isDestroyed() && view.webContents.id === webContentsId) {
      let siteHost = '';
      try {
        const currentUrl = view.webContents.getURL() || tabUrls.get(id) || '';
        if (isExternalWebUrl(currentUrl)) {
          siteHost = new URL(currentUrl).hostname;
        }
      } catch {
        // Ignore
      }
      return { tabId: id, siteHost };
    }
  }
  return null;
}

function recordBlockedLog(tabId, entry) {
  const targetTabId = tabId || activeTabId;
  const list = blockedLogsByTab.get(targetTabId) || [];
  list.unshift(entry);
  if (list.length > 100) list.length = 100;
  blockedLogsByTab.set(targetTabId, list);

  if (uiView && !uiView.webContents.isDestroyed()) {
    uiView.webContents.send('vellum-ui-event', {
      type: 'shield-blocked',
      tabId: targetTabId,
      entry,
    });
  }
}

function openUrlInNewTabFromHost(url) {
  if (!url || !uiView || uiView.webContents.isDestroyed()) return;
  uiView.webContents.send('vellum-ui-event', {
    type: 'open-url-new-tab',
    url,
  });
}

function attachContextMenu(view) {
  view.webContents.on('context-menu', (_event, params) => {
    if (!mainWindow || view.webContents.isDestroyed()) return;
    /** @type {Electron.MenuItemConstructorOptions[]} */
    const template = [];

    // 1. Link actions
    if (params.linkURL) {
      template.push(
        {
          label: 'Yeni sekmede aç',
          click: () => openUrlInNewTabFromHost(params.linkURL),
        },
        {
          label: 'Bağlantı adresini kopyala',
          click: () => clipboard.writeText(params.linkURL),
        }
      );
    }

    // 2. Image actions
    if (params.mediaType === 'image' && params.srcURL) {
      if (template.length > 0) template.push({ type: 'separator' });
      template.push(
        {
          label: 'Resmi yeni sekmede aç',
          click: () => openUrlInNewTabFromHost(params.srcURL),
        },
        {
          label: 'Resmi kopyala',
          click: () => view.webContents.copyImageAt(params.x, params.y),
        },
        {
          label: 'Resim adresini kopyala',
          click: () => clipboard.writeText(params.srcURL),
        },
        {
          label: 'Resmi farklı kaydet...',
          click: () => view.webContents.downloadURL(params.srcURL),
        }
      );
    }

    // 3. Selected text actions
    const selection = (params.selectionText || '').trim();
    if (selection) {
      if (template.length > 0) template.push({ type: 'separator' });
      const snippet = selection.length > 28 ? `${selection.slice(0, 28)}…` : selection;
      template.push(
        {
          label: 'Kopyala',
          click: () => view.webContents.copy(),
        },
        {
          label: `Vellum'da Ara: "${snippet}"`,
          click: () =>
            openUrlInNewTabFromHost(
              `https://duckduckgo.com/?q=${encodeURIComponent(selection)}`
            ),
        }
      );
    }

    // 4. Editable field actions
    if (params.isEditable) {
      if (template.length > 0) template.push({ type: 'separator' });
      template.push(
        { label: 'Geri al', enabled: params.editFlags.canUndo, click: () => view.webContents.undo() },
        { label: 'Kes', enabled: params.editFlags.canCut, click: () => view.webContents.cut() },
        { label: 'Kopyala', enabled: params.editFlags.canCopy, click: () => view.webContents.copy() },
        { label: 'Yapıştır', enabled: params.editFlags.canPaste, click: () => view.webContents.paste() },
        {
          label: 'Tümünü seç',
          enabled: params.editFlags.canSelectAll,
          click: () => view.webContents.selectAll(),
        }
      );
    }

    // 5. General page actions (always at the bottom)
    if (template.length > 0) template.push({ type: 'separator' });
    const pageUrl = params.pageURL || view.webContents.getURL();
    template.push(
      {
        label: 'Geri',
        enabled: view.webContents.navigationHistory.canGoBack(),
        click: () => view.webContents.navigationHistory.goBack(),
      },
      {
        label: 'İleri',
        enabled: view.webContents.navigationHistory.canGoForward(),
        click: () => view.webContents.navigationHistory.goForward(),
      },
      {
        label: 'Yenile',
        click: () => view.webContents.reload(),
      },
      { type: 'separator' },
      {
        label: 'Sayfa kaynağını görüntüle',
        enabled: Boolean(pageUrl && !pageUrl.startsWith('view-source:')),
        click: () => openUrlInNewTabFromHost(`view-source:${pageUrl}`),
      },
      {
        label: 'Öğeyi Denetle',
        click: () => view.webContents.inspectElement(params.x, params.y),
      }
    );

    const menu = Menu.buildFromTemplate(template);
    menu.popup({ window: mainWindow });
  });
}

const SETTINGS_FILE = path.join(USER_DATA_DIR, 'vellum-settings.json');
let runtimePrivacySettings = {
  httpsOnly: true,
  webrtcProtection: true,
  blockThirdPartyCookies: true,
};

function loadPersistedSettings() {
  try {
    if (!fs.existsSync(SETTINGS_FILE)) return;
    const raw = JSON.parse(fs.readFileSync(SETTINGS_FILE, 'utf8'));
    if (raw && typeof raw === 'object') {
      runtimePrivacySettings = {
        httpsOnly: raw.httpsOnly !== false,
        webrtcProtection: raw.webrtcProtection !== false,
        blockThirdPartyCookies: raw.blockThirdPartyCookies !== false,
      };
    }
  } catch {
    // Ignore malformed settings file
  }
}

function savePersistedSettings(next) {
  try {
    fs.writeFileSync(SETTINGS_FILE, JSON.stringify(next, null, 2), 'utf8');
  } catch {
    // Ignore write failure
  }
}

function applyWebRtcPolicyToView(view) {
  if (!view || view.webContents.isDestroyed()) return;
  if (typeof view.webContents.setWebRTCIPHandlingPolicy === 'function') {
    view.webContents.setWebRTCIPHandlingPolicy(
      runtimePrivacySettings.webrtcProtection ? 'default_public_interface_only' : 'default'
    );
  }
}

function emitHistoryVisit(tabId, webContents) {
  if (!webContents || webContents.isDestroyed() || !uiView || uiView.webContents.isDestroyed()) {
    return;
  }
  const currentUrl = webContents.getURL() || '';
  if (!currentUrl.startsWith('http://') && !currentUrl.startsWith('https://')) {
    return;
  }
  tabUrls.set(tabId, currentUrl);
  let fallbackTitle = currentUrl;
  try {
    fallbackTitle = new URL(currentUrl).hostname.replace(/^www\./, '');
  } catch {
    // Ignore
  }
  const pageTitle = (webContents.getTitle() || '').trim() || fallbackTitle;
  uiView.webContents.send('history-visit', {
    tabId,
    url: currentUrl,
    title: pageTitle,
    timestamp: Date.now(),
  });
}

const VELLUM_WEBSTORE_BRIDGE_SCRIPT = `
(function() {
  if (window.__VELLUM_WEBSTORE_BRIDGE__) return;
  window.__VELLUM_WEBSTORE_BRIDGE__ = true;

  function getExtId() {
    const m = window.location.href.match(/[a-p]{32}/i);
    return m ? m[0].toLowerCase() : null;
  }

  function triggerInstall(btn) {
    const extId = getExtId();
    if (!extId || !btn || btn.dataset.vellumInstalling === '1') return;
    btn.dataset.vellumInstalling = '1';
    btn.textContent = "Vellum'a Kuruluyor...";
    console.log('__VELLUM_INSTALL_CRX__:' + extId);
  }

  function createVellumInstallButton() {
    const btn = document.createElement('button');
    btn.id = 'vellum-webstore-install-btn';
    btn.type = 'button';
    btn.textContent = "Vellum'a Ekle";
    Object.assign(btn.style, {
      display: 'inline-flex',
      alignItems: 'center',
      justifyContent: 'center',
      gap: '8px',
      padding: '10px 20px',
      borderRadius: '12px',
      border: 'none',
      background: 'linear-gradient(90deg, #FF5E5B, #FF9966)',
      color: '#ffffff',
      fontSize: '14px',
      fontWeight: '600',
      fontFamily: 'system-ui, -apple-system, sans-serif',
      cursor: 'pointer',
      boxShadow: '0 8px 22px rgba(255, 94, 91, 0.35)',
      transition: 'opacity 0.15s ease',
    });
    btn.addEventListener('mouseenter', () => { btn.style.opacity = '0.92'; });
    btn.addEventListener('mouseleave', () => { btn.style.opacity = '1'; });
    btn.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      triggerInstall(btn);
    });
    return btn;
  }

  function patchWebStorePage() {
    const extId = getExtId();
    if (!extId) {
      const existingFloat = document.getElementById('vellum-webstore-floating-bar');
      if (existingFloat) existingFloat.remove();
      return;
    }

    // 1. Replace Chrome's "Öğe şu anda kullanılamıyor / This item is currently unavailable" warning box
    document.querySelectorAll('div, section, aside').forEach((el) => {
      if (el.dataset.vellumReplaced === '1') return;
      const text = (el.innerText || '').trim().toLowerCase();
      if (
        text.length > 0 &&
        text.length < 180 &&
        (text.includes('öğe şu anda kullanılamıyor') ||
          text.includes('currently unavailable') ||
          text.includes('sorun giderme rehberine') ||
          text.includes('troubleshooting guide'))
      ) {
        // Avoid hiding large layout wrappers
        if (el.querySelectorAll('h1, header, nav, main').length === 0) {
          el.dataset.vellumReplaced = '1';
          el.style.display = 'none';
        }
      }
    });

    // 2. Relabel any native "Chrome'a ekle / Add to Chrome" button if present
    document.querySelectorAll('button, a[role="button"]').forEach((btn) => {
      if (btn.id === 'vellum-webstore-install-btn' || btn.dataset.vellumBound === '1') return;
      const text = (btn.innerText || btn.textContent || '').trim().toLowerCase();
      if (
        text.includes("chrome'a ekle") ||
        text.includes('add to chrome') ||
        text.includes("chrome'a geç") ||
        text.includes('switch to chrome')
      ) {
        btn.dataset.vellumBound = '1';
        const span = btn.querySelector('span') || btn;
        span.textContent = "Vellum'a Ekle";
        btn.removeAttribute('disabled');
        btn.addEventListener(
          'click',
          (e) => {
            e.preventDefault();
            e.stopPropagation();
            triggerInstall(btn);
          },
          true
        );
      }
    });

    // 3. Ensure a crisp floating "Vellum'a Ekle" bar is always available on detail pages
    if (!document.getElementById('vellum-webstore-floating-bar')) {
      const bar = document.createElement('div');
      bar.id = 'vellum-webstore-floating-bar';
      Object.assign(bar.style, {
        position: 'fixed',
        top: '16px',
        right: '20px',
        zIndex: '2147483647',
        display: 'flex',
        alignItems: 'center',
        gap: '12px',
        padding: '10px 14px',
        borderRadius: '14px',
        background: 'rgba(19, 22, 32, 0.96)',
        border: '1px solid rgba(255, 123, 84, 0.45)',
        boxShadow: '0 16px 36px rgba(0, 0, 0, 0.45)',
        color: '#F8FAFC',
        fontFamily: 'system-ui, -apple-system, sans-serif',
      });

      const label = document.createElement('span');
      label.textContent = 'Vellum Eklenti Kurucu';
      label.style.fontSize = '12.5px';
      label.style.fontWeight = '500';
      label.style.color = '#94A3B8';

      bar.appendChild(label);
      bar.appendChild(createVellumInstallButton());
      (document.body || document.documentElement).appendChild(bar);
    }
  }

  window.__VELLUM_WEBSTORE_RESULT__ = function (ok, message) {
    document.querySelectorAll('[data-vellum-installing="1"]').forEach((btn) => {
      delete btn.dataset.vellumInstalling;
      btn.textContent = ok ? "Vellum'da Kurulu ✓" : "Tekrar Dene (Vellum'a Ekle)";
      if (ok) {
        btn.style.background = '#10B981';
      } else if (message) {
        btn.title = message;
      }
    });
  };

  const obs = new MutationObserver(patchWebStorePage);
  obs.observe(document.documentElement || document.body, { childList: true, subtree: true });
  setInterval(patchWebStorePage, 600);
  patchWebStorePage();
})();
`;

function injectWebStoreBridge(webContents) {
  if (!webContents || webContents.isDestroyed()) return;
  const currentUrl = webContents.getURL() || '';
  if (
    !/chromewebstore\.google\.com\/detail\//i.test(currentUrl) &&
    !/chrome\.google\.com\/webstore\/detail\//i.test(currentUrl)
  ) {
    return;
  }
  webContents.executeJavaScript(VELLUM_WEBSTORE_BRIDGE_SCRIPT).catch(() => {});
}

function emitWebStoreDetection(tabId, webContents) {
  if (!uiView || uiView.webContents.isDestroyed()) return;
  const currentUrl =
    webContents && !webContents.isDestroyed()
      ? webContents.getURL() || ''
      : tabUrls.get(tabId) || '';

  const isStoreDetail =
    /chromewebstore\.google\.com\/detail\//i.test(currentUrl) ||
    /chrome\.google\.com\/webstore\/detail\//i.test(currentUrl);

  const extensionId = isStoreDetail ? extractExtensionId(currentUrl) : null;
  const rawTitle =
    webContents && !webContents.isDestroyed() ? (webContents.getTitle() || '').trim() : '';
  const cleanTitle = rawTitle.replace(/\s*[-–|]\s*Chrome Web Store.*$/i, '').trim();

  uiView.webContents.send('webstore-extension-detected', {
    tabId,
    extensionId,
    url: currentUrl,
    title: cleanTitle || (extensionId ? `Eklenti (${extensionId.slice(0, 8)}…)` : ''),
  });
}

function parseCookiesFileContent(rawText) {
  const trimmed = String(rawText || '').trim();
  if (!trimmed) return [];

  // 1. JSON format (Cookie-Editor, EditThisCookie, Export Cookies)
  if (trimmed.startsWith('[') || trimmed.startsWith('{')) {
    try {
      const parsed = JSON.parse(trimmed);
      const list = Array.isArray(parsed)
        ? parsed
        : Array.isArray(parsed?.cookies)
          ? parsed.cookies
          : [];
      return list.filter((item) => item && typeof item === 'object' && item.name && item.domain);
    } catch {
      return [];
    }
  }

  // 2. Netscape cookies.txt format (Get cookies.txt LOCALLY)
  const cookies = [];
  for (const rawLine of trimmed.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line) continue;
    let httpOnly = false;
    let effective = line;
    if (effective.startsWith('#HttpOnly_')) {
      httpOnly = true;
      effective = effective.slice('#HttpOnly_'.length);
    } else if (effective.startsWith('#')) {
      continue;
    }
    const parts = effective.split('\t');
    if (parts.length < 7) continue;
    const [domain, includeSubdomains, cookiePath, secureFlag, expiration, name, ...valParts] = parts;
    const value = valParts.join('\t');
    if (!domain || !name) continue;
    cookies.push({
      domain,
      hostOnly: includeSubdomains.toUpperCase() !== 'TRUE' && !domain.startsWith('.'),
      path: cookiePath || '/',
      secure: secureFlag.toUpperCase() === 'TRUE',
      httpOnly,
      expirationDate: Number(expiration) || undefined,
      name,
      value,
    });
  }
  return cookies;
}

function collectCertificateSummary() {
  const rootPems = Array.isArray(tls.rootCertificates) ? tls.rootCertificates : [];
  const rootCertificates = [];
  for (let i = 0; i < Math.min(rootPems.length, 60); i += 1) {
    try {
      const cert = new crypto.X509Certificate(rootPems[i]);
      const subjectMatch = cert.subject.match(/CN=([^\n]+)/);
      const orgMatch = cert.subject.match(/O=([^\n]+)/);
      rootCertificates.push({
        subject: subjectMatch ? subjectMatch[1] : orgMatch ? orgMatch[1] : cert.subject.split('\n')[0] || 'Root CA',
        issuer: cert.issuer.split('\n')[0] || 'Trusted Root Authority',
        validFrom: cert.validFrom,
        validTo: cert.validTo,
        fingerprint256: cert.fingerprint256,
      });
    } catch {
      // Skip unparseable certificate
    }
  }

  let activeSite = null;
  for (const [id, url] of tabUrls.entries()) {
    if (url && (url.startsWith('https://') || url.startsWith('http://'))) {
      if (id === activeTabId || !activeSite) {
        try {
          const parsed = new URL(url);
          activeSite = {
            host: parsed.hostname,
            protocol: parsed.protocol.replace(':', '').toUpperCase(),
            secure: parsed.protocol === 'https:',
          };
        } catch {
          // Ignore
        }
      }
    }
  }

  return {
    totalRootCount: rootPems.length,
    activeSite,
    rootCertificates,
  };
}

const AUTO_ALLOWED_PERMISSIONS = new Set([
  'hid',
  'usb',
  'serial',
  'bluetooth',
  'fullscreen',
  'pointerLock',
  'mediaKeySystem',
  'clipboard-sanitized-write',
]);

const PROMPTED_PERMISSIONS = new Set([
  'media',
  'camera',
  'microphone',
  'geolocation',
  'notifications',
  'clipboard-read',
  'midi',
  'midiSysex',
]);

const grantedOriginPermissions = new Map();
const NOTIFICATION_PERMS_FILE = path.join(USER_DATA_DIR, 'vellum-notification-permissions.json');
/** @type {Map<string, { origin: string, permission: 'granted' | 'denied', updatedAt: number }>} */
const notificationPermissionsMap = new Map();

function normalizeOriginKey(raw) {
  if (!raw || typeof raw !== 'string') return '';
  const trimmed = raw.trim();
  if (!trimmed) return '';
  try {
    const withScheme = /^https?:\/\//i.test(trimmed) ? trimmed : `https://${trimmed}`;
    return new URL(withScheme).origin;
  } catch {
    return '';
  }
}

function loadNotificationPermissions() {
  try {
    if (!fs.existsSync(NOTIFICATION_PERMS_FILE)) return;
    const raw = JSON.parse(fs.readFileSync(NOTIFICATION_PERMS_FILE, 'utf8'));
    if (Array.isArray(raw)) {
      for (const item of raw) {
        if (item && typeof item.origin === 'string' && (item.permission === 'granted' || item.permission === 'denied')) {
          const origin = normalizeOriginKey(item.origin);
          if (!origin) continue;
          notificationPermissionsMap.set(origin, {
            origin,
            permission: item.permission,
            updatedAt: Number(item.updatedAt) || Date.now(),
          });
          grantedOriginPermissions.set(`${origin}|notifications`, item.permission === 'granted');
        }
      }
    }
  } catch {
    // Ignore malformed file
  }
}

function saveNotificationPermissions() {
  try {
    const list = Array.from(notificationPermissionsMap.values());
    fs.writeFileSync(NOTIFICATION_PERMS_FILE, JSON.stringify(list, null, 2), 'utf8');
  } catch {
    // Ignore write failure
  }
}

function broadcastNotificationPermissions() {
  if (!uiView || uiView.webContents.isDestroyed()) return;
  const sites = Array.from(notificationPermissionsMap.values()).sort(
    (a, b) => b.updatedAt - a.updatedAt
  );
  uiView.webContents.send('vellum-ui-event', {
    type: 'notification-permissions-data',
    sites,
  });
}

function triggerNotificationChime() {
  if (uiView && !uiView.webContents.isDestroyed()) {
    uiView.webContents.send('vellum-ui-event', {
      type: 'play-notification-sound',
    });
  }
}

loadNotificationPermissions();

async function promptDevicePicker(title, message, items) {
  if (!Array.isArray(items) || items.length === 0) return null;
  if (items.length === 1) {
    return items[0].id;
  }

  const buttons = items.slice(0, 8).map((item) => item.label);
  buttons.push('İptal');

  try {
    const res = await dialog.showMessageBox(mainWindow || undefined, {
      type: 'question',
      title,
      message,
      detail: 'Bağlamak istediğiniz donanımı seçin:',
      buttons,
      cancelId: buttons.length - 1,
      defaultId: 0,
    });
    if (res.response >= 0 && res.response < items.length) {
      return items[res.response].id;
    }
  } catch {
    return items[0].id;
  }
  return null;
}

function attachWebHardwareDrivers(targetSession) {
  // 1. Strict permission check: auto-allow only safe/device-picker APIs, deny unknown by default
  targetSession.setPermissionCheckHandler((_webContents, permission, requestingOrigin) => {
    if (AUTO_ALLOWED_PERMISSIONS.has(permission)) return true;
    const key = `${requestingOrigin || ''}|${permission}`;
    return grantedOriginPermissions.get(key) === true;
  });

  targetSession.setDevicePermissionHandler((details) => {
    if (['hid', 'usb', 'serial', 'bluetooth'].includes(details.deviceType)) {
      return true;
    }
    return false;
  });

  targetSession.setPermissionRequestHandler((webContents, permission, callback, details) => {
    if (AUTO_ALLOWED_PERMISSIONS.has(permission)) {
      callback(true);
      return;
    }

    if (!PROMPTED_PERMISSIONS.has(permission)) {
      callback(false);
      return;
    }

    let origin = details?.requestingUrl || webContents?.getURL() || 'Bilinmeyen site';
    try {
      origin = new URL(origin).origin;
    } catch {
      // Keep raw string
    }

    const key = `${origin}|${permission}`;
    if (grantedOriginPermissions.has(key)) {
      callback(grantedOriginPermissions.get(key) === true);
      return;
    }

    dialog
      .showMessageBox(mainWindow || undefined, {
        type: 'question',
        title: 'Vellum · İzin İsteği',
        message: `${origin} sitesi "${permission}" izni istiyor.`,
        detail: 'Güvenmediğiniz sitelere kamera, mikrofon, konum veya pano erişimi vermeyin.',
        buttons: ['Reddet', 'İzin Ver'],
        defaultId: 0,
        cancelId: 0,
      })
      .then((res) => {
        const allowed = res.response === 1;
        grantedOriginPermissions.set(key, allowed);
        if (permission === 'notifications' && origin.startsWith('http')) {
          notificationPermissionsMap.set(origin, {
            origin,
            permission: allowed ? 'granted' : 'denied',
            updatedAt: Date.now(),
          });
          saveNotificationPermissions();
          broadcastNotificationPermissions();
        }
        callback(allowed);
      })
      .catch(() => callback(false));
  });

  // 2. WebHID Device Picker (Wooting, VIA/QMK, Vial, Keychron, Lamzu, Pulsar, VGN, Attack Shark, etc.)
  targetSession.on('select-hid-device', (event, details, callback) => {
    event.preventDefault();
    const list = details.deviceList || [];
    if (list.length === 0) {
      callback('');
      return;
    }
    const items = list.map((d) => {
      const vid = d.vendorId ? `0x${d.vendorId.toString(16).padStart(4, '0')}` : '';
      const pid = d.productId ? `0x${d.productId.toString(16).padStart(4, '0')}` : '';
      const name = d.productName || d.name || 'HID Cihazı';
      return { id: d.deviceId, label: vid && pid ? `${name} (${vid}:${pid})` : name };
    });
    promptDevicePicker(
      'Vellum · WebHID Donanım Bağlantısı',
      'Web sürücüsü bir HID cihazına (klavye / fare) bağlanmak istiyor.',
      items
    )
      .then((selectedId) => callback(selectedId || ''))
      .catch(() => callback(''));
  });

  // 3. WebUSB Device Picker
  targetSession.on('select-usb-device', (event, details, callback) => {
    event.preventDefault();
    const list = details.deviceList || [];
    if (list.length === 0) {
      callback('');
      return;
    }
    const items = list.map((d) => {
      const vid = d.vendorId ? `0x${d.vendorId.toString(16).padStart(4, '0')}` : '';
      const pid = d.productId ? `0x${d.productId.toString(16).padStart(4, '0')}` : '';
      const name = d.productName || d.manufacturerName || 'USB Cihazı';
      return { id: d.deviceId, label: vid && pid ? `${name} (${vid}:${pid})` : name };
    });
    promptDevicePicker(
      'Vellum · WebUSB Donanım Bağlantısı',
      'Web sürücüsü bir USB cihazına bağlanmak istiyor.',
      items
    )
      .then((selectedId) => callback(selectedId || ''))
      .catch(() => callback(''));
  });

  // 4. WebSerial Port Picker
  targetSession.on('select-serial-port', (event, portList, _webContents, callback) => {
    event.preventDefault();
    const list = portList || [];
    if (list.length === 0) {
      callback('');
      return;
    }
    const items = list.map((p) => ({
      id: p.portId,
      label: p.displayName ? `${p.displayName} (${p.portName})` : p.portName || 'Seri Port',
    }));
    promptDevicePicker(
      'Vellum · WebSerial Port Bağlantısı',
      'Web uygulaması bir seri porta bağlanmak istiyor.',
      items
    )
      .then((selectedId) => callback(selectedId || ''))
      .catch(() => callback(''));
  });
}

function getOrCreateTabView(tabId) {
  let view = tabViews.get(tabId);
  if (view && !view.webContents.isDestroyed()) {
    return view;
  }

  view = new WebContentsView({
    webPreferences: {
      preload: path.join(__dirname, 'tabPreload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      plugins: true,
      autoplayPolicy: 'no-user-gesture-required',
    },
  });

  view.setBackgroundColor('#0B0C10');
  view.webContents.setUserAgent(CLEAN_CHROME_UA);
  applyWebRtcPolicyToView(view);

  if (extensions) {
    extensions.addTab(view.webContents, mainWindow);
  }

  // Handle one-click "Vellum'a Ekle" button clicks ONLY from authentic Chrome Web Store pages
  // and play modern notification chime when an allowed site triggers a web Notification
  view.webContents.on('console-message', (_event, _level, message) => {
    if (typeof message !== 'string') return;
    if (message === '__VELLUM_PLAY_NOTIFY_SOUND__') {
      const currentUrl = view.webContents.getURL() || '';
      const origin = normalizeOriginKey(currentUrl);
      if (origin && grantedOriginPermissions.get(`${origin}|notifications`) === true) {
        triggerNotificationChime();
      }
      return;
    }
    if (!message.startsWith('__VELLUM_INSTALL_CRX__:')) return;
    const currentUrl = view.webContents.getURL() || '';
    const isAuthenticWebStore =
      /^https:\/\/chromewebstore\.google\.com\/detail\//i.test(currentUrl) ||
      /^https:\/\/chrome\.google\.com\/webstore\/detail\//i.test(currentUrl);
    if (!isAuthenticWebStore) return;

    const extId = message.slice('__VELLUM_INSTALL_CRX__:'.length).trim();
    if (!/^[a-p]{32}$/i.test(extId)) return;

    installCrxExtensionFlow(extId)
      .then(() => {
        if (!view.webContents.isDestroyed()) {
          view.webContents
            .executeJavaScript('window.__VELLUM_WEBSTORE_RESULT__?.(true)')
            .catch(() => {});
        }
      })
      .catch((err) => {
        if (!view.webContents.isDestroyed()) {
          view.webContents
            .executeJavaScript(
              `window.__VELLUM_WEBSTORE_RESULT__?.(false, ${JSON.stringify(err?.message || 'Kurulum hatası')})`
            )
            .catch(() => {});
        }
      });
  });

  // Inject Vellum Media Engine, YouTube Ad-Skip, Web Store Bridge & Automatic History Tracking
  view.webContents.on('dom-ready', () => {
    injectMediaEngine(view.webContents);
  });
  view.webContents.on('did-finish-load', () => {
    injectMediaEngine(view.webContents);
    injectGeneralAdCosmetics(view.webContents);
    injectYouTubeAdProtection(view.webContents);
    injectWebStoreBridge(view.webContents);
    emitHistoryVisit(tabId, view.webContents);
    emitWebStoreDetection(tabId, view.webContents);
  });
  view.webContents.on('did-navigate', () => {
    injectWebStoreBridge(view.webContents);
    emitHistoryVisit(tabId, view.webContents);
    emitWebStoreDetection(tabId, view.webContents);
  });
  view.webContents.on('did-navigate-in-page', () => {
    injectYouTubeAdProtection(view.webContents);
    injectWebStoreBridge(view.webContents);
    emitHistoryVisit(tabId, view.webContents);
    emitWebStoreDetection(tabId, view.webContents);
  });
  view.webContents.on('page-title-updated', () => {
    emitHistoryVisit(tabId, view.webContents);
    emitWebStoreDetection(tabId, view.webContents);
  });

  // Capture `target="_blank"` / popup links inside Vellum instead of spawning OS popups
  view.webContents.setWindowOpenHandler(({ url }) => {
    if (url.startsWith('http://') || url.startsWith('https://')) {
      view.webContents.loadURL(url).catch(() => {});
    }
    return { action: 'deny' };
  });

  // Dynamic native browser context menu (Link, Image, Selection, Editable, Page)
  attachContextMenu(view);

  // WebBluetooth Device Picker for wireless mice / keyboards / audio controllers
  view.webContents.on('select-bluetooth-device', (event, deviceList, callback) => {
    event.preventDefault();
    if (!deviceList || deviceList.length === 0) return;
    const target = deviceList[0];
    if (target?.deviceId) {
      callback(target.deviceId);
    }
  });

  tabViews.set(tabId, view);
  return view;
}

function hideTabView(tabId) {
  const view = tabViews.get(tabId);
  if (view && mountedTabView === view) {
    detachMountedTabView();
  }
}

function destroyTabView(tabId) {
  const view = tabViews.get(tabId);
  if (!view) return;
  try {
    if (mountedTabView === view) {
      detachMountedTabView();
    } else {
      mainWindow?.contentView.removeChildView(view);
    }
    if (!view.webContents.isDestroyed()) {
      view.webContents.close();
    }
  } catch {
    // Ignore already-destroyed view
  }
  tabViews.delete(tabId);
  tabUrls.delete(tabId);
  blockedLogsByTab.delete(tabId);
}

const EXTENSIONS_REGISTRY_FILE = path.join(USER_DATA_DIR, 'installed-extensions.json');

function readSavedExtensionPaths() {
  try {
    if (!fs.existsSync(EXTENSIONS_REGISTRY_FILE)) return [];
    const raw = JSON.parse(fs.readFileSync(EXTENSIONS_REGISTRY_FILE, 'utf8'));
    return Array.isArray(raw) ? raw.filter((p) => typeof p === 'string') : [];
  } catch {
    return [];
  }
}

function writeSavedExtensionPaths(paths) {
  try {
    const unique = Array.from(new Set(paths.filter((p) => typeof p === 'string' && p.length > 0)));
    fs.writeFileSync(EXTENSIONS_REGISTRY_FILE, JSON.stringify(unique, null, 2), 'utf8');
  } catch (err) {
    console.warn('[Vellum] Failed to persist extension registry:', err.message);
  }
}

async function loadExtensionCompat(targetSession, dirPath) {
  if (targetSession.extensions && typeof targetSession.extensions.loadExtension === 'function') {
    return targetSession.extensions.loadExtension(dirPath, { allowFileAccess: true });
  }
  return targetSession.loadExtension(dirPath, { allowFileAccess: true });
}

function removeExtensionCompat(targetSession, extId) {
  if (targetSession.extensions && typeof targetSession.extensions.removeExtension === 'function') {
    targetSession.extensions.removeExtension(extId);
    return;
  }
  targetSession.removeExtension(extId);
}

function getAllExtensionsCompat(targetSession) {
  if (targetSession.extensions && typeof targetSession.extensions.getAllExtensions === 'function') {
    return targetSession.extensions.getAllExtensions();
  }
  return targetSession.getAllExtensions();
}

function resolveExtensionIconDataUrl(ext) {
  try {
    const manifest = ext.manifest || {};
    const icons = manifest.icons || manifest.action?.default_icon || manifest.browser_action?.default_icon;
    let relIcon = '';
    if (typeof icons === 'string') {
      relIcon = icons;
    } else if (icons && typeof icons === 'object') {
      const sizes = Object.keys(icons).sort((a, b) => Number(b) - Number(a));
      relIcon = sizes.length > 0 ? icons[sizes[0]] : '';
    }
    if (!relIcon || !ext.path) return null;
    const absIcon = path.join(ext.path, relIcon);
    if (!fs.existsSync(absIcon)) return null;
    const buf = fs.readFileSync(absIcon);
    const extName = path.extname(absIcon).toLowerCase();
    const mime =
      extName === '.svg'
        ? 'image/svg+xml'
        : extName === '.jpg' || extName === '.jpeg'
          ? 'image/jpeg'
          : 'image/png';
    return `data:${mime};base64,${buf.toString('base64')}`;
  } catch {
    return null;
  }
}

function serializeInstalledExtensions(targetSession) {
  const loaded = getAllExtensionsCompat(targetSession) || [];
  return loaded.map((ext) => {
    const manifest = ext.manifest || {};
    const popupRel =
      manifest.action?.default_popup ||
      manifest.browser_action?.default_popup ||
      manifest.page_action?.default_popup ||
      manifest.options_ui?.page ||
      manifest.options_page ||
      '';
    const cleanRel = String(popupRel).replace(/^\.?\/+/, '');
    return {
      id: ext.id,
      name: ext.name || manifest.name || 'Chromium Eklentisi',
      version: ext.version || manifest.version || '1.0.0',
      description: manifest.description || '',
      path: ext.path || '',
      iconDataUrl: resolveExtensionIconDataUrl(ext),
      popupUrl: cleanRel ? `chrome-extension://${ext.id}/${cleanRel}` : null,
    };
  });
}

const extensionPopupWindows = new Set();

function broadcastExtensions(targetSession) {
  if (!uiView || uiView.webContents.isDestroyed()) return;
  uiView.webContents.send('vellum-ui-event', {
    type: 'extensions-updated',
    extensions: serializeInstalledExtensions(targetSession),
  });
}

async function installCrxExtensionFlow(rawInput) {
  const defaultSession = session.defaultSession;
  const { extensionId, extDir, manifest } = await downloadAndExtractCrx(rawInput, USER_DATA_DIR);

  // Remove previous loaded copy if reinstalling same extension
  try {
    const existing = (getAllExtensionsCompat(defaultSession) || []).find(
      (e) => e.id === extensionId || e.path === extDir
    );
    if (existing) {
      removeExtensionCompat(defaultSession, existing.id);
    }
  } catch {
    // Ignore
  }

  const loaded = await loadExtensionCompat(defaultSession, extDir);
  const saved = readSavedExtensionPaths();
  saved.push(extDir);
  writeSavedExtensionPaths(saved);
  broadcastExtensions(defaultSession);

  return {
    ok: true,
    id: loaded?.id || extensionId,
    name: loaded?.name || manifest?.name || extensionId,
    version: loaded?.version || manifest?.version || '1.0.0',
  };
}

function removeCrxExtensionFlow(extId) {
  const defaultSession = session.defaultSession;
  const loaded = getAllExtensionsCompat(defaultSession) || [];
  const target = loaded.find((e) => e.id === extId);
  try {
    removeExtensionCompat(defaultSession, extId);
  } catch {
    // Ignore if already removed
  }

  const managedExtRoot = path.resolve(USER_DATA_DIR, 'extensions');
  if (target?.path) {
    const remaining = readSavedExtensionPaths().filter((p) => p !== target.path);
    writeSavedExtensionPaths(remaining);
    const resolvedTarget = path.resolve(target.path);
    if (resolvedTarget.startsWith(managedExtRoot + path.sep)) {
      fs.rmSync(resolvedTarget, { recursive: true, force: true });
    }
  }
  broadcastExtensions(defaultSession);
  return { ok: true };
}

async function loadInstalledChromeExtensions(defaultSession) {
  const extDir = path.join(USER_DATA_DIR, 'Extensions');
  fs.mkdirSync(extDir, { recursive: true });

  const candidatePaths = new Set(readSavedExtensionPaths());
  try {
    const entries = fs.readdirSync(extDir, { withFileTypes: true });
    for (const entry of entries) {
      if (!entry.isDirectory()) continue;
      candidatePaths.add(path.join(extDir, entry.name));
    }
  } catch (err) {
    console.warn('[Vellum] Extension scan warning:', err.message);
  }

  let loadedCount = 0;
  for (const fullPath of candidatePaths) {
    try {
      if (fs.existsSync(path.join(fullPath, 'manifest.json'))) {
        await loadExtensionCompat(defaultSession, fullPath);
        loadedCount += 1;
      }
    } catch (err) {
      console.warn(`[Vellum] Extension load skipped (${fullPath}):`, err.message);
    }
  }
  return loadedCount;
}

function handleVesperIpc(cmd) {
  if (!cmd || !cmd.domain || !cmd.payload || !mainWindow) return;
  const { domain, payload } = cmd;

  if (domain === 'window') {
    switch (payload.action) {
      case 'minimize':
        mainWindow.minimize();
        break;
      case 'toggleMaximize':
        if (mainWindow.isMaximized()) mainWindow.unmaximize();
        else mainWindow.maximize();
        break;
      case 'close':
        mainWindow.close();
        break;
      case 'resizeViewport':
        if (payload.rect) {
          viewportBounds = payload.rect;
          syncActiveTabVisibility();
        }
        break;
      case 'setOverlayFocus':
        overlayFocused = Boolean(payload.focused);
        syncActiveTabVisibility();
        if (overlayFocused && uiView && !uiView.webContents.isDestroyed()) {
          uiView.webContents.focus();
        }
        break;
      case 'setMediaPopover':
        mediaPopoverOpen = Boolean(payload.open);
        if (typeof payload.sidebarWidth === 'number') {
          mediaPopoverSidebarWidth = payload.sidebarWidth;
        }
        if (payload.state) {
          mediaPopoverState = payload.state;
        }
        syncMediaPopoverLayer();
        break;
      case 'closeMediaPopover':
        mediaPopoverOpen = false;
        detachMediaPopoverView();
        if (uiView && !uiView.webContents.isDestroyed()) {
          uiView.webContents
            .executeJavaScript("window.dispatchEvent(new CustomEvent('vellum-media-popover-closed'))")
            .catch(() => {});
        }
        break;
      case 'setDownloadsPopover':
        downloadsPopoverOpen = Boolean(payload.open);
        if (typeof payload.sidebarWidth === 'number') {
          downloadsPopoverSidebarWidth = payload.sidebarWidth;
        }
        if (payload.labels) {
          downloadsPopoverLabels = payload.labels;
        }
        syncDownloadsPopoverLayer();
        break;
      case 'closeDownloadsPopover':
        downloadsPopoverOpen = false;
        detachDownloadsPopoverView();
        if (uiView && !uiView.webContents.isDestroyed()) {
          uiView.webContents
            .executeJavaScript(
              "window.dispatchEvent(new CustomEvent('vellum-downloads-popover-closed'))"
            )
            .catch(() => {});
        }
        break;
      default:
        break;
    }
    return;
  }

  if (domain === 'shield' && privacyShield) {
    if (payload.action === 'setEnabled') {
      privacyShield.setEnabled(payload.enabled);
    } else if (payload.action === 'setSiteEnabled') {
      privacyShield.setSiteEnabled(payload.site, payload.enabled);
    } else if (payload.action === 'setHttpsUpgrade') {
      privacyShield.setHttpsUpgrade(payload.enabled);
    }
    return;
  }

  if (domain === 'tab') {
    const tabId = payload.tab_id || activeTabId;
    switch (payload.action) {
      case 'activate': {
        activeTabId = tabId;
        const initialUrl = typeof payload.url === 'string' ? payload.url : (tabUrls.get(tabId) || '');
        tabUrls.set(tabId, initialUrl);
        let activeView = tabViews.get(tabId);
        if (
          (!activeView || activeView.webContents.isDestroyed()) &&
          isExternalWebUrl(initialUrl)
        ) {
          activeView = getOrCreateTabView(tabId);
          activeView.webContents.loadURL(initialUrl).catch(() => {});
        }
        if (activeView && extensions && !activeView.webContents.isDestroyed()) {
          extensions.selectTab(activeView.webContents);
        }
        syncActiveTabVisibility();
        emitWebStoreDetection(tabId, activeView?.webContents || null);
        break;
      }
      case 'navigate': {
        activeTabId = tabId;
        const url = payload.url || '';
        tabUrls.set(tabId, url);
        if (isExternalWebUrl(url)) {
          const view = getOrCreateTabView(tabId);
          if (view.webContents.getURL() !== url) {
            blockedLogsByTab.set(tabId, []);
            view.webContents.loadURL(url).catch(() => {});
          }
          if (extensions) extensions.selectTab(view.webContents);
          syncActiveTabVisibility();
        } else {
          hideTabView(tabId);
          syncActiveTabVisibility();
        }
        break;
      }
      case 'create': {
        const newTabId = payload.tab_id || activeTabId;
        const url = payload.url || 'vesper://newtab';
        tabUrls.set(newTabId, url);
        if (payload.activate) {
          activeTabId = newTabId;
        }
        if (isExternalWebUrl(url)) {
          const view = getOrCreateTabView(newTabId);
          view.webContents.loadURL(url).catch(() => {});
          if (payload.activate && extensions) {
            extensions.selectTab(view.webContents);
          }
        }
        if (payload.activate) {
          syncActiveTabVisibility();
        }
        break;
      }
      case 'close':
      case 'sleep':
        // Real Chromium hibernation: closes the underlying WebContentsView to reclaim RAM
        destroyTabView(tabId);
        break;
      case 'goBack': {
        const view = tabViews.get(tabId);
        if (view?.webContents.navigationHistory.canGoBack()) {
          view.webContents.navigationHistory.goBack();
        }
        break;
      }
      case 'goForward': {
        const view = tabViews.get(tabId);
        if (view?.webContents.navigationHistory.canGoForward()) {
          view.webContents.navigationHistory.goForward();
        }
        break;
      }
      case 'reload': {
        const view = tabViews.get(tabId);
        if (view && !view.webContents.isDestroyed()) {
          view.webContents.reload();
        }
        break;
      }
      case 'findInPage': {
        const view = tabViews.get(tabId);
        if (view && !view.webContents.isDestroyed() && payload.query) {
          view.webContents.findInPage(payload.query, {
            forward: payload.forward !== false,
            matchCase: Boolean(payload.match_case),
            findNext: Boolean(payload.find_next),
          });
        }
        break;
      }
      case 'stopFinding': {
        const view = tabViews.get(tabId);
        if (view && !view.webContents.isDestroyed()) {
          view.webContents.stopFindInPage('clearSelection');
        }
        break;
      }
      case 'openDevTools': {
        const view = tabViews.get(tabId);
        if (view && !view.webContents.isDestroyed() && view.getVisible()) {
          view.webContents.openDevTools({ mode: 'detach' });
        } else if (!app.isPackaged && uiView && !uiView.webContents.isDestroyed()) {
          uiView.webContents.openDevTools({ mode: 'detach' });
        }
        break;
      }
      case 'print': {
        const view = tabViews.get(tabId);
        if (view && !view.webContents.isDestroyed() && view.getVisible()) {
          view.webContents.print();
        }
        break;
      }
      default:
        break;
    }
    return;
  }

  if (domain === 'media') {
    const view = tabViews.get(payload.tab_id || activeTabId);
    if (!view || view.webContents.isDestroyed()) return;

    switch (payload.action) {
      case 'setMuted':
        view.webContents.setAudioMuted(Boolean(payload.muted));
        break;
      case 'setVolumeBoost': {
        const gainVal = Number.isFinite(Number(payload.gain_percent))
          ? Number(payload.gain_percent)
          : 100;
        runMediaCommand(
          view.webContents,
          `window.__VESPER_MEDIA__?.setVolume(${gainVal}, ${Boolean(payload.bass_boost)})`
        );
        break;
      }
      case 'setAudioOnly':
        runMediaCommand(
          view.webContents,
          `window.__VESPER_MEDIA__?.setAudioOnly(${Boolean(payload.enabled)})`
        );
        break;
      case 'togglePip':
        runMediaCommand(view.webContents, `window.__VESPER_MEDIA__?.togglePiP()`);
        break;
      case 'transport': {
        const control = payload.control || 'playPause';
        runMediaCommand(
          view.webContents,
          `window.__VESPER_MEDIA__?.transport(${JSON.stringify(control)})`
        );
        break;
      }
      default:
        break;
    }
    return;
  }

  if (domain === 'settings') {
    const defaultSession = session.defaultSession;
    if (payload.action === 'apply') {
      runtimePrivacySettings = {
        httpsOnly: payload.httpsOnly !== false,
        webrtcProtection: payload.webrtcProtection !== false,
        blockThirdPartyCookies: payload.blockThirdPartyCookies !== false,
      };
      if (privacyShield) {
        privacyShield.setHttpsUpgrade(runtimePrivacySettings.httpsOnly);
        privacyShield.setBlockThirdPartyCookies(runtimePrivacySettings.blockThirdPartyCookies);
      }
      for (const view of tabViews.values()) {
        applyWebRtcPolicyToView(view);
      }
      savePersistedSettings(runtimePrivacySettings);
    } else if (payload.action === 'clearBrowsingData') {
      Promise.all([
        defaultSession.clearCache(),
        defaultSession.clearStorageData({
          storages: ['cookies', 'cachestorage', 'shadercache'],
        }),
      ])
        .then(() => {
          if (uiView && !uiView.webContents.isDestroyed()) {
            uiView.webContents.send('vellum-ui-event', {
              type: 'browsing-data-cleared',
              timestamp: Date.now(),
            });
          }
        })
        .catch(() => {});
    } else if (payload.action === 'openUserDataFolder') {
      shell.openPath(app.getPath('userData')).catch(() => {});
    } else if (payload.action === 'getCertificates') {
      if (uiView && !uiView.webContents.isDestroyed()) {
        uiView.webContents.send('vellum-ui-event', {
          type: 'certificates-data',
          data: collectCertificateSummary(),
        });
      }
    } else if (payload.action === 'getNotificationPermissions') {
      broadcastNotificationPermissions();
    } else if (payload.action === 'setNotificationPermission') {
      const origin = normalizeOriginKey(payload.origin);
      const perm = payload.permission === 'granted' ? 'granted' : 'denied';
      if (origin) {
        notificationPermissionsMap.set(origin, {
          origin,
          permission: perm,
          updatedAt: Date.now(),
        });
        grantedOriginPermissions.set(`${origin}|notifications`, perm === 'granted');
        saveNotificationPermissions();
        broadcastNotificationPermissions();
      }
    } else if (payload.action === 'removeNotificationPermission') {
      const origin = normalizeOriginKey(payload.origin);
      if (origin) {
        notificationPermissionsMap.delete(origin);
        grantedOriginPermissions.delete(`${origin}|notifications`);
        saveNotificationPermissions();
        broadcastNotificationPermissions();
      }
    } else if (payload.action === 'testNotification') {
      triggerNotificationChime();
      try {
        if (Notification.isSupported()) {
          new Notification({
            title: 'Vellum Browser',
            body: 'Modern bildirim sistemi ve sesi aktif!',
            silent: true,
          }).show();
        }
      } catch {
        // Ignore OS notification errors
      }
    } else if (payload.action === 'checkDefaultBrowser') {
      checkIsDefaultBrowser().then((isDefault) => {
        if (uiView && !uiView.webContents.isDestroyed()) {
          uiView.webContents.send('vellum-ui-event', {
            type: 'default-browser-status',
            isDefault,
          });
        }
      });
    } else if (payload.action === 'setDefaultBrowser') {
      setAsDefaultBrowser().then(async (res) => {
        const isDefault =
          typeof res?.isDefault === 'boolean' ? res.isDefault : await checkIsDefaultBrowser();
        if (uiView && !uiView.webContents.isDestroyed()) {
          uiView.webContents.send('vellum-ui-event', {
            type: 'default-browser-status',
            isDefault,
            openedSettings: Boolean(res?.openedSettings),
          });
        }
      });
    } else if (payload.action === 'importCookies') {
      dialog
        .showOpenDialog(mainWindow, {
          title: 'Çerez / Oturum Dosyası Seç (.json / .txt)',
          properties: ['openFile'],
          filters: [
            { name: 'Cookie Files (JSON / Netscape TXT)', extensions: ['json', 'txt'] },
            { name: 'All Files', extensions: ['*'] },
          ],
        })
        .then(async (result) => {
          if (result.canceled || !result.filePaths?.[0]) return;
          const filePath = result.filePaths[0];
          try {
            const stat = fs.statSync(filePath);
            if (stat.size > 10 * 1024 * 1024) {
              throw new Error('Dosya boyutu 10 MB sınırını aşıyor.');
            }
            const rawText = fs.readFileSync(filePath, 'utf8');
            const parsedCookies = parseCookiesFileContent(rawText);
            if (parsedCookies.length === 0) {
              throw new Error('Dosyada geçerli çerez kaydı bulunamadı.');
            }

            let imported = 0;
            let skipped = 0;
            const nowSec = Math.floor(Date.now() / 1000);

            for (const c of parsedCookies) {
              try {
                const name = String(c.name || '').trim();
                const value = String(c.value ?? '');
                const rawDomain = String(c.domain || '').trim();
                if (!name || !rawDomain) {
                  skipped += 1;
                  continue;
                }

                const isHostPrefix = name.startsWith('__Host-');
                const isSecurePrefix = name.startsWith('__Secure-');
                const cleanHost = rawDomain.replace(/^\./, '');
                const cookiePath = isHostPrefix ? '/' : String(c.path || '/') || '/';
                const rawSameSite = String(c.sameSite || '').toLowerCase();
                let sameSite = 'unspecified';
                if (rawSameSite === 'no_restriction' || rawSameSite === 'none') {
                  sameSite = 'no_restriction';
                } else if (rawSameSite === 'lax') {
                  sameSite = 'lax';
                } else if (rawSameSite === 'strict') {
                  sameSite = 'strict';
                }

                const secure =
                  Boolean(c.secure) ||
                  isHostPrefix ||
                  isSecurePrefix ||
                  sameSite === 'no_restriction';

                const details = {
                  url: `${secure ? 'https' : 'http'}://${cleanHost}${cookiePath.startsWith('/') ? cookiePath : '/' + cookiePath}`,
                  name,
                  value,
                  path: cookiePath,
                  secure,
                  httpOnly: Boolean(c.httpOnly),
                  sameSite,
                };

                if (!isHostPrefix && !c.hostOnly) {
                  details.domain = rawDomain;
                }

                const exp = Number(c.expirationDate);
                if (Number.isFinite(exp) && exp > nowSec) {
                  details.expirationDate = exp;
                }

                await defaultSession.cookies.set(details);
                imported += 1;
              } catch {
                skipped += 1;
              }
            }

            if (typeof defaultSession.cookies.flushStore === 'function') {
              await defaultSession.cookies.flushStore();
            }

            if (uiView && !uiView.webContents.isDestroyed()) {
              uiView.webContents.send('vellum-ui-event', {
                type: 'cookies-imported',
                imported,
                skipped,
              });
            }
          } catch (err) {
            if (uiView && !uiView.webContents.isDestroyed()) {
              uiView.webContents.send('vellum-ui-event', {
                type: 'cookies-imported',
                imported: 0,
                skipped: 0,
                error: err?.message || 'Çerez dosyası okunamadı.',
              });
            }
          }
        })
        .catch(() => {});
    }
    return;
  }

  if (domain === 'extension') {
    const defaultSession = session.defaultSession;
    if (payload.action === 'list') {
      broadcastExtensions(defaultSession);
    } else if (payload.action === 'loadUnpacked') {
      dialog
        .showOpenDialog(mainWindow, {
          title: 'Chromium Eklenti Klasörü Seç (manifest.json içeren)',
          properties: ['openDirectory'],
        })
        .then(async (result) => {
          if (result.canceled || !result.filePaths?.[0]) return;
          const dirPath = result.filePaths[0];
          if (!fs.existsSync(path.join(dirPath, 'manifest.json'))) {
            if (uiView && !uiView.webContents.isDestroyed()) {
              uiView.webContents.send('vellum-ui-event', {
                type: 'extension-error',
                message: 'Seçilen klasörde manifest.json bulunamadı.',
              });
            }
            return;
          }
          try {
            await loadExtensionCompat(defaultSession, dirPath);
            const saved = readSavedExtensionPaths();
            saved.push(dirPath);
            writeSavedExtensionPaths(saved);
            broadcastExtensions(defaultSession);
          } catch (err) {
            if (uiView && !uiView.webContents.isDestroyed()) {
              uiView.webContents.send('vellum-ui-event', {
                type: 'extension-error',
                message: err?.message || 'Eklenti yüklenemedi.',
              });
            }
          }
        })
        .catch(() => {});
    } else if (payload.action === 'remove' && payload.extension_id) {
      removeCrxExtensionFlow(payload.extension_id);
    } else if (payload.action === 'openPopup' && payload.extension_id) {
      const list = serializeInstalledExtensions(defaultSession);
      const target = list.find((e) => e.id === payload.extension_id);
      if (target?.popupUrl) {
        try {
          // Close any previously open extension popover
          for (const existingWin of Array.from(extensionPopupWindows)) {
            if (!existingWin.isDestroyed()) existingWin.close();
          }
          const winBounds = mainWindow ? mainWindow.getBounds() : { x: 100, y: 100, width: 1200, height: 800 };
          const popW = 400;
          const popH = 560;
          const popX = Math.max(0, Math.round(winBounds.x + winBounds.width - popW - 24));
          const popY = Math.max(0, Math.round(winBounds.y + 52));

          const popupWin = new BrowserWindow({
            width: popW,
            height: popH,
            x: popX,
            y: popY,
            frame: false,
            resizable: false,
            skipTaskbar: true,
            show: true,
            autoHideMenuBar: true,
            alwaysOnTop: true,
            backgroundColor: '#131620',
            title: target.name,
            webPreferences: {
              session: defaultSession,
              preload: path.join(__dirname, 'extensionPreload.cjs'),
              contextIsolation: false,
              nodeIntegration: false,
              sandbox: false,
            },
          });
          extensionPopupWindows.add(popupWin);
          popupWin.webContents.on('will-navigate', (navEvent, navUrl) => {
            if (!navUrl.startsWith('chrome-extension://')) {
              navEvent.preventDefault();
              if (navUrl.startsWith('http://') || navUrl.startsWith('https://')) {
                openUrlInNewTabFromHost(navUrl);
              }
            }
          });
          popupWin.webContents.setWindowOpenHandler(({ url }) => {
            if (url.startsWith('http://') || url.startsWith('https://')) {
              openUrlInNewTabFromHost(url);
            }
            return { action: 'deny' };
          });
          popupWin.on('blur', () => {
            if (!popupWin.isDestroyed()) popupWin.close();
          });
          popupWin.on('closed', () => {
            extensionPopupWindows.delete(popupWin);
          });
          popupWin
            .loadURL(target.popupUrl)
            .then(() => {
              if (!popupWin.isDestroyed()) popupWin.focus();
            })
            .catch((err) => {
              console.warn('[Vellum] Extension popup load error:', err?.message);
            });
        } catch (err) {
          console.warn('[Vellum] Extension popup window error:', err?.message);
        }
      }
    }
    return;
  }

  if (domain === 'download') {
    const rec = payload.download_id ? downloadRecords.get(payload.download_id) : null;
    if (payload.action === 'pause' && rec?.item) {
      if (rec.item.isPaused()) rec.item.resume();
      else rec.item.pause();
    } else if (payload.action === 'resume' && rec?.item) {
      rec.item.resume();
    } else if (payload.action === 'cancel' && rec?.item) {
      rec.item.cancel();
    } else if (payload.action === 'revealInFolder') {
      if (rec?.meta?.savePath) {
        shell.showItemInFolder(rec.meta.savePath);
      } else {
        shell.openPath(app.getPath('downloads')).catch(() => {});
      }
    }
    return;
  }
}

function mimeFor(filePath) {
  if (filePath.endsWith('.html')) return 'text/html; charset=utf-8';
  if (filePath.endsWith('.js') || filePath.endsWith('.mjs')) return 'application/javascript; charset=utf-8';
  if (filePath.endsWith('.css')) return 'text/css; charset=utf-8';
  if (filePath.endsWith('.svg')) return 'image/svg+xml';
  if (filePath.endsWith('.png')) return 'image/png';
  if (filePath.endsWith('.woff2')) return 'font/woff2';
  return 'application/octet-stream';
}

function startUiStaticServer(distDir) {
  const resolvedDist = path.resolve(distDir);
  return new Promise((resolve) => {
    const server = http.createServer((req, res) => {
      const reqPath = (req.url || '/').split('?')[0];
      const safeRel = reqPath === '/' ? 'index.html' : reqPath.replace(/^\/+/, '');
      let target = path.resolve(resolvedDist, safeRel);
      if (
        (!target.startsWith(resolvedDist + path.sep) && target !== resolvedDist) ||
        !fs.existsSync(target) ||
        fs.statSync(target).isDirectory()
      ) {
        target = path.join(resolvedDist, 'index.html');
      }
      fs.readFile(target, (err, data) => {
        if (err) {
          res.writeHead(404);
          res.end('Not found');
          return;
        }
        res.writeHead(200, {
          'Content-Type': mimeFor(target),
          'Cache-Control': 'no-store',
          'X-Content-Type-Options': 'nosniff',
          'X-Frame-Options': 'DENY',
          'Referrer-Policy': 'no-referrer',
        });
        res.end(data);
      });
    });

    server.on('error', () => {
      server.listen(0, '127.0.0.1', () => {
        const addr = server.address();
        resolve(`http://127.0.0.1:${addr.port}`);
      });
    });

    server.listen(47891, '127.0.0.1', () => {
      const addr = server.address();
      resolve(`http://127.0.0.1:${addr.port}`);
    });
  });
}

async function createMainWindow() {
  const defaultSession = session.defaultSession;
  defaultSession.setUserAgent(CLEAN_CHROME_UA);
  loadPersistedSettings();

  // 1. Attach Firefox-level Privacy Shield (EasyList + Live Blocked Logs + Video Whitelist + HTTPS Upgrade + 3P Cookie Block)
  privacyShield = attachPrivacyShield(defaultSession, {
    resolveTabInfo: findTabInfoByWebContentsId,
    onBlocked: recordBlockedLog,
  });
  privacyShield.setHttpsUpgrade(runtimePrivacySettings.httpsOnly);
  privacyShield.setBlockThirdPartyCookies(runtimePrivacySettings.blockThirdPartyCookies);

  // 1b. Attach Real File Download Manager (`will-download` -> system Downloads folder + live IPC)
  attachDownloadManager(defaultSession);

  // 1c. Attach WebHID / WebUSB / WebSerial / WebBluetooth Hardware Driver Support
  attachWebHardwareDrivers(defaultSession);

  // 2. Initialize Chrome Extensions Host (`electron-chrome-extensions`)
  try {
    extensions = new ElectronChromeExtensions({
      license: 'GPL-3.0',
      session: defaultSession,
    });
  } catch (err) {
    console.warn('[VesperBrowser] Chrome Extensions init warning:', err.message);
  }
  const loadedExtCount = await loadInstalledChromeExtensions(defaultSession);

  // 3. Create Frameless BaseWindow + Full-Window UI WebContentsView
  const appIconPath = path.join(__dirname, 'assets', 'icons', 'icon.png');
  mainWindow = new BaseWindow({
    width: 1360,
    height: 860,
    minWidth: 900,
    minHeight: 600,
    frame: false,
    backgroundColor: '#0B0C10',
    title: 'Vellum',
    ...(fs.existsSync(appIconPath) ? { icon: appIconPath } : {}),
  });

  uiView = new WebContentsView({
    webPreferences: {
      preload: path.join(__dirname, 'preload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
    },
  });
  uiView.setBackgroundColor('#0B0C10');
  uiView.webContents.on('will-navigate', (navEvent, navUrl) => {
    if (!/^http:\/\/(127\.0\.0\.1|localhost):\d+/i.test(navUrl)) {
      navEvent.preventDefault();
    }
  });
  uiView.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  mainWindow.contentView.addChildView(uiView);

  const resizeUiView = () => {
    if (!mainWindow || !uiView) return;
    const [w, h] = mainWindow.getContentSize();
    if (w > 0 && h > 0) {
      uiView.setBounds({ x: 0, y: 0, width: w, height: h });
      syncActiveTabVisibility();
    }
  };

  const scheduleResizeUiView = () => {
    resizeUiView();
    setImmediate(resizeUiView);
    setTimeout(resizeUiView, 60);
  };

  resizeUiView();
  mainWindow.on('resize', scheduleResizeUiView);
  mainWindow.on('resized', scheduleResizeUiView);
  mainWindow.on('maximize', scheduleResizeUiView);
  mainWindow.on('unmaximize', scheduleResizeUiView);
  mainWindow.on('enter-full-screen', scheduleResizeUiView);
  mainWindow.on('leave-full-screen', scheduleResizeUiView);
  mainWindow.on('focus', () => {
    checkIsDefaultBrowser().then((isDefault) => {
      if (uiView && !uiView.webContents.isDestroyed()) {
        uiView.webContents.send('vellum-ui-event', {
          type: 'default-browser-status',
          isDefault,
        });
      }
    });
  });
  mainWindow.contentView.on('bounds-changed', resizeUiView);
  mainWindow.on('closed', () => {
    detachMediaPopoverView();
    detachDownloadsPopoverView();
    if (mediaPopoverView && !mediaPopoverView.webContents.isDestroyed()) {
      mediaPopoverView.webContents.close();
    }
    mediaPopoverView = null;
    if (downloadsPopoverView && !downloadsPopoverView.webContents.isDestroyed()) {
      downloadsPopoverView.webContents.close();
    }
    downloadsPopoverView = null;
    for (const id of Array.from(tabViews.keys())) {
      destroyTabView(id);
    }
    mainWindow = null;
    uiView = null;
  });

  // Load Vellum React UI (`ui-dist` when packaged in ASAR, `../ui/dist` in local prod, `http://localhost:5173` in dev)
  const isDev = process.env.VESPER_DEV === '1';
  const packagedDist = path.join(__dirname, 'ui-dist');
  const localDist = path.resolve(__dirname, '..', 'ui', 'dist');
  const distDir =
    app.isPackaged && fs.existsSync(packagedDist)
      ? packagedDist
      : fs.existsSync(localDist)
        ? localDist
        : packagedDist;

  if (isDev) {
    await uiView.webContents.loadURL('http://localhost:5173');
  } else {
    const localUiUrl = await startUiStaticServer(distDir);
    await uiView.webContents.loadURL(localUiUrl);
  }

  broadcastExtensions(defaultSession);
  checkIsDefaultBrowser().then((isDefault) => {
    if (uiView && !uiView.webContents.isDestroyed()) {
      uiView.webContents.send('vellum-ui-event', {
        type: 'default-browser-status',
        isDefault,
      });
    }
  });
  if (pendingLaunchUrl) {
    const urlToOpen = pendingLaunchUrl;
    pendingLaunchUrl = null;
    setTimeout(() => openUrlInNewTabFromHost(urlToOpen), 350);
  }

  console.log('Vellum Browser v0.4.0 (Electron + Chromium) initialized.');
  console.log(`  • Active Render Engine: Electron ${process.versions.electron} / Chromium ${process.versions.chrome}`);
  console.log(`  • Persistent UserData Profile: ${USER_DATA_DIR}`);
  console.log('  • Privacy Shield: EasyList + Video Whitelist + Auto HTTPS + 3P Cookie Block + WebRTC Hardening');
  console.log(`  • Chrome Extensions Host: Ready (${loadedExtCount} loaded from UserData/Extensions)`);
}

let currentExtensionProxyConfig = { mode: 'system' };

function formatProxyServer(server) {
  if (!server || !server.host) return '';
  const scheme = server.scheme || 'http';
  const port = server.port ? `:${server.port}` : '';
  return `${scheme}://${server.host}${port}`;
}

async function applyChromeProxyConfig(targetSession, config) {
  if (!config || config.mode === 'system') {
    currentExtensionProxyConfig = { mode: 'system' };
    await targetSession.setProxy({ mode: 'system' });
    return;
  }
  if (config.mode === 'direct') {
    currentExtensionProxyConfig = { mode: 'direct' };
    await targetSession.setProxy({ mode: 'direct' });
    return;
  }
  if (config.mode === 'pac_script' && config.pacScript) {
    currentExtensionProxyConfig = config;
    const pacUrl =
      config.pacScript.url ||
      (config.pacScript.data
        ? `data:application/x-ns-proxy-autoconfig;base64,${Buffer.from(
            config.pacScript.data,
            'utf8'
          ).toString('base64')}`
        : '');
    if (pacUrl) {
      await targetSession.setProxy({ mode: 'pac_script', pacScript: pacUrl });
    }
    return;
  }
  if (config.mode === 'fixed_servers' && config.rules) {
    currentExtensionProxyConfig = config;
    const rules = [];
    if (config.rules.singleProxy) {
      const s = formatProxyServer(config.rules.singleProxy);
      if (s) rules.push(s);
    } else {
      if (config.rules.proxyForHttp) {
        const s = formatProxyServer(config.rules.proxyForHttp);
        if (s) rules.push(`http=${s}`);
      }
      if (config.rules.proxyForHttps) {
        const s = formatProxyServer(config.rules.proxyForHttps);
        if (s) rules.push(`https=${s}`);
      }
      if (config.rules.fallbackProxy) {
        const s = formatProxyServer(config.rules.fallbackProxy);
        if (s) rules.push(s);
      }
    }
    const bypass = Array.isArray(config.rules.bypassList)
      ? config.rules.bypassList.join(',')
      : '<local>';
    await targetSession.setProxy({
      mode: 'fixed_servers',
      proxyRules: rules.join(';'),
      proxyBypassRules: bypass,
    });
  }
}

ipcMain.handle('vellum-ext-api', async (_event, req) => {
  const defaultSession = session.defaultSession;
  const action = req?.action || '';
  const payload = req?.payload || {};

  switch (action) {
    case 'proxy.get':
      return {
        value: currentExtensionProxyConfig,
        levelOfControl: 'controllable_by_this_extension',
      };
    case 'proxy.set':
      await applyChromeProxyConfig(defaultSession, payload.value || payload);
      return {
        value: currentExtensionProxyConfig,
        levelOfControl: 'controlled_by_this_extension',
      };
    case 'proxy.clear':
      await applyChromeProxyConfig(defaultSession, { mode: 'system' });
      return {
        value: currentExtensionProxyConfig,
        levelOfControl: 'controllable_by_this_extension',
      };
    case 'privacy.setWebRTC': {
      const policy =
        typeof payload.policy === 'string' ? payload.policy : 'default_public_interface_only';
      for (const view of tabViews.values()) {
        if (!view.webContents.isDestroyed() && view.webContents.setWebRTCIPHandlingPolicy) {
          view.webContents.setWebRTCIPHandlingPolicy(policy);
        }
      }
      return { ok: true };
    }
    case 'notifications.create':
      try {
        if (Notification.isSupported()) {
          new Notification({
            title: payload.title || 'Vellum',
            body: payload.message || '',
          }).show();
        }
      } catch {
        // Ignore notification errors
      }
      return { ok: true };
    case 'browsingData.clear':
      await Promise.all([
        defaultSession.clearCache(),
        defaultSession.clearStorageData({
          storages: ['cookies', 'cachestorage', 'shadercache'],
        }),
      ]);
      return { ok: true };
    case 'management.getAll':
      return serializeInstalledExtensions(defaultSession).map((ext) => ({
        id: ext.id,
        name: ext.name,
        version: ext.version,
        description: ext.description,
        enabled: true,
        type: 'extension',
      }));
    default:
      return null;
  }
});

ipcMain.handle('install-crx-extension', async (_event, rawInput) => {
  try {
    return await installCrxExtensionFlow(rawInput);
  } catch (err) {
    return {
      ok: false,
      error: err?.message || 'Eklenti indirilemedi veya kurulamadı.',
    };
  }
});

ipcMain.handle('remove-crx-extension', async (_event, extensionId) => {
  try {
    return removeCrxExtensionFlow(extensionId);
  } catch (err) {
    return {
      ok: false,
      error: err?.message || 'Eklenti kaldırılamadı.',
    };
  }
});

ipcMain.on('get-system-locale-sync', (event) => {
  try {
    event.returnValue = app.getLocale() || 'en';
  } catch {
    event.returnValue = 'en';
  }
});

ipcMain.on('show-item-in-folder', (_event, filePath) => {
  if (typeof filePath === 'string' && filePath.length > 0) {
    const resolved = path.resolve(filePath);
    if (fs.existsSync(resolved)) {
      shell.showItemInFolder(resolved);
    }
  }
});

ipcMain.on('vesper-ipc', (_event, rawPayload) => {
  try {
    const cmd = typeof rawPayload === 'string' ? JSON.parse(rawPayload) : rawPayload;
    handleVesperIpc(cmd);
  } catch (err) {
    console.warn('[VesperIPC] Malformed payload:', err.message);
  }
});

app.whenReady().then(() => {
  createMainWindow().catch((err) => {
    console.error('Failed to launch VesperBrowser:', err);
    app.exit(1);
  });
});

app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') {
    app.quit();
  }
});
