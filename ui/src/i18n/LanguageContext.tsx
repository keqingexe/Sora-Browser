import React, { createContext, useCallback, useContext, useEffect, useMemo, useState } from 'react';
import { vesperIpc } from '../ipc/vesperBridge';
import {
  getTranslation,
  isSupportedLanguage,
  resolveSystemLanguage,
  type LanguageCode,
  type LanguagePreference,
  type TranslationKey,
} from './translations';

const LANG_STORAGE_KEY = 'vellum-lang';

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

function loadStoredPreference(): LanguagePreference {
  if (typeof window === 'undefined') return 'auto';
  try {
    const stored = window.localStorage.getItem(LANG_STORAGE_KEY);
    if (!stored || stored === 'auto') return 'auto';
    if (isSupportedLanguage(stored)) return stored;
  } catch {
    // Ignore storage errors
  }
  return 'auto';
}

export const LanguageProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [preference, setPreference] = useState<LanguagePreference>(loadStoredPreference);
  const [systemLang] = useState<LanguageCode>(() =>
    resolveSystemLanguage(vesperIpc.getSystemLocale())
  );

  const lang: LanguageCode = preference === 'auto' ? systemLang : preference;
  const isRtl = lang === 'ar';

  useEffect(() => {
    if (typeof document !== 'undefined') {
      document.documentElement.lang = lang;
      document.documentElement.dir = isRtl ? 'rtl' : 'ltr';
    }
  }, [lang, isRtl]);

  const setLanguage = useCallback((nextPref: LanguagePreference) => {
    setPreference(nextPref);
    try {
      if (nextPref === 'auto') {
        window.localStorage.removeItem(LANG_STORAGE_KEY);
      } else {
        window.localStorage.setItem(LANG_STORAGE_KEY, nextPref);
      }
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
