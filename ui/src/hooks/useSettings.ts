import { useCallback, useEffect, useState } from 'react';
import { getLogoForTheme } from '../components/MagpieLogo';
import { magpieIpc } from '../ipc/magpieBridge';
import type { MagpieSettings } from '../types/browser';

const STORAGE_KEY = 'magpie.settings.v1';

export const DEFAULT_SETTINGS: MagpieSettings = {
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

function loadSettings(): MagpieSettings {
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
  const [settings, setSettings] = useState<MagpieSettings>(loadSettings);

  useEffect(() => {
    const handleStorage = (e: StorageEvent) => {
      if (e.key !== STORAGE_KEY || !e.newValue) return;
      try {
        const parsed = JSON.parse(e.newValue);
        if (parsed && typeof parsed === 'object') {
          setSettings({ ...DEFAULT_SETTINGS, ...parsed });
        }
      } catch {
        // Ignore malformed storage events
      }
    };
    window.addEventListener('storage', handleStorage);
    return () => window.removeEventListener('storage', handleStorage);
  }, []);

  useEffect(() => {
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
    } catch {
      // Ignore storage quota errors
    }

    if (typeof document !== 'undefined') {
      document.documentElement.dataset.theme = settings.theme;
      const faviconEl = document.querySelector<HTMLLinkElement>('link[rel="icon"]');
      if (faviconEl) {
        faviconEl.href = getLogoForTheme(settings.theme);
      }
    }

    magpieIpc.send({
      domain: 'settings',
      payload: {
        action: 'apply',
        theme: settings.theme,
        httpsOnly: settings.httpsOnly,
        webrtcProtection: settings.webrtcProtection,
        blockThirdPartyCookies: settings.blockThirdPartyCookies,
      },
    });
  }, [settings]);

  const updateSettings = useCallback((patch: Partial<MagpieSettings>) => {
    setSettings((prev) => ({ ...prev, ...patch }));
  }, []);

  return {
    settings,
    updateSettings,
  };
}
