import React, { createContext, useCallback, useContext, useEffect, useMemo, useState } from 'react';
import { weaselIpc } from '../ipc/weaselBridge';
import {
  getTranslation,
  isSupportedLanguage,
  resolveSystemLanguage,
  type LanguageCode,
  type LanguagePreference,
  type TranslationKey,
} from './translations';

const LANG_STORAGE_KEY = 'weasel.lang';
const LEGACY_LANG_STORAGE_KEY = 'weasel-lang';

interface LanguageContextValue {
  /** Effective resolved language code (one of the 24 languages) */
  lang: LanguageCode;
  /** Stored user preference: 'auto' or an explicit language code */
  preference: LanguagePreference;
  /** Whether current language is right-to-left (Arabic) */
  isRtl: boolean;
  /** Change language live and persist to localStorage */
  setLanguage: (pref: LanguagePreference) => void;
  /** Translate a typed key */
  t: (key: TranslationKey) => string;
}

const LanguageContext = createContext<LanguageContextValue | null>(null);

function parseStoredPreference(raw: string | null): LanguagePreference {
  if (!raw || raw === 'auto') return 'auto';
  if (isSupportedLanguage(raw)) return raw;
  return 'auto';
}

function loadStoredPreference(): LanguagePreference {
  if (typeof window === 'undefined') return 'auto';
  try {
    const stored = window.localStorage.getItem(LANG_STORAGE_KEY);
    if (stored !== null) {
      return parseStoredPreference(stored);
    }
    const legacy = window.localStorage.getItem(LEGACY_LANG_STORAGE_KEY);
    if (legacy !== null) {
      const migrated = parseStoredPreference(legacy);
      window.localStorage.setItem(LANG_STORAGE_KEY, migrated);
      window.localStorage.removeItem(LEGACY_LANG_STORAGE_KEY);
      return migrated;
    }
  } catch {
    // Ignore storage errors
  }
  return 'auto';
}

export const LanguageProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [preference, setPreference] = useState<LanguagePreference>(loadStoredPreference);
  const [systemLang] = useState<LanguageCode>(() =>
    resolveSystemLanguage(weaselIpc.getSystemLocale())
  );

  const lang: LanguageCode = preference === 'auto' ? systemLang : preference;
  const isRtl = lang === 'ar';

  useEffect(() => {
    if (typeof document !== 'undefined') {
      document.documentElement.lang = lang;
      document.documentElement.dir = isRtl ? 'rtl' : 'ltr';
    }
  }, [lang, isRtl]);

  // Keep floating popovers, secondary windows, and incognito windows in sync live
  // when the CEF UI-state bridge dispatches a `storage` event for `weasel.lang`.
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const handleStorage = (event: StorageEvent) => {
      if (event.key !== null && event.key !== LANG_STORAGE_KEY) return;
      const nextPref = parseStoredPreference(
        event.key === null ? window.localStorage.getItem(LANG_STORAGE_KEY) : event.newValue
      );
      setPreference(nextPref);
    };
    window.addEventListener('storage', handleStorage);
    return () => window.removeEventListener('storage', handleStorage);
  }, []);

  const setLanguage = useCallback((nextPref: LanguagePreference) => {
    setPreference(nextPref);
    try {
      window.localStorage.setItem(LANG_STORAGE_KEY, nextPref);
    } catch {
      // Ignore storage errors
    }
  }, []);

  const t = useCallback((key: TranslationKey) => getTranslation(lang, key), [lang]);

  const value = useMemo<LanguageContextValue>(
    () => ({ lang, preference, isRtl, setLanguage, t }),
    [lang, preference, isRtl, setLanguage, t]
  );

  return <LanguageContext.Provider value={value}>{children}</LanguageContext.Provider>;
};

export function useTranslation(): LanguageContextValue {
  const ctx = useContext(LanguageContext);
  if (!ctx) {
    throw new Error('useTranslation must be used within a LanguageProvider');
  }
  return ctx;
}
