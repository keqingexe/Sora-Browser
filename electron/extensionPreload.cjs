'use strict';

/**
 * Vellum Browser Chrome Extension API Compatibility Layer
 *
 * Runs ONLY inside `chrome-extension://` pages (popups, options, extension views).
 * Bridges missing Chrome Extension APIs to real Electron capabilities:
 * - `chrome.proxy` -> Electron `session.defaultSession.setProxy(...)`
 * - `chrome.privacy` -> WebRTC & privacy policies
 * - `chrome.notifications` -> Native OS notifications
 * - `chrome.browsingData` -> Electron `clearCache` / `clearStorageData`
 * - `chrome.management`, `chrome.permissions`, `chrome.alarms`, `chrome.commands`,
 *   `chrome.contextMenus`, `chrome.idle`, `chrome.action` / `browserAction`,
 *   `chrome.identity`, `chrome.topSites`, `chrome.sessions`, `chrome.fontSettings`
 */

(function initVellumExtensionCompat() {
  if (typeof window === 'undefined' || window.location?.protocol !== 'chrome-extension:') {
    return;
  }

  let ipcRenderer = null;
  try {
    ({ ipcRenderer } = require('electron'));
  } catch {
    return;
  }

  function invokeHost(action, payload = {}) {
    return ipcRenderer.invoke('vellum-ext-api', { action, payload });
  }

  function createEvent() {
    const listeners = new Set();
    return {
      addListener(fn) {
        if (typeof fn === 'function') listeners.add(fn);
      },
      removeListener(fn) {
        listeners.delete(fn);
      },
      hasListener(fn) {
        return listeners.has(fn);
      },
      hasListeners() {
        return listeners.size > 0;
      },
      _emit(...args) {
        for (const fn of Array.from(listeners)) {
          try {
            fn(...args);
          } catch {
            // Ignore listener errors
          }
        }
      },
    };
  }

  function withCallback(promise, callback) {
    if (typeof callback === 'function') {
      promise
        .then((res) => callback(res))
        .catch(() => callback(undefined));
      return undefined;
    }
    return promise;
  }

  function createSetting(settingKey, defaultValue, onSet) {
    let currentValue = defaultValue;
    const onChange = createEvent();
    return {
      get(_details, callback) {
        const cb = typeof _details === 'function' ? _details : callback;
        const p = Promise.resolve({
          value: currentValue,
          levelOfControl: 'controllable_by_this_extension',
        });
        return withCallback(p, cb);
      },
      set(details, callback) {
        const cb = typeof details === 'function' ? details : callback;
        if (details && 'value' in details) {
          currentValue = details.value;
        }
        const p = Promise.resolve(onSet ? onSet(currentValue, details) : undefined).then(() => {
          onChange._emit({
            value: currentValue,
            levelOfControl: 'controlled_by_this_extension',
          });
        });
        return withCallback(p, cb);
      },
      clear(_details, callback) {
        const cb = typeof _details === 'function' ? _details : callback;
        currentValue = defaultValue;
        const p = Promise.resolve(onSet ? onSet(defaultValue, { clear: true }) : undefined).then(
          () => {
            onChange._emit({
              value: currentValue,
              levelOfControl: 'controllable_by_this_extension',
            });
          }
        );
        return withCallback(p, cb);
      },
      onChange,
    };
  }

  const chromeObj = (window.chrome = window.chrome || {});

  // 1. chrome.proxy (Real Electron session.setProxy bridge for VPN & Proxy extensions)
  if (!chromeObj.proxy) {
    const proxyOnChange = createEvent();
    chromeObj.proxy = {
      settings: {
        get(_details, callback) {
          const cb = typeof _details === 'function' ? _details : callback;
          return withCallback(invokeHost('proxy.get'), cb);
        },
        set(details, callback) {
          const cb = typeof details === 'function' ? details : callback;
          const p = invokeHost('proxy.set', details || {}).then((res) => {
            proxyOnChange._emit(res);
            return res;
          });
          return withCallback(p, cb);
        },
        clear(_details, callback) {
          const cb = typeof _details === 'function' ? _details : callback;
          const p = invokeHost('proxy.clear').then((res) => {
            proxyOnChange._emit(res);
            return res;
          });
          return withCallback(p, cb);
        },
        onChange: proxyOnChange,
      },
      onProxyError: createEvent(),
    };
  }

  // 2. chrome.privacy (WebRTC & Privacy settings)
  if (!chromeObj.privacy) {
    chromeObj.privacy = {
      network: {
        webRTCIPHandlingPolicy: createSetting(
          'webRTCIPHandlingPolicy',
          'default_public_interface_only',
          (val) => invokeHost('privacy.setWebRTC', { policy: val })
        ),
        networkPredictionEnabled: createSetting('networkPredictionEnabled', false),
      },
      services: {
        alternateErrorPagesEnabled: createSetting('alternateErrorPagesEnabled', false),
        autofillEnabled: createSetting('autofillEnabled', true),
        autofillAddressEnabled: createSetting('autofillAddressEnabled', true),
        autofillCreditCardEnabled: createSetting('autofillCreditCardEnabled', false),
        passwordSavingEnabled: createSetting('passwordSavingEnabled', false),
        safeBrowsingEnabled: createSetting('safeBrowsingEnabled', true),
        searchSuggestEnabled: createSetting('searchSuggestEnabled', true),
        spellingServiceEnabled: createSetting('spellingServiceEnabled', false),
        translationServiceEnabled: createSetting('translationServiceEnabled', true),
      },
      websites: {
        thirdPartyCookiesAllowed: createSetting('thirdPartyCookiesAllowed', false),
        hyperlinkAuditingEnabled: createSetting('hyperlinkAuditingEnabled', false),
        referrersEnabled: createSetting('referrersEnabled', true),
        doNotTrackEnabled: createSetting('doNotTrackEnabled', true),
        protectedContentEnabled: createSetting('protectedContentEnabled', true),
      },
    };
  }

  // 3. chrome.notifications (Native OS Notification bridge)
  if (!chromeObj.notifications) {
    const activeNotifications = new Set();
    chromeObj.notifications = {
      create(notificationId, options, callback) {
        let id = notificationId;
        let opts = options;
        let cb = callback;
        if (typeof notificationId === 'object') {
          opts = notificationId;
          cb = options;
          id = `vellum-notif-${Date.now()}`;
        }
        id = id || `vellum-notif-${Date.now()}`;
        activeNotifications.add(id);
        const p = invokeHost('notifications.create', {
          id,
          title: opts?.title || 'Vellum',
          message: opts?.message || '',
        }).then(() => id);
        return withCallback(p, cb);
      },
      update(notificationId, options, callback) {
        return withCallback(
          invokeHost('notifications.create', {
            id: notificationId,
            title: options?.title || 'Vellum',
            message: options?.message || '',
          }).then(() => true),
          callback
        );
      },
      clear(notificationId, callback) {
        activeNotifications.delete(notificationId);
        return withCallback(Promise.resolve(true), callback);
      },
      getAll(callback) {
        const obj = {};
        for (const id of activeNotifications) obj[id] = true;
        return withCallback(Promise.resolve(obj), callback);
      },
      onClicked: createEvent(),
      onClosed: createEvent(),
      onButtonClicked: createEvent(),
    };
  }

  // 4. chrome.permissions
  if (!chromeObj.permissions) {
    chromeObj.permissions = {
      contains(_perms, callback) {
        return withCallback(Promise.resolve(true), callback);
      },
      getAll(callback) {
        return withCallback(Promise.resolve({ permissions: [], origins: ['<all_urls>'] }), callback);
      },
      request(_perms, callback) {
        return withCallback(Promise.resolve(true), callback);
      },
      remove(_perms, callback) {
        return withCallback(Promise.resolve(true), callback);
      },
      onAdded: createEvent(),
      onRemoved: createEvent(),
    };
  }

  // 5. chrome.browsingData
  if (!chromeObj.browsingData) {
    const clearFn = (_opts, callback) => {
      const cb = typeof _opts === 'function' ? _opts : callback;
      return withCallback(invokeHost('browsingData.clear'), cb);
    };
    chromeObj.browsingData = {
      remove(_opts, _dataToRemove, callback) {
        return withCallback(invokeHost('browsingData.clear'), callback);
      },
      removeCache: clearFn,
      removeCookies: clearFn,
      removeHistory: clearFn,
      removeLocalStorage: clearFn,
      settings(callback) {
        return withCallback(
          Promise.resolve({ options: {}, dataToRemove: {}, dataRemovalPermitted: {} }),
          callback
        );
      },
    };
  }

  // 6. chrome.management
  if (!chromeObj.management) {
    chromeObj.management = {
      getAll(callback) {
        return withCallback(invokeHost('management.getAll'), callback);
      },
      get(id, callback) {
        return withCallback(
          invokeHost('management.getAll').then((list) =>
            (list || []).find((e) => e.id === id) || null
          ),
          callback
        );
      },
      getSelf(callback) {
        const selfId = window.location.hostname;
        return withCallback(
          invokeHost('management.getAll').then(
            (list) =>
              (list || []).find((e) => e.id === selfId) || {
                id: selfId,
                name: 'Extension',
                version: '1.0.0',
                enabled: true,
                type: 'extension',
              }
          ),
          callback
        );
      },
      setEnabled(_id, _enabled, callback) {
        return withCallback(Promise.resolve(), callback);
      },
      onInstalled: createEvent(),
      onUninstalled: createEvent(),
      onEnabled: createEvent(),
      onDisabled: createEvent(),
    };
  }

  // 7. chrome.action & chrome.browserAction shims
  const makeActionApi = () => {
    let badgeText = '';
    let badgeColor = '#FF5E5B';
    return {
      setBadgeText(details, cb) {
        badgeText = details?.text || '';
        return withCallback(Promise.resolve(), cb);
      },
      getBadgeText(_details, cb) {
        return withCallback(Promise.resolve(badgeText), cb);
      },
      setBadgeBackgroundColor(details, cb) {
        badgeColor = details?.color || badgeColor;
        return withCallback(Promise.resolve(), cb);
      },
      getBadgeBackgroundColor(_details, cb) {
        return withCallback(Promise.resolve(badgeColor), cb);
      },
      setIcon(_details, cb) {
        return withCallback(Promise.resolve(), cb);
      },
      setTitle(_details, cb) {
        return withCallback(Promise.resolve(), cb);
      },
      setPopup(_details, cb) {
        return withCallback(Promise.resolve(), cb);
      },
      enable(_tabId, cb) {
        return withCallback(Promise.resolve(), cb);
      },
      disable(_tabId, cb) {
        return withCallback(Promise.resolve(), cb);
      },
      onClicked: createEvent(),
    };
  };
  if (!chromeObj.action) chromeObj.action = makeActionApi();
  if (!chromeObj.browserAction) chromeObj.browserAction = chromeObj.action;

  // 8. chrome.alarms
  if (!chromeObj.alarms) {
    const alarmMap = new Map();
    const onAlarm = createEvent();
    chromeObj.alarms = {
      create(name, info) {
        const alarmName = typeof name === 'string' ? name : '';
        const alarmInfo = typeof name === 'object' ? name : info || {};
        const delayMs = Math.max(
          1000,
          (alarmInfo.delayInMinutes || alarmInfo.periodInMinutes || 1) * 60_000
        );
        const timer = setTimeout(() => {
          onAlarm._emit({ name: alarmName, scheduledTime: Date.now() });
        }, Math.min(delayMs, 2_147_483_647));
        alarmMap.set(alarmName, { name: alarmName, scheduledTime: Date.now() + delayMs, timer });
      },
      get(name, cb) {
        const a = alarmMap.get(name);
        return withCallback(
          Promise.resolve(a ? { name: a.name, scheduledTime: a.scheduledTime } : undefined),
          cb
        );
      },
      getAll(cb) {
        const list = Array.from(alarmMap.values()).map((a) => ({
          name: a.name,
          scheduledTime: a.scheduledTime,
        }));
        return withCallback(Promise.resolve(list), cb);
      },
      clear(name, cb) {
        const a = alarmMap.get(name);
        if (a) clearTimeout(a.timer);
        const existed = alarmMap.delete(name);
        return withCallback(Promise.resolve(existed), cb);
      },
      clearAll(cb) {
        for (const a of alarmMap.values()) clearTimeout(a.timer);
        alarmMap.clear();
        return withCallback(Promise.resolve(true), cb);
      },
      onAlarm,
    };
  }

  // 9. chrome.commands, chrome.contextMenus, chrome.idle, chrome.identity, chrome.topSites, chrome.sessions, chrome.fontSettings
  if (!chromeObj.commands) {
    chromeObj.commands = {
      getAll(cb) {
        return withCallback(Promise.resolve([]), cb);
      },
      onCommand: createEvent(),
    };
  }

  if (!chromeObj.contextMenus) {
    chromeObj.contextMenus = {
      create(props, cb) {
        const id = props?.id || `cm-${Date.now()}`;
        if (typeof cb === 'function') setTimeout(cb, 0);
        return id;
      },
      update(_id, _props, cb) {
        return withCallback(Promise.resolve(), cb);
      },
      remove(_id, cb) {
        return withCallback(Promise.resolve(), cb);
      },
      removeAll(cb) {
        return withCallback(Promise.resolve(), cb);
      },
      onClicked: createEvent(),
    };
  }

  if (!chromeObj.idle) {
    chromeObj.idle = {
      queryState(_interval, cb) {
        return withCallback(Promise.resolve('active'), cb);
      },
      setDetectionInterval() {},
      onStateChanged: createEvent(),
    };
  }

  if (!chromeObj.identity) {
    chromeObj.identity = {
      getProfileUserInfo(_opts, cb) {
        const callback = typeof _opts === 'function' ? _opts : cb;
        return withCallback(Promise.resolve({ email: '', id: '' }), callback);
      },
      getRedirectURL(path = '') {
        return `https://${window.location.hostname}.chromiumapp.org/${path}`;
      },
    };
  }

  if (!chromeObj.topSites) {
    chromeObj.topSites = {
      get(cb) {
        return withCallback(Promise.resolve([]), cb);
      },
    };
  }

  if (!chromeObj.sessions) {
    chromeObj.sessions = {
      getRecentlyClosed(_filter, cb) {
        const callback = typeof _filter === 'function' ? _filter : cb;
        return withCallback(Promise.resolve([]), callback);
      },
      onChanged: createEvent(),
    };
  }

  if (!chromeObj.fontSettings) {
    chromeObj.fontSettings = {
      getFontList(cb) {
        return withCallback(Promise.resolve([]), cb);
      },
    };
  }

  if (!chromeObj.declarativeNetRequest) {
    chromeObj.declarativeNetRequest = {
      updateDynamicRules(_opts, cb) {
        return withCallback(Promise.resolve(), cb);
      },
      getDynamicRules(cb) {
        return withCallback(Promise.resolve([]), cb);
      },
      updateEnabledRulesets(_opts, cb) {
        return withCallback(Promise.resolve(), cb);
      },
      getEnabledRulesets(cb) {
        return withCallback(Promise.resolve([]), cb);
      },
    };
  }
})();
