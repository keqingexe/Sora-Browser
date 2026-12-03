'use strict';

const { webFrame } = require('electron');

const chromeFull = process.versions.chrome || '134.0.0.0';
const chromeMajor = chromeFull.split('.')[0] || '134';
const platformName =
  process.platform === 'win32'
    ? 'Windows'
    : process.platform === 'darwin'
      ? 'macOS'
      : 'Linux';

const stealthPatch = `
(function() {
  try {
    Object.defineProperty(Navigator.prototype, 'webdriver', {
      get: () => false,
      configurable: true,
    });
  } catch (_) {}

  try {
    const cleanBrands = [
      { brand: 'Chromium', version: ${JSON.stringify(chromeMajor)} },
      { brand: 'Google Chrome', version: ${JSON.stringify(chromeMajor)} },
      { brand: 'Not:A-Brand', version: '24' },
    ];
    const cleanFullBrands = [
      { brand: 'Chromium', version: ${JSON.stringify(chromeFull)} },
      { brand: 'Google Chrome', version: ${JSON.stringify(chromeFull)} },
      { brand: 'Not:A-Brand', version: '24.0.0.0' },
    ];
    const plat = ${JSON.stringify(platformName)};
    const origUAData = navigator.userAgentData;
    const patchedUAData = {
      brands: cleanBrands,
      mobile: false,
      platform: plat,
      getHighEntropyValues: async (hints) => {
        let base = {};
        if (origUAData && typeof origUAData.getHighEntropyValues === 'function') {
          try {
            base = await origUAData.getHighEntropyValues(hints);
          } catch (_) {}
        }
        return Object.assign({}, base, {
          brands: cleanBrands,
          fullVersionList: cleanFullBrands,
          mobile: false,
          platform: plat,
          uaFullVersion: ${JSON.stringify(chromeFull)},
        });
      },
      toJSON: () => ({
        brands: cleanBrands,
        mobile: false,
        platform: plat,
      }),
    };
    Object.defineProperty(Navigator.prototype, 'userAgentData', {
      get: () => patchedUAData,
      configurable: true,
    });
  } catch (_) {}

  try {
    if (!window.chrome) {
      Object.defineProperty(window, 'chrome', {
        value: { runtime: {} },
        writable: true,
        configurable: true,
      });
    }
  } catch (_) {}

  try {
    if (typeof window.Notification === 'function' && !window.__VELLUM_NOTIFY_HOOKED__) {
      window.__VELLUM_NOTIFY_HOOKED__ = true;
      const OrigNotification = window.Notification;
      const WrappedNotification = function(title, options) {
        if (OrigNotification.permission === 'granted') {
          try { console.log('__VELLUM_PLAY_NOTIFY_SOUND__'); } catch (_) {}
        }
        return new OrigNotification(title, options);
      };
      WrappedNotification.prototype = OrigNotification.prototype;
      Object.defineProperty(WrappedNotification, 'permission', {
        get: () => OrigNotification.permission,
        configurable: true,
      });
      WrappedNotification.requestPermission = OrigNotification.requestPermission.bind(OrigNotification);
      if ('maxActions' in OrigNotification) {
        Object.defineProperty(WrappedNotification, 'maxActions', {
          get: () => OrigNotification.maxActions,
          configurable: true,
        });
      }
      window.Notification = WrappedNotification;
    }
  } catch (_) {}
})();
`;

try {
  webFrame.executeJavaScript(stealthPatch, true).catch(() => {});
} catch {
  // Ignore if webFrame is unavailable
}
