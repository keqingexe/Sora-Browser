import { useCallback, useEffect, useState } from 'react';
import { soraIpc } from '../ipc/soraBridge';
import type { SoraSettings } from '../types/browser';

const STORAGE_KEY = 'sora.settings.v1';

export const DEFAULT_SETTINGS: SoraSettings = {
  theme: 'midnight-coral',
  newTabBackground: null,
  compactSidebar: false,
  floatingFramePadding: true,
  searchEngine: 'duckduckgo',
  showQuickAccess: true,
  httpsOnly: true,
  webrtcProtection: true,
  blockThirdPartyCookies: true,
  memorySaverEnabled: true,
  memorySaverMinutes: '15',
};

function loadSettings(): SoraSettings {
  if (typeof window === 'undefined') return DEFAULT_SETTINGS;
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_SETTINGS;
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== 'object') return DEFAULT_SETTINGS;
    return { ...DEFAULT_SETTINGS, ...parsed };
  } catch {
    return DEFAULT_SETTINGS;
  }
}

export function useSettings() {
  const [settings, setSettings] = useState<SoraSettings>(loadSettings);

  useEffect(() => {
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
    } catch {
      // Ignore storage quota errors
    }

    if (typeof document !== 'undefined') {
      document.documentElement.dataset.theme = settings.theme;
    }

    soraIpc.send({
      domain: 'settings',
      payload: {
        action: 'apply',
        httpsOnly: settings.httpsOnly,
        webrtcProtection: settings.webrtcProtection,
        blockThirdPartyCookies: settings.blockThirdPartyCookies,
      },
    });
  }, [settings]);

  const updateSettings = useCallback((patch: Partial<SoraSettings>) => {
    setSettings((prev) => ({ ...prev, ...patch }));
  }, []);

  return {
    settings,
    updateSettings,
  };
}
