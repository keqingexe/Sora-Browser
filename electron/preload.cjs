'use strict';

const { contextBridge, ipcRenderer } = require('electron');

/**
 * Exposes `window.__VESPER_IPC__` so the untouched React UI (`ui/dist` or dev server)
 * talks directly to Electron's main process without modifying a single UI component.
 */
contextBridge.exposeInMainWorld('__VESPER_IPC__', {
  postMessage: (payload) => {
    if (typeof payload === 'string') {
      ipcRenderer.send('vesper-ipc', payload);
    } else {
      ipcRenderer.send('vesper-ipc', JSON.stringify(payload));
    }
  },
  onUiEvent: (listener) => {
    if (typeof listener !== 'function') return () => {};
    const wrapped = (_event, data) => listener(data);
    ipcRenderer.on('vellum-ui-event', wrapped);
    return () => ipcRenderer.removeListener('vellum-ui-event', wrapped);
  },
  onDownloadsUpdated: (listener) => {
    if (typeof listener !== 'function') return () => {};
    const wrapped = (_event, list) => listener(list);
    ipcRenderer.on('downloads-updated', wrapped);
    return () => ipcRenderer.removeListener('downloads-updated', wrapped);
  },
  onHistoryVisit: (listener) => {
    if (typeof listener !== 'function') return () => {};
    const wrapped = (_event, record) => listener(record);
    ipcRenderer.on('history-visit', wrapped);
    return () => ipcRenderer.removeListener('history-visit', wrapped);
  },
  onWebStoreDetected: (listener) => {
    if (typeof listener !== 'function') return () => {};
    const wrapped = (_event, info) => listener(info);
    ipcRenderer.on('webstore-extension-detected', wrapped);
    return () => ipcRenderer.removeListener('webstore-extension-detected', wrapped);
  },
  installCrxExtension: (input) => ipcRenderer.invoke('install-crx-extension', input),
  removeCrxExtension: (extensionId) => ipcRenderer.invoke('remove-crx-extension', extensionId),
  getSystemLocale: () => ipcRenderer.sendSync('get-system-locale-sync'),
  showItemInFolder: (filePath) => {
    if (typeof filePath === 'string' && filePath.length > 0) {
      ipcRenderer.send('show-item-in-folder', filePath);
    }
  },
});
