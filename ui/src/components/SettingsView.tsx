import React, { useEffect, useMemo, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import {
  Bell,
  Check,
  ChevronDown,
  Copy,
  Cpu,
  Download,
  ExternalLink,
  FolderOpen,
  Github,
  Globe,
  Image as ImageIcon,
  Info,
  Instagram,
  Loader2,
  Lock,
  Mail,
  Palette,
  Plus,
  Search,
  Shield,
  Trash2,
  Upload,
  Volume2,
  X,
} from 'lucide-react';
import { useTranslation } from '../i18n/LanguageContext';
import developerAvatar from '../assets/developer-avatar.jpg';
import { SUPPORTED_LANGUAGES, type LanguagePreference } from '../i18n/translations';
import {
  weaselIpc,
  type NotificationPermissionEntry,
  type UpdateProgressInfo,
  type UpdateStatusInfo,
} from '../ipc/weaselBridge';
import type {
  CertificateSummary,
  SearchEngineId,
  SleepTimeoutOption,
  ThemeId,
  WeaselSettings,
} from '../types/browser';

interface SettingsViewProps {
  settings: WeaselSettings;
  isDefaultBrowser: boolean;
  certificates: CertificateSummary | null;
  notificationPermissions: NotificationPermissionEntry[];
  browsingDataClearedAt: number | null;
  cookieImportResult: {
    imported: number;
    skipped: number;
    error?: string;
    timestamp: number;
  } | null;
  onUpdateSettings: (patch: Partial<WeaselSettings>) => void;
  onSetDefaultBrowser: () => void;
  onImportCookies: () => void;
  onRequestNotificationPermissions: () => void;
  onSetNotificationPermission: (origin: string, permission: 'granted' | 'denied') => void;
  onRemoveNotificationPermission: (origin: string) => void;
  onTestNotification: () => void;
  onRequestCertificates: () => void;
  onClearBrowsingData: () => void;
  onOpenUserDataFolder: () => void;
  onOpenAbout: () => void;
  onOpenDeveloperGithub: () => void;
  onOpenDeveloperInstagram: () => void;
  updateStatus?: UpdateStatusInfo | null;
  updateProgress?: UpdateProgressInfo | null;
  isCheckingUpdates?: boolean;
  backupMessage?: string | null;
  onExportBackup?: (passphrase: string) => void;
  onImportBackup?: (passphrase: string) => void;
  onOpenDevicePicker?: () => void;
  onCheckUpdates?: () => void;
  onInstallUpdate?: () => void;
}

const THEMES: {
  id: ThemeId;
  name: string;
  subtitleKey: 'themeMidnightDesc' | 'themeVioletDesc' | 'themeEmeraldDesc' | 'themeNoirDesc';
  bg: string;
  surface: string;
  accentFrom: string;
  accentTo: string;
}[] = [
  {
    id: 'midnight-coral',
    name: 'Midnight Ember & Electric Coral',
    subtitleKey: 'themeMidnightDesc',
    bg: '#0B0C10',
    surface: '#131620',
    accentFrom: '#FF5E5B',
    accentTo: '#FF9966',
  },
  {
    id: 'cyber-violet',
    name: 'Cyber Violet & Amethyst',
    subtitleKey: 'themeVioletDesc',
    bg: '#090712',
    surface: '#130F24',
    accentFrom: '#8B5CF6',
    accentTo: '#EC4899',
  },
  {
    id: 'emerald-gold',
    name: 'Emerald & Liquid Gold',
    subtitleKey: 'themeEmeraldDesc',
    bg: '#07110E',
    surface: '#0E1E19',
    accentFrom: '#10B981',
    accentTo: '#F59E0B',
  },
  {
    id: 'noir-cream',
    name: 'Noir & Cream',
    subtitleKey: 'themeNoirDesc',
    bg: '#121212',
    surface: '#1B1B1B',
    accentFrom: '#D1CFC0',
    accentTo: '#B8B2A1',
  },
];

const SEARCH_ENGINES: { id: SearchEngineId; label: string }[] = [
  { id: 'duckduckgo', label: 'DuckDuckGo (Gizlilik Odaklı)' },
  { id: 'google', label: 'Google' },
  { id: 'brave', label: 'Brave Search' },
  { id: 'startpage', label: 'Startpage' },
];

const SLEEP_OPTIONS: { value: SleepTimeoutOption; label: string }[] = [
  { value: '5', label: '5 dakika' },
  { value: '15', label: '15 dakika' },
  { value: '30', label: '30 dakika' },
  { value: 'off', label: 'Kapalı' },
];

const ToggleSwitch: React.FC<{
  checked: boolean;
  onChange: (next: boolean) => void;
  ariaLabel: string;
}> = ({ checked, onChange, ariaLabel }) => (
  <button
    type="button"
    role="switch"
    aria-checked={checked}
    aria-label={ariaLabel}
    onClick={() => onChange(!checked)}
    style={
      checked
        ? { background: 'linear-gradient(90deg, var(--v-accent-from), var(--v-accent-to))' }
        : undefined
    }
    className={`relative h-5 w-9 shrink-0 rounded-full transition-colors ${
      checked ? '' : 'bg-white/15'
    }`}
  >
    <span
      className={`absolute top-0.5 h-4 w-4 rounded-full bg-white shadow transition-transform ${
        checked ? 'left-[18px]' : 'left-0.5'
      }`}
    />
  </button>
);

const CustomDropdown: React.FC<{
  value: string;
  options: { value: string; label: string }[];
  onChange: (value: string) => void;
  disabled?: boolean;
  minWidthClass?: string;
}> = ({ value, options, onChange, disabled = false, minWidthClass = 'min-w-[200px]' }) => {
  const [open, setOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const handleOutside = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false);
    };
    document.addEventListener('mousedown', handleOutside);
    document.addEventListener('keydown', handleKey);
    return () => {
      document.removeEventListener('mousedown', handleOutside);
      document.removeEventListener('keydown', handleKey);
    };
  }, [open]);

  const selectedLabel = options.find((o) => o.value === value)?.label ?? value;

  return (
    <div ref={containerRef} className={`relative ${minWidthClass}`}>
      <button
        type="button"
        disabled={disabled}
        onClick={() => setOpen((v) => !v)}
        className={`flex w-full items-center justify-between gap-2 rounded-xl border px-3 py-2 text-xs font-medium text-[var(--v-text)] transition-colors disabled:opacity-40 ${
          open
            ? 'border-[var(--v-accent-solid)] bg-[var(--v-input-bg)]'
            : 'border-white/15 bg-[var(--v-input-bg)] hover:border-white/30'
        }`}
      >
        <span className="truncate">{selectedLabel}</span>
        <ChevronDown
          className={`h-3.5 w-3.5 shrink-0 text-[var(--v-muted)] transition-transform ${
            open ? 'rotate-180' : ''
          }`}
        />
      </button>

      <AnimatePresence>
        {open && !disabled && (
          <motion.div
            initial={{ opacity: 0, y: -4, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -4, scale: 0.98 }}
            transition={{ duration: 0.14 }}
            className="absolute right-0 top-[calc(100%+6px)] z-50 max-h-64 w-full min-w-[210px] overflow-y-auto rounded-xl border border-white/15 bg-[var(--v-surface)] p-1 shadow-2xl"
          >
            {options.map((opt) => {
              const isSelected = opt.value === value;
              return (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() => {
                    onChange(opt.value);
                    setOpen(false);
                  }}
                  className={`flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-xs transition-colors ${
                    isSelected
                      ? 'bg-white/[0.1] font-semibold text-[var(--v-accent-to)]'
                      : 'text-[var(--v-text)] hover:bg-white/[0.06]'
                  }`}
                >
                  <span className="truncate">{opt.label}</span>
                  {isSelected && <Check className="h-3.5 w-3.5 shrink-0 text-[var(--v-accent-to)]" />}
                </button>
              );
            })}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
};

export const SettingsView: React.FC<SettingsViewProps> = ({
  settings,
  isDefaultBrowser,
  certificates,
  notificationPermissions,
  browsingDataClearedAt,
  onUpdateSettings,
  onSetDefaultBrowser,
  onSetNotificationPermission,
  onRemoveNotificationPermission,
  onTestNotification,
  onRequestCertificates,
  onClearBrowsingData,
  onOpenUserDataFolder,
  onOpenAbout,
  onOpenDeveloperGithub,
  onOpenDeveloperInstagram,
  updateStatus = null,
  updateProgress = null,
  isCheckingUpdates = false,
  onOpenDevicePicker,
  onCheckUpdates,
  onInstallUpdate,
}) => {
  const { preference, setLanguage, t } = useTranslation();
  const [certModalOpen, setCertModalOpen] = useState(false);
  const [certSearch, setCertSearch] = useState('');
  const [notifModalOpen, setNotifModalOpen] = useState(false);
  const [newNotifSite, setNewNotifSite] = useState('');
  const [browserImportMsg, setBrowserImportMsg] = useState<string | null>(null);
  const [detectedBrowsers, setDetectedBrowsers] = useState<
    Array<{
      id: string;
      name: string;
      kind: string;
      hasBookmarks: boolean;
      hasHistory: boolean;
      hasCookies: boolean;
      hasPasswords: boolean;
    }>
  >([]);
  const [selectedBrowserId, setSelectedBrowserId] = useState<string>('');
  const [importingBrowser, setImportingBrowser] = useState(false);
  const bookmarkFileRef = useRef<HTMLInputElement | null>(null);
  const passwordCsvFileRef = useRef<HTMLInputElement | null>(null);
  const [avatarFailed, setAvatarFailed] = useState(false);
  const [emailCopied, setEmailCopied] = useState(false);
  const wallpaperInputRef = useRef<HTMLInputElement>(null);

  // Widevine DRM & Password Vault state
  type WidevineStatus = {
    installed: boolean;
    status?: 'linked' | 'local' | 'manual' | 'available' | 'missing' | string;
    source?: string | null;
    version?: string | null;
    targetDir?: string;
    systemAvailable?: boolean;
    systemSource?: string | null;
    systemVersion?: string | null;
    updateAvailable?: boolean;
    isFlatpak?: boolean;
  };
  const [widevineStatus, setWidevineStatus] = useState<WidevineStatus | null>(null);
  const [widevineMessage, setWidevineMessage] = useState<string>('');
  const [widevineSyncing, setWidevineSyncing] = useState(false);
  const [widevineDownloading, setWidevineDownloading] = useState(false);
  const [vaultItems, setVaultItems] = useState<
    Array<{ id: string; origin: string; username: string; password: string }>
  >([]);
  const [vaultOrigin, setVaultOrigin] = useState('');
  const [vaultUser, setVaultUser] = useState('');
  const [vaultPass, setVaultPass] = useState('');
  const [revealedPwId, setRevealedPwId] = useState<string | null>(null);
  const [copiedPwId, setCopiedPwId] = useState<string | null>(null);

  useEffect(() => {
    weaselIpc
      .request<WidevineStatus>({ domain: 'settings', payload: { action: 'checkWidevine' } })
      .then((res) => {
        if (res && typeof res.installed === 'boolean') {
          setWidevineStatus(res);
        }
      });
    weaselIpc
      .request<{
        passwords?: Array<{ id: string; origin: string; username: string; password: string }>;
      }>({ domain: 'password', payload: { action: 'list' } })
      .then((res) => {
        if (res && Array.isArray(res.passwords)) {
          setVaultItems(res.passwords);
        }
      });
    weaselIpc
      .request<{
        browsers?: Array<{
          id: string;
          name: string;
          kind: string;
          hasBookmarks: boolean;
          hasHistory: boolean;
          hasCookies: boolean;
          hasPasswords: boolean;
        }>;
      }>({ domain: 'settings', payload: { action: 'detectBrowsers' } })
      .then((res) => {
        if (res && Array.isArray(res.browsers) && res.browsers.length > 0) {
          setDetectedBrowsers(res.browsers);
          setSelectedBrowserId(res.browsers[0].id);
        }
      });
  }, []);

  const [clearingCookies, setClearingCookies] = useState(false);

  const handleClearCookies = async () => {
    if (clearingCookies) return;
    setClearingCookies(true);
    setBrowserImportMsg(null);
    try {
      await weaselIpc.request({ domain: 'settings', payload: { action: 'clearCookies' } });
      setBrowserImportMsg(`✓ ${t('cookiesClearedMsg')}`);
    } finally {
      setClearingCookies(false);
    }
  };

  const handleOneClickBrowserImport = async () => {
    if (!selectedBrowserId || importingBrowser) return;
    setImportingBrowser(true);
    setBrowserImportMsg(null);
    try {
      const res = await weaselIpc.request<{
        browserName?: string;
        bookmarksImported?: number;
        historyImported?: number;
        cookiesImported?: number;
        passwordsImported?: number;
        bookmarks?: Array<{ title: string; url: string; folder: string }>;
      }>({
        domain: 'settings',
        payload: { action: 'importFromBrowser', browser_id: selectedBrowserId },
      });
      if (res) {
        if (Array.isArray(res.bookmarks) && res.bookmarks.length > 0) {
          window.dispatchEvent(
            new CustomEvent('weasel-bookmarks-imported', { detail: res.bookmarks })
          );
        }
        const pwRes = await weaselIpc.request<{
          passwords?: Array<{ id: string; origin: string; username: string; password: string }>;
        }>({ domain: 'password', payload: { action: 'list' } });
        if (pwRes && Array.isArray(pwRes.passwords)) {
          setVaultItems(pwRes.passwords);
        }
        const parts: string[] = [];
        if (res.bookmarksImported) parts.push(`${res.bookmarksImported} yer imi`);
        if (res.historyImported) parts.push(`${res.historyImported} geçmiş`);
        if (res.cookiesImported) parts.push(`${res.cookiesImported} çerez`);
        if (res.passwordsImported) parts.push(`${res.passwordsImported} şifre`);
        setBrowserImportMsg(
          parts.length > 0
            ? `✓ ${res.browserName || selectedBrowserId}: ${parts.join(' · ')}`
            : t('importEmptyError')
        );
      } else {
        setBrowserImportMsg(t('importEmptyError'));
      }
    } catch {
      setBrowserImportMsg(t('importEmptyError'));
    } finally {
      setImportingBrowser(false);
    }
  };

  const handleInstallWidevine = async () => {
    setWidevineSyncing(true);
    setWidevineMessage('');
    try {
      const res = await weaselIpc.request<WidevineStatus & { ok?: boolean; message?: string }>({
        domain: 'settings',
        payload: { action: 'installWidevine' },
      });
      if (res) {
        if (typeof res.installed === 'boolean') setWidevineStatus(res);
        if (res.message) setWidevineMessage(res.message);
      }
    } finally {
      setWidevineSyncing(false);
    }
  };

  const handleDownloadWidevine = async () => {
    setWidevineDownloading(true);
    setWidevineMessage('');
    try {
      const res = await weaselIpc.request<WidevineStatus & { ok?: boolean; message?: string }>({
        domain: 'settings',
        payload: { action: 'downloadWidevine' },
      });
      if (res) {
        if (typeof res.installed === 'boolean') setWidevineStatus(res);
        if (res.message) setWidevineMessage(res.message);
      }
    } finally {
      setWidevineDownloading(false);
    }
  };

  const handleSavePassword = async () => {
    if (!vaultOrigin.trim() || !vaultUser.trim() || !vaultPass) return;
    const res = await weaselIpc.request<{
      passwords?: Array<{ id: string; origin: string; username: string; password: string }>;
    }>({
      domain: 'password',
      payload: {
        action: 'save',
        origin: vaultOrigin.trim(),
        username: vaultUser.trim(),
        password: vaultPass,
      },
    });
    if (res && Array.isArray(res.passwords)) {
      setVaultItems(res.passwords);
      setVaultOrigin('');
      setVaultUser('');
      setVaultPass('');
    }
  };

  const handleDeletePassword = async (id: string) => {
    const res = await weaselIpc.request<{
      passwords?: Array<{ id: string; origin: string; username: string; password: string }>;
    }>({
      domain: 'password',
      payload: { action: 'delete', id },
    });
    if (res && Array.isArray(res.passwords)) {
      setVaultItems(res.passwords);
    }
  };

  const handleWallpaperSelected = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      const dataUrl = typeof reader.result === 'string' ? reader.result : null;
      if (!dataUrl) return;
      const img = new window.Image();
      img.onload = () => {
        const maxDim = 1920;
        let w = img.width;
        let h = img.height;
        if (w > maxDim || h > maxDim) {
          const ratio = Math.min(maxDim / w, maxDim / h);
          w = Math.round(w * ratio);
          h = Math.round(h * ratio);
        }
        const canvas = document.createElement('canvas');
        canvas.width = w;
        canvas.height = h;
        const ctx = canvas.getContext('2d');
        if (ctx) {
          ctx.drawImage(img, 0, 0, w, h);
          const compressed = canvas.toDataURL('image/jpeg', 0.88);
          onUpdateSettings({ newTabBackground: compressed });
        } else {
          onUpdateSettings({ newTabBackground: dataUrl });
        }
      };
      img.onerror = () => onUpdateSettings({ newTabBackground: dataUrl });
      img.src = dataUrl;
    };
    reader.readAsDataURL(file);
  };

  const filteredCerts = useMemo(() => {
    const list = certificates?.rootCertificates ?? [];
    const q = certSearch.trim().toLowerCase();
    if (!q) return list;
    return list.filter(
      (c) =>
        c.subject.toLowerCase().includes(q) ||
        c.issuer.toLowerCase().includes(q) ||
        c.fingerprint256.toLowerCase().includes(q)
    );
  }, [certificates, certSearch]);

  const handleOpenCertModal = () => {
    onRequestCertificates();
    setCertModalOpen(true);
  };

  return (
    <motion.div
      key="weasel-settings-page"
      initial={{ opacity: 0, y: 6 }}
      animate={{ opacity: 1, y: 0 }}
      className="weasel-radial-bg h-full overflow-y-auto p-6 sm:p-10 text-[var(--v-text)]"
    >
      <div className="mx-auto max-w-3xl space-y-8 pb-12">
        {/* Header */}
        <div className="border-b border-white/10 pb-5">
          <span className="font-mono text-[11px] tracking-[0.16em] text-[var(--v-accent-to)]">
            weasel://settings
          </span>
          <h1 className="mt-1.5 font-serif text-3xl font-medium text-[var(--v-text)]">
            {t('settingsCenterTitle')}
          </h1>
          <p className="mt-1 text-xs text-[var(--v-muted)]">
            {t('settingsCenterSubtitle')}
          </p>
        </div>

        {/* 1. Görünüm & Dil */}
        <section className="space-y-3.5">
          <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-[var(--v-muted)]">
            <Palette className="h-4 w-4 text-[var(--v-accent-to)]" />
            <span>{t('appearanceAndLanguage')}</span>
          </div>

          {/* App Language Selector */}
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
            <div className="flex items-center gap-3">
              <Globe className="h-4 w-4 shrink-0 text-[var(--v-accent-to)]" />
              <div>
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('appLanguage')}
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('appLanguageDesc')}
                </div>
              </div>
            </div>
            <CustomDropdown
              value={preference}
              onChange={(v) => setLanguage(v as LanguagePreference)}
              minWidthClass="min-w-[220px]"
              options={[
                { value: 'auto', label: t('systemDefaultAuto') },
                ...SUPPORTED_LANGUAGES.map((item) => ({
                  value: item.code,
                  label: item.nativeName,
                })),
              ]}
            />
          </div>

          <div className="grid gap-3 sm:grid-cols-2">
            {THEMES.map((tItem) => {
              const isSelected = settings.theme === tItem.id;
              return (
                <button
                  key={tItem.id}
                  type="button"
                  onClick={() => onUpdateSettings({ theme: tItem.id })}
                  style={
                    isSelected
                      ? {
                          borderColor: tItem.accentFrom,
                          boxShadow: `0 0 20px ${tItem.accentFrom}33`,
                        }
                      : undefined
                  }
                  className={`flex items-center justify-between gap-3 rounded-2xl border p-4 text-left transition-all ${
                    isSelected
                      ? 'bg-white/[0.08]'
                      : 'border-white/10 bg-white/[0.04] hover:border-white/25 hover:bg-white/[0.07]'
                  }`}
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <div
                      style={{ backgroundColor: tItem.bg }}
                      className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-white/15"
                    >
                      <span
                        style={{
                          background: `linear-gradient(135deg, ${tItem.accentFrom}, ${tItem.accentTo})`,
                        }}
                        className="h-5 w-5 rounded-full shadow"
                      />
                    </div>
                    <div className="min-w-0">
                      <div className="truncate text-xs font-semibold text-[var(--v-text)]">
                        {tItem.name}
                      </div>
                      <div className="mt-0.5 truncate text-[11px] text-[var(--v-muted)]">
                        {t(tItem.subtitleKey)}
                      </div>
                    </div>
                  </div>
                  {isSelected && (
                    <span
                      style={{
                        background: `linear-gradient(135deg, ${tItem.accentFrom}, ${tItem.accentTo})`,
                      }}
                      className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-white"
                    >
                      <Check className="h-3 w-3" />
                    </span>
                  )}
                </button>
              );
            })}
          </div>

          {/* Custom New Tab Background Wallpaper Picker (right under Themes) */}
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
            <div className="flex items-center gap-3 min-w-0">
              {settings.newTabBackground ? (
                <img
                  src={settings.newTabBackground}
                  alt="Wallpaper"
                  className="h-10 w-16 shrink-0 rounded-lg border border-white/15 object-cover"
                />
              ) : (
                <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-white/15 bg-white/[0.05]">
                  <ImageIcon className="h-4 w-4 text-[var(--v-accent-to)]" />
                </div>
              )}
              <div className="min-w-0">
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('newTabBackgroundTitle')}
                </div>
                <div className="mt-0.5 text-xs text-[var(--v-muted)]">
                  {t('newTabBackgroundDesc')}
                </div>
              </div>
            </div>
            <div className="flex items-center gap-2 shrink-0">
              <input
                ref={wallpaperInputRef}
                type="file"
                accept="image/*"
                onChange={handleWallpaperSelected}
                className="hidden"
              />
              <button
                type="button"
                onClick={() => wallpaperInputRef.current?.click()}
                className="weasel-accent-gradient inline-flex items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-semibold shadow transition-opacity hover:opacity-90"
              >
                <ImageIcon className="h-3.5 w-3.5" />
                {t('chooseWallpaperBtn')}
              </button>
              {settings.newTabBackground && (
                <button
                  type="button"
                  onClick={() => onUpdateSettings({ newTabBackground: null })}
                  className="inline-flex items-center gap-1 rounded-xl border border-[#FF5E5B]/35 bg-[#FF5E5B]/15 px-3 py-2 text-xs font-medium text-[#FF9966] transition-colors hover:bg-[#FF5E5B] hover:text-white"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  {t('remove')}
                </button>
              )}
            </div>
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div>
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('compactSidebar')}
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('compactSidebarDesc')}
                </div>
              </div>
              <ToggleSwitch
                checked={settings.compactSidebar}
                onChange={(v) => onUpdateSettings({ compactSidebar: v })}
                ariaLabel={t('compactSidebar')}
              />
            </div>

            <div className="flex items-center justify-between rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div>
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('floatingFrame')}
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('floatingFrameDesc')}
                </div>
              </div>
              <ToggleSwitch
                checked={settings.floatingFramePadding}
                onChange={(v) => onUpdateSettings({ floatingFramePadding: v })}
                ariaLabel={t('floatingFrame')}
              />
            </div>
          </div>
        </section>

        {/* 2. Arama & Başlangıç */}
        <section className="space-y-3">
          <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-[var(--v-muted)]">
            <Search className="h-4 w-4 text-[var(--v-accent-to)]" />
            <span>{t('searchAndStartup')}</span>
          </div>

          <div className="space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div>
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('defaultBrowserTitle')}
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('defaultBrowserDesc')}
                </div>
              </div>
              {isDefaultBrowser ? (
                <span className="inline-flex items-center gap-1.5 rounded-full border border-[#10B981]/35 bg-[#10B981]/15 px-3 py-1 text-xs font-medium text-[#34D399]">
                  {t('isDefaultBrowserBadge')}
                </span>
              ) : (
                <button
                  type="button"
                  onClick={onSetDefaultBrowser}
                  className="weasel-accent-gradient rounded-xl px-4 py-2 text-xs font-semibold shadow-md transition-opacity hover:opacity-90"
                >
                  {t('makeDefaultBrowser')}
                </button>
              )}
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div>
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('defaultSearchEngine')}
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('defaultSearchEngineDesc')}
                </div>
              </div>
              <CustomDropdown
                value={settings.searchEngine}
                onChange={(v) => onUpdateSettings({ searchEngine: v as SearchEngineId })}
                minWidthClass="min-w-[220px]"
                options={SEARCH_ENGINES.map((engine) => ({
                  value: engine.id,
                  label: engine.id === 'duckduckgo' ? t('duckDuckGoPrivacy') : engine.label,
                }))}
              />
            </div>

            <div className="flex items-center justify-between rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div>
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('showQuickAccess')}
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('showQuickAccessDesc')}
                </div>
              </div>
              <ToggleSwitch
                checked={settings.showQuickAccess}
                onChange={(v) => onUpdateSettings({ showQuickAccess: v })}
                ariaLabel={t('showQuickAccess')}
              />
            </div>
          </div>
        </section>

        {/* 3. Gizlilik, Güvenlik & Sertifikalar */}
        <section className="space-y-3">
          <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-[var(--v-muted)]">
            <Shield className="h-4 w-4 text-[#10B981]" />
            <span>{t('privacySecurityCerts')}</span>
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div>
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('httpsOnly')}
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('httpsOnlyDesc')}
                </div>
              </div>
              <ToggleSwitch
                checked={settings.httpsOnly}
                onChange={(v) => onUpdateSettings({ httpsOnly: v })}
                ariaLabel={t('httpsOnly')}
              />
            </div>

            <div className="flex items-center justify-between rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div>
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('webrtcProtection')}
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('webrtcProtectionDesc')}
                </div>
              </div>
              <ToggleSwitch
                checked={settings.webrtcProtection}
                onChange={(v) => onUpdateSettings({ webrtcProtection: v })}
                ariaLabel={t('webrtcProtection')}
              />
            </div>

            <div className="flex items-center justify-between rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div>
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('blockThirdPartyCookies')}
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('blockThirdPartyCookiesDesc')}
                </div>
              </div>
              <ToggleSwitch
                checked={settings.blockThirdPartyCookies}
                onChange={(v) => onUpdateSettings({ blockThirdPartyCookies: v })}
                ariaLabel={t('blockThirdPartyCookies')}
              />
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div>
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('certManager')}
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('certManagerDesc')}
                </div>
              </div>
              <button
                type="button"
                onClick={handleOpenCertModal}
                className="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/[0.06] px-3.5 py-2 text-xs font-medium text-[var(--v-text)] transition-colors hover:border-[var(--v-accent-solid)] hover:bg-white/[0.1]"
              >
                <Lock className="h-3.5 w-3.5 text-[#10B981]" />
                {t('viewCertificates')}
              </button>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div>
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('clearBrowsingData')}
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('clearBrowsingDataDesc')}
                </div>
              </div>
              <div className="flex items-center gap-2.5">
                {browsingDataClearedAt && (
                  <span className="text-[11px] font-medium text-[#34D399]">
                    {t('cleared')}
                  </span>
                )}
                <button
                  type="button"
                  onClick={onClearBrowsingData}
                  className="inline-flex items-center gap-1.5 rounded-xl border border-[#FF5E5B]/40 bg-[#FF5E5B]/15 px-3.5 py-2 text-xs font-medium text-[#FF9966] transition-colors hover:bg-[#FF5E5B] hover:text-white"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  {t('clearDataBtn')}
                </button>
              </div>
            </div>
          </div>
        </section>

        {/* 4. Performans & Motor */}
        <section className="space-y-3">
          <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-[var(--v-muted)]">
            <Cpu className="h-4 w-4 text-[var(--v-accent-to)]" />
            <span>{t('performanceAndEngine')}</span>
          </div>

          <div className="space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div>
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('memorySaver')}
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('memorySaverDesc')}
                </div>
              </div>
              <div className="flex items-center gap-3">
                <CustomDropdown
                  disabled={!settings.memorySaverEnabled}
                  value={settings.memorySaverMinutes}
                  onChange={(v) =>
                    onUpdateSettings({
                      memorySaverMinutes: v as SleepTimeoutOption,
                    })
                  }
                  minWidthClass="min-w-[120px]"
                  options={SLEEP_OPTIONS.map((opt) => ({
                    value: opt.value,
                    label:
                      opt.value === '5'
                        ? t('minutes5')
                        : opt.value === '15'
                          ? t('minutes15')
                          : opt.value === '30'
                            ? t('minutes30')
                            : t('off'),
                  }))}
                />
                <ToggleSwitch
                  checked={settings.memorySaverEnabled}
                  onChange={(v) => onUpdateSettings({ memorySaverEnabled: v })}
                  ariaLabel={t('memorySaver')}
                />
              </div>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div>
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('userProfileData')}
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('userProfileDataDesc')}
                </div>
              </div>
              <button
                type="button"
                onClick={onOpenUserDataFolder}
                className="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/[0.06] px-3.5 py-2 text-xs font-medium text-[var(--v-text)] transition-colors hover:border-[var(--v-accent-solid)] hover:bg-white/[0.1]"
              >
                <FolderOpen className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
                {t('openUserDataFolder')}
              </button>
            </div>

            {/* Chrome / Firefox / Brave Veri İçe Aktarma & Görev Yöneticisi */}
            <div className="space-y-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <div className="text-sm font-medium text-[var(--v-text)]">
                    {t('browserImportTitle')}
                  </div>
                  <div className="text-xs text-[var(--v-muted)]">
                    {t('browserImportDesc')}
                  </div>
                </div>
                {browserImportMsg && (
                  <span className="text-[11px] font-medium text-[#34D399]">{browserImportMsg}</span>
                )}
              </div>
              <input
                ref={bookmarkFileRef}
                type="file"
                accept=".html,.htm"
                className="hidden"
                onChange={async (e) => {
                  const file = e.target.files?.[0];
                  e.target.value = '';
                  if (!file) return;
                  try {
                    const html = await file.text();
                    const doc = new DOMParser().parseFromString(html, 'text/html');
                    const links = Array.from(doc.querySelectorAll('a[href]'));
                    const items: Array<{ title: string; url: string; folder: string }> = [];
                    for (const a of links) {
                      const href = (a.getAttribute('href') || '').trim();
                      if (href.startsWith('http://') || href.startsWith('https://')) {
                        items.push({
                          title: (a.textContent || href).trim().slice(0, 120),
                          url: href,
                          folder: t('importedFolder'),
                        });
                      }
                    }
                    if (items.length > 0) {
                      window.dispatchEvent(
                        new CustomEvent('weasel-bookmarks-imported', { detail: items })
                      );
                      setBrowserImportMsg(`${items.length} ${t('bookmarksImportedDone')}`);
                    } else {
                      setBrowserImportMsg(t('importEmptyError'));
                    }
                  } catch {
                    setBrowserImportMsg(t('importEmptyError'));
                  }
                }}
              />
              <input
                ref={passwordCsvFileRef}
                type="file"
                accept=".csv"
                className="hidden"
                onChange={async (e) => {
                  const file = e.target.files?.[0];
                  e.target.value = '';
                  if (!file) return;
                  try {
                    const text = await file.text();
                    const lines = text.split(/\r?\n/).filter((l) => l.trim().length > 0);
                    if (lines.length < 2) {
                      setBrowserImportMsg(t('importEmptyError'));
                      return;
                    }
                    const parseCsvLine = (line: string): string[] => {
                      const out: string[] = [];
                      let cur = '';
                      let inQuotes = false;
                      for (let i = 0; i < line.length; i += 1) {
                        const ch = line[i];
                        if (ch === '"') {
                          if (inQuotes && line[i + 1] === '"') {
                            cur += '"';
                            i += 1;
                          } else {
                            inQuotes = !inQuotes;
                          }
                        } else if (ch === ',' && !inQuotes) {
                          out.push(cur);
                          cur = '';
                        } else {
                          cur += ch;
                        }
                      }
                      out.push(cur);
                      return out.map((s) => s.trim());
                    };
                    const header = parseCsvLine(lines[0]).map((h) => h.toLowerCase());
                    const urlIdx = header.findIndex((h) => h === 'url' || h === 'origin' || h === 'hostname');
                    const userIdx = header.findIndex((h) => h === 'username' || h === 'user' || h === 'login');
                    const passIdx = header.findIndex((h) => h === 'password' || h === 'pass');
                    if (urlIdx < 0 || userIdx < 0 || passIdx < 0) {
                      setBrowserImportMsg(t('importEmptyError'));
                      return;
                    }
                    let count = 0;
                    for (let i = 1; i < lines.length; i += 1) {
                      const cols = parseCsvLine(lines[i]);
                      const url = cols[urlIdx] || '';
                      const username = cols[userIdx] || '';
                      const password = cols[passIdx] || '';
                      if (!url || !password) continue;
                      const res = await weaselIpc.request<{
                        passwords?: Array<{ id: string; origin: string; username: string; password: string }>;
                      }>({
                        domain: 'password',
                        payload: { action: 'save', origin: url, username, password },
                      });
                      if (res && Array.isArray(res.passwords)) {
                        setVaultItems(res.passwords);
                      }
                      count += 1;
                    }
                    setBrowserImportMsg(
                      count > 0 ? `${count} ${t('passwordsImportedDone')}` : t('importEmptyError')
                    );
                  } catch {
                    setBrowserImportMsg(t('importEmptyError'));
                  }
                }}
              />
              {/* 1-Click Installed Browser Picker */}
              {detectedBrowsers.length > 0 && (
                <div className="space-y-2.5">
                  <div className="flex flex-wrap items-center gap-1.5">
                    {detectedBrowsers.map((b) => {
                      const active = b.id === selectedBrowserId;
                      return (
                        <button
                          key={b.id}
                          type="button"
                          onClick={() => setSelectedBrowserId(b.id)}
                          className={`inline-flex items-center gap-1.5 rounded-xl border px-3 py-1.5 text-xs font-medium transition-colors ${
                            active
                              ? 'border-[var(--v-accent-solid)] bg-[var(--v-accent-soft)] text-[var(--v-text)]'
                              : 'border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:border-white/25 hover:text-[var(--v-text)]'
                          }`}
                        >
                          <Globe className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
                          <span>{b.name}</span>
                        </button>
                      );
                    })}
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    <button
                      type="button"
                      disabled={importingBrowser || !selectedBrowserId}
                      onClick={handleOneClickBrowserImport}
                      className="weasel-accent-gradient inline-flex items-center gap-1.5 rounded-xl px-4 py-2 text-xs font-semibold shadow-md transition-opacity hover:opacity-90 disabled:opacity-50"
                    >
                      <Upload className="h-3.5 w-3.5" />
                      {importingBrowser ? '...' : t('importBackup')} (Yer İmleri · Geçmiş · Çerezler · Şifreler)
                    </button>
                    <button
                      type="button"
                      disabled={clearingCookies}
                      onClick={handleClearCookies}
                      className="inline-flex items-center gap-1.5 rounded-xl border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-xs font-medium text-rose-300 transition-colors hover:bg-rose-500/20 disabled:opacity-50"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      {clearingCookies ? '...' : t('clearCookiesBtn')}
                    </button>
                    <button
                      type="button"
                      onClick={() => window.dispatchEvent(new CustomEvent('weasel-open-task-manager'))}
                      className="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/[0.06] px-3 py-2 text-xs font-medium text-[var(--v-text)] hover:border-[var(--v-accent-solid)] hover:bg-white/[0.1]"
                    >
                      <Cpu className="h-3.5 w-3.5 text-[#34D399]" />
                      {t('taskManagerTitle')} (Shift+Esc)
                    </button>
                  </div>
                </div>
              )}

              <div className="flex flex-wrap items-center gap-2 pt-1 border-t border-white/[0.06]">
                <button
                  type="button"
                  onClick={() => bookmarkFileRef.current?.click()}
                  className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.03] px-2.5 py-1 text-[11px] font-medium text-[var(--v-muted)] hover:border-[var(--v-accent-solid)] hover:text-[var(--v-text)]"
                >
                  <Upload className="h-3 w-3" />
                  {t('importBookmarksHtml')}
                </button>
                <button
                  type="button"
                  onClick={() => passwordCsvFileRef.current?.click()}
                  className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.03] px-2.5 py-1 text-[11px] font-medium text-[var(--v-muted)] hover:border-[var(--v-accent-solid)] hover:text-[var(--v-text)]"
                >
                  <Lock className="h-3 w-3" />
                  {t('importPasswordsCsv')}
                </button>
                {detectedBrowsers.length === 0 && (
                  <button
                    type="button"
                    onClick={() => window.dispatchEvent(new CustomEvent('weasel-open-task-manager'))}
                    className="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/[0.06] px-3 py-1 text-xs font-medium text-[var(--v-text)] hover:border-[var(--v-accent-solid)] hover:bg-white/[0.1]"
                  >
                    <Cpu className="h-3.5 w-3.5 text-[#34D399]" />
                    {t('taskManagerTitle')} (Shift+Esc)
                  </button>
                )}
              </div>
            </div>

            {/* WebHID / WebUSB / WebBluetooth Cihaz Seçici */}
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div>
                <div className="text-sm font-medium text-[var(--v-text)]">
                  {t('hardwareDevicesTitle')}
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('hardwareDevicesDesc')}
                </div>
              </div>
              <button
                type="button"
                onClick={onOpenDevicePicker}
                className="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/[0.06] px-3.5 py-2 text-xs font-medium text-[var(--v-text)] transition-colors hover:border-[var(--v-accent-solid)] hover:bg-white/[0.1]"
              >
                {t('selectAndConnectDevice')}
              </button>
            </div>

            {/* Widevine DRM (Netflix / Spotify / Disney+) */}
            <div className="space-y-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="min-w-0 flex-1 space-y-1">
                  <div className="flex flex-wrap items-center gap-2 text-sm font-medium text-[var(--v-text)]">
                    <span>DRM / Widevine Durumu</span>
                    {widevineStatus && (
                      <span
                        className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                          widevineStatus.installed
                            ? 'bg-[#10B981]/20 text-[#34D399]'
                            : widevineStatus.status === 'available'
                              ? 'bg-sky-500/20 text-sky-300'
                              : 'bg-amber-500/20 text-amber-300'
                        }`}
                      >
                        {widevineStatus.status === 'linked'
                          ? `Bulundu: ${widevineStatus.source || 'Sistem'} üzerinden bağlı`
                          : widevineStatus.status === 'local'
                            ? `Kurulu: ${widevineStatus.source || 'Yerel'}`
                            : widevineStatus.status === 'manual'
                              ? 'Elle Kuruldu'
                              : widevineStatus.status === 'available'
                                ? `Hazır: ${widevineStatus.systemSource || 'Sistem'}`
                                : 'Eksik'}
                        {widevineStatus.version ? ` · v${widevineStatus.version}` : ''}
                      </span>
                    )}
                    {widevineStatus?.updateAvailable && (
                      <span className="rounded-full bg-amber-500/20 px-2 py-0.5 text-[10px] font-semibold text-amber-300">
                        Güncelleme mevcut
                        {widevineStatus.systemVersion ? ` (v${widevineStatus.systemVersion})` : ''}
                      </span>
                    )}
                  </div>
                  <div className="text-xs text-[var(--v-muted)]">
                    {widevineMessage ||
                      (widevineStatus?.installed
                        ? widevineStatus.status === 'linked'
                          ? `Otomatik olarak ${widevineStatus.source || 'sistem tarayıcısı'} üzerinden bağlandı.`
                          : 'Widevine CDM yerel profil dizininde kullanıma hazır.'
                        : widevineStatus?.status === 'available'
                          ? `Sistemde ${widevineStatus.systemSource || 'bir Chromium tarayıcı'} Widevine modülü bulundu. Eşleştirip etkinleştirebilirsiniz.`
                          : 'Netflix, Spotify ve Disney+ gibi DRM içerikler için sistem tarayıcısından bağlayabilir veya doğrudan Google’dan indirebilirsiniz.')}
                  </div>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    onClick={handleInstallWidevine}
                    disabled={widevineSyncing || widevineDownloading}
                    className="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/[0.06] px-3 py-2 text-xs font-medium text-[var(--v-text)] transition-colors hover:border-[var(--v-accent-solid)] hover:bg-white/[0.1] disabled:opacity-50"
                  >
                    {widevineSyncing && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                    {widevineStatus?.updateAvailable
                      ? 'Sürümü Güncelle'
                      : widevineStatus?.installed
                        ? t('widevineRecheckBtn')
                        : 'Sistemden Bağla'}
                  </button>
                  <button
                    type="button"
                    onClick={handleDownloadWidevine}
                    disabled={widevineDownloading || widevineSyncing}
                    className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--v-accent-solid)]/40 bg-[var(--v-accent-solid)]/15 px-3 py-2 text-xs font-medium text-[var(--v-text)] transition-colors hover:bg-[var(--v-accent-solid)]/25 disabled:opacity-50"
                  >
                    {widevineDownloading ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Download className="h-3.5 w-3.5" />
                    )}
                    {widevineDownloading ? 'İndiriliyor…' : 'Widevine İndir ve Etkinleştir'}
                  </button>
                </div>
              </div>
              <div className="flex flex-col gap-1 rounded-xl border border-white/8 bg-black/15 px-3 py-2 text-[11px] leading-relaxed text-[var(--v-muted)]">
                <div className="flex items-start gap-1.5">
                  <Info className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-300/80" />
                  <span>
                    Resmi VMP imzası olmadığı için Netflix ve Disney+ gibi bazı platformlarda çözünürlük sınırı veya oynatma kısıtı görülebilir.
                  </span>
                </div>
                <div className="pl-5 text-[10px] opacity-80">
                  İsteğe bağlı indirme, Google’ın resmi sunucusundan (dl.google.com/widevine-cdm) doğrudan profil klasörünüze yapılır; Google Widevine lisans şartlarına tabidir.
                </div>
              </div>
            </div>

            {/* Yerel Şifreli Şifre Kasası */}
            <div className="space-y-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div>
                <div className="flex items-center gap-2 text-sm font-medium text-[var(--v-text)]">
                  <Lock className="h-4 w-4 text-[var(--v-accent-to)]" />
                  <span>{t('passwordVaultTitle')}</span>
                </div>
                <div className="text-xs text-[var(--v-muted)]">
                  {t('passwordVaultDesc')}
                </div>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <input
                  type="text"
                  value={vaultOrigin}
                  onChange={(e) => setVaultOrigin(e.target.value)}
                  placeholder={t('vaultSitePlaceholder')}
                  className="min-w-[140px] flex-1 rounded-xl border border-white/10 bg-[var(--v-input-bg)] px-3 py-1.5 text-xs text-[var(--v-text)] placeholder-[var(--v-muted)]/70 outline-none focus:border-[var(--v-accent-solid)]"
                />
                <input
                  type="text"
                  value={vaultUser}
                  onChange={(e) => setVaultUser(e.target.value)}
                  placeholder={t('vaultUserPlaceholder')}
                  className="min-w-[140px] flex-1 rounded-xl border border-white/10 bg-[var(--v-input-bg)] px-3 py-1.5 text-xs text-[var(--v-text)] placeholder-[var(--v-muted)]/70 outline-none focus:border-[var(--v-accent-solid)]"
                />
                <input
                  type="password"
                  value={vaultPass}
                  onChange={(e) => setVaultPass(e.target.value)}
                  placeholder={t('vaultPassPlaceholder')}
                  className="min-w-[120px] flex-1 rounded-xl border border-white/10 bg-[var(--v-input-bg)] px-3 py-1.5 text-xs text-[var(--v-text)] placeholder-[var(--v-muted)]/70 outline-none focus:border-[var(--v-accent-solid)]"
                />
                <button
                  type="button"
                  onClick={handleSavePassword}
                  className="inline-flex items-center gap-1 rounded-xl border border-white/15 bg-white/[0.08] px-3 py-1.5 text-xs font-medium text-[var(--v-text)] hover:border-[var(--v-accent-solid)]"
                >
                  <Plus className="h-3.5 w-3.5" />
                  {t('saveBtn')}
                </button>
              </div>
              {vaultItems.length > 0 && (
                <div className="max-h-48 space-y-1.5 overflow-y-auto pt-1">
                  {vaultItems.map((item) => (
                    <div
                      key={item.id}
                      className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-white/10 bg-black/20 px-3 py-2 text-xs"
                    >
                      <div className="min-w-0 flex-1">
                        <div className="truncate font-medium text-[var(--v-text)]">{item.origin}</div>
                        <div className="truncate text-[11px] text-[var(--v-muted)]">
                          {item.username} ·{' '}
                          <span className="font-mono">
                            {revealedPwId === item.id ? item.password : '••••••••••'}
                          </span>
                        </div>
                      </div>
                      <div className="flex items-center gap-1.5">
                        <button
                          type="button"
                          onClick={() =>
                            setRevealedPwId((cur) => (cur === item.id ? null : item.id))
                          }
                          className="rounded-lg border border-white/10 px-2 py-1 text-[11px] text-[var(--v-muted)] hover:text-[var(--v-text)]"
                        >
                          {revealedPwId === item.id ? t('hideBtn') : t('showBtn')}
                        </button>
                        <button
                          type="button"
                          onClick={() => {
                            navigator.clipboard?.writeText(item.password);
                            setCopiedPwId(item.id);
                            setTimeout(() => setCopiedPwId(null), 1500);
                          }}
                          className="inline-flex items-center gap-1 rounded-lg border border-white/10 px-2 py-1 text-[11px] text-[var(--v-muted)] hover:text-[var(--v-text)]"
                        >
                          <Copy className="h-3 w-3" />
                          {copiedPwId === item.id ? t('copiedBtn') : t('copyBtn')}
                        </button>
                        <button
                          type="button"
                          onClick={() => handleDeletePassword(item.id)}
                          className="rounded-lg border border-rose-500/20 p-1 text-rose-400 hover:bg-rose-500/15"
                          title={t('remove')}
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>

            {/* Akıllı GitHub Güncellemeleri */}
            <div className="flex flex-col gap-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <div className="text-sm font-medium text-[var(--v-text)]">
                    {t('updatesTitle')} (v{updateStatus?.currentVersion || '2.5.7'})
                  </div>
                  <div className={`text-xs ${updateStatus?.error ? 'text-[#FF9966]' : 'text-[var(--v-muted)]'}`}>
                    {updateProgress
                      ? updateProgress.stage === 'installing'
                        ? `${updateProgress.percent}% — ${t('updatePreparingLabel')}`
                        : updateProgress.totalBytes > 0
                          ? `%${updateProgress.percent} — ${(updateProgress.downloadedBytes / 1048576).toFixed(1)} / ${(updateProgress.totalBytes / 1048576).toFixed(1)} MB (${(updateProgress.speedBytesPerSec / 1048576).toFixed(1)} MB/s)`
                          : `${(updateProgress.downloadedBytes / 1048576).toFixed(1)} MB (${(updateProgress.speedBytesPerSec / 1048576).toFixed(1)} MB/s)`
                      : isCheckingUpdates
                        ? `${t('checkUpdates')}...`
                        : updateStatus?.error
                          ? updateStatus.error
                          : updateStatus?.updateAvailable
                            ? `${t('updateAvailableLabel')} ${updateStatus.latestVersion}`
                            : t('upToDateLabel')}
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    disabled={Boolean(updateProgress) || isCheckingUpdates}
                    onClick={onCheckUpdates}
                    className="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/[0.06] px-3 py-2 text-xs font-medium text-[var(--v-text)] hover:border-[var(--v-accent-solid)] disabled:opacity-50"
                  >
                    {isCheckingUpdates && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                    {t('checkUpdates')}
                  </button>
                  {updateStatus?.updateAvailable && onInstallUpdate && (
                    <button
                      type="button"
                      disabled={Boolean(updateProgress)}
                      onClick={onInstallUpdate}
                      className="weasel-accent-gradient rounded-xl px-4 py-2 text-xs font-semibold tabular-nums shadow-md transition-opacity hover:opacity-90 disabled:opacity-80"
                    >
                      {updateProgress
                        ? `${updateProgress.percent}%`
                        : `${t('updateBtn')} (${updateStatus.latestVersion})`}
                    </button>
                  )}
                </div>
              </div>
              {updateProgress && (
                <div className="h-2 w-full overflow-hidden rounded-full bg-white/10">
                  <div
                    className="weasel-accent-gradient h-full rounded-full transition-[width] duration-200"
                    style={{ width: `${Math.min(100, Math.max(2, updateProgress.percent))}%` }}
                  />
                </div>
              )}
            </div>
          </div>

          <div className="pt-2">
            <button
              type="button"
              onClick={onOpenAbout}
              className="rounded-xl border border-white/10 bg-white/[0.05] px-4 py-2 text-xs text-[var(--v-muted)] transition-all hover:border-[var(--v-accent-solid)] hover:bg-white/[0.09] hover:text-[var(--v-text)]"
            >
              {t('aboutLicenses')}
            </button>
          </div>
        </section>

        {/* 5. Geliştirici / Developer Card (Primary Highlighted) */}
        <section className="space-y-3">
          <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-[var(--v-muted)]">
            <Github className="h-4 w-4 text-[var(--v-accent-to)]" />
            <span>{t('developerSection')}</span>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] p-4 shadow-sm">
            <div className="flex items-center gap-3.5 min-w-0">
              <div
                style={{
                  background: 'linear-gradient(135deg, var(--v-accent-from), var(--v-accent-to))',
                }}
                className="flex h-14 w-14 shrink-0 items-center justify-center rounded-full p-[2px] shadow-lg"
              >
                {avatarFailed ? (
                  <div className="flex h-full w-full items-center justify-center rounded-full bg-[var(--v-surface)] font-serif text-base font-semibold text-[var(--v-text)]">
                    YK
                  </div>
                ) : (
                  <img
                    src={developerAvatar}
                    alt="Yuheng Keqing"
                    onError={() => setAvatarFailed(true)}
                    className="h-full w-full rounded-full object-cover bg-[var(--v-surface)]"
                  />
                )}
              </div>
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <span className="truncate text-sm font-semibold text-[var(--v-text)]">
                    Yuheng Keqing
                  </span>
                  <span className="shrink-0 rounded-full border border-[var(--v-accent-border)] bg-[var(--v-surface)]/70 px-2 py-0.5 font-mono text-[10.5px] font-semibold text-[var(--v-accent-to)]">
                    @keqingexe
                  </span>
                </div>
                <p className="mt-0.5 text-xs text-[var(--v-muted)]">
                  {t('developerBio')}
                </p>
              </div>
            </div>

            <button
              type="button"
              onClick={onOpenDeveloperGithub}
              className="weasel-accent-gradient inline-flex shrink-0 items-center gap-2 rounded-xl px-4 py-2.5 text-xs font-semibold shadow-lg transition-opacity hover:opacity-90"
            >
              <Github className="h-4 w-4" />
              <span>{t('visitGithubProfile')}</span>
              <ExternalLink className="h-3.5 w-3.5 opacity-85" />
            </button>
          </div>

          <div className="grid gap-3 sm:grid-cols-2">
            {/* Developer Email Card */}
            <div className="flex items-center justify-between gap-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div className="flex items-center gap-3 min-w-0">
                <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border border-white/10 bg-white/[0.06]">
                  <Mail className="h-4 w-4 text-[var(--v-accent-to)]" />
                </div>
                <div className="min-w-0">
                  <div className="text-[11px] font-medium text-[var(--v-muted)]">
                    {t('contactEmail')}
                  </div>
                  <div className="truncate font-mono text-xs text-[var(--v-text)]">
                    yuhengkeqing.exe@gmail.com
                  </div>
                </div>
              </div>
              <button
                type="button"
                onClick={() => {
                  navigator.clipboard?.writeText('yuhengkeqing.exe@gmail.com').catch(() => {});
                  setEmailCopied(true);
                  window.setTimeout(() => setEmailCopied(false), 2000);
                }}
                className="inline-flex shrink-0 items-center gap-1.5 rounded-xl border border-white/15 bg-white/[0.06] px-3 py-1.5 text-[11px] font-medium text-[var(--v-text)] transition-colors hover:border-[var(--v-accent-solid)] hover:bg-white/[0.1]"
              >
                {emailCopied ? (
                  <>
                    <Check className="h-3.5 w-3.5 text-[#34D399]" />
                    <span className="text-[#34D399]">{t('emailCopied')}</span>
                  </>
                ) : (
                  <>
                    <Copy className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
                    <span>{t('copyEmail')}</span>
                  </>
                )}
              </button>
            </div>

            {/* Developer Instagram Card */}
            <div className="flex items-center justify-between gap-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3.5">
              <div className="flex items-center gap-3 min-w-0">
                <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border border-white/10 bg-gradient-to-br from-[#F58529]/25 via-[#DD2A7B]/25 to-[#8134AF]/25">
                  <Instagram className="h-4 w-4 text-[#F472B6]" />
                </div>
                <div className="min-w-0">
                  <div className="text-[11px] font-medium text-[var(--v-muted)]">Instagram</div>
                  <div className="truncate font-mono text-xs text-[var(--v-text)]">
                    @kaiser.der_nacht
                  </div>
                </div>
              </div>
              <button
                type="button"
                onClick={onOpenDeveloperInstagram}
                className="inline-flex shrink-0 items-center gap-1.5 rounded-xl border border-white/15 bg-white/[0.06] px-3 py-1.5 text-[11px] font-medium text-[var(--v-text)] transition-colors hover:border-[#F472B6]/60 hover:bg-[#DD2A7B]/15"
              >
                <span>{t('visitInstagramProfile')}</span>
                <ExternalLink className="h-3 w-3 opacity-80" />
              </button>
            </div>
          </div>

          <div className="flex items-start gap-2.5 rounded-xl border border-white/10 bg-white/[0.03] px-4 py-3 text-xs leading-relaxed text-[var(--v-muted)]">
            <Mail className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--v-accent-to)]" />
            <span>{t('developerFeedbackNote')}</span>
          </div>
        </section>
      </div>

      {/* Site Bildirim İzinleri Modal */}
      <AnimatePresence>
        {notifModalOpen && (
          <div className="fixed inset-0 z-50 flex items-center justify-center p-4">
            <motion.div
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={{ opacity: 0 }}
              onClick={() => setNotifModalOpen(false)}
              className="fixed inset-0 bg-black/70"
            />

            <motion.div
              initial={{ opacity: 0, scale: 0.96, y: 10 }}
              animate={{ opacity: 1, scale: 1, y: 0 }}
              exit={{ opacity: 0, scale: 0.96, y: 8 }}
              className="relative z-10 flex max-h-[80vh] w-full max-w-xl flex-col overflow-hidden rounded-2xl border border-white/15 bg-[var(--v-surface)] text-[var(--v-text)] shadow-2xl"
            >
              <div className="flex items-center justify-between border-b border-white/10 px-5 py-4">
                <div className="flex items-center gap-2.5">
                  <Bell className="h-4 w-4 text-[var(--v-accent-to)]" />
                  <div>
                    <h2 className="text-sm font-semibold">{t('notificationsTitle')}</h2>
                    <p className="text-[11px] text-[var(--v-muted)]">
                      {t('notificationsDesc')}
                    </p>
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() => setNotifModalOpen(false)}
                  className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
                >
                  <X className="h-4 w-4" />
                </button>
              </div>

              {/* Test Sound & Add Site Bar */}
              <div className="space-y-3 border-b border-white/10 px-5 py-3.5">
                <div className="flex items-center justify-between gap-2">
                  <button
                    type="button"
                    onClick={onTestNotification}
                    className="weasel-accent-gradient inline-flex items-center gap-2 rounded-xl px-3.5 py-2 text-xs font-semibold shadow transition-opacity hover:opacity-90"
                  >
                    <Volume2 className="h-3.5 w-3.5" />
                    {t('testNotificationBtn')}
                  </button>
                  <span className="font-mono text-[11px] text-[var(--v-muted)]">
                    {notificationPermissions.length} site
                  </span>
                </div>

                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    const cleaned = newNotifSite.trim();
                    if (!cleaned) return;
                    onSetNotificationPermission(cleaned, 'granted');
                    setNewNotifSite('');
                  }}
                  className="flex items-center gap-2"
                >
                  <input
                    type="text"
                    value={newNotifSite}
                    onChange={(e) => setNewNotifSite(e.target.value)}
                    placeholder={t('addSitePlaceholder')}
                    className="flex-1 rounded-xl border border-white/10 bg-[var(--v-input-bg)] px-3 py-2 text-xs text-[var(--v-text)] placeholder-[var(--v-muted)]/70 outline-none focus:border-[var(--v-accent-solid)]"
                  />
                  <button
                    type="submit"
                    className="inline-flex items-center gap-1 rounded-xl border border-white/15 bg-white/[0.06] px-3 py-2 text-xs font-medium text-[var(--v-text)] hover:border-[var(--v-accent-solid)] hover:bg-white/[0.1]"
                  >
                    <Plus className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
                    {t('add')}
                  </button>
                </form>
              </div>

              {/* Site Permissions List */}
              <div className="flex-1 space-y-2 overflow-y-auto p-5">
                {notificationPermissions.length === 0 ? (
                  <div className="rounded-xl border border-white/10 bg-white/[0.03] py-10 text-center text-xs text-[var(--v-muted)]">
                    <Bell className="mx-auto mb-2.5 h-6 w-6 opacity-40" />
                    {t('noNotificationSites')}
                  </div>
                ) : (
                  notificationPermissions.map((item) => {
                    const isAllowed = item.permission === 'granted';
                    return (
                      <div
                        key={item.origin}
                        className="flex items-center justify-between gap-3 rounded-xl border border-white/10 bg-white/[0.04] px-3.5 py-2.5"
                      >
                        <div className="flex min-w-0 items-center gap-2.5">
                          <Globe className="h-4 w-4 shrink-0 text-[var(--v-muted)]" />
                          <div className="min-w-0">
                            <div className="truncate font-mono text-xs text-[var(--v-text)]">
                              {item.origin}
                            </div>
                            <span
                              className={`text-[10.5px] font-medium ${
                                isAllowed ? 'text-[#34D399]' : 'text-[#FF9966]'
                              }`}
                            >
                              {isAllowed ? t('allowed') : t('blocked')}
                            </span>
                          </div>
                        </div>

                        <div className="flex shrink-0 items-center gap-2.5">
                          <ToggleSwitch
                            checked={isAllowed}
                            onChange={(next) =>
                              onSetNotificationPermission(
                                item.origin,
                                next ? 'granted' : 'denied'
                              )
                            }
                            ariaLabel={item.origin}
                          />
                          <button
                            type="button"
                            onClick={() => onRemoveNotificationPermission(item.origin)}
                            title={t('remove')}
                            className="flex h-7 w-7 items-center justify-center rounded-lg border border-[#FF5E5B]/30 bg-[#FF5E5B]/10 text-[#FF9966] transition-colors hover:bg-[#FF5E5B] hover:text-white"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </button>
                        </div>
                      </div>
                    );
                  })
                )}
              </div>
            </motion.div>
          </div>
        )}
      </AnimatePresence>

      {/* Sertifika Görüntüleyici Modal */}
      <AnimatePresence>
        {certModalOpen && (
          <div className="fixed inset-0 z-50 flex items-center justify-center p-4">
            <motion.div
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={{ opacity: 0 }}
              onClick={() => setCertModalOpen(false)}
              className="fixed inset-0 bg-black/70"
            />

            <motion.div
              initial={{ opacity: 0, scale: 0.96, y: 10 }}
              animate={{ opacity: 1, scale: 1, y: 0 }}
              exit={{ opacity: 0, scale: 0.96, y: 8 }}
              className="relative z-10 flex max-h-[80vh] w-full max-w-2xl flex-col overflow-hidden rounded-2xl border border-white/15 bg-[var(--v-surface)] text-[var(--v-text)] shadow-2xl"
            >
              <div className="flex items-center justify-between border-b border-white/10 px-5 py-4">
                <div className="flex items-center gap-2.5">
                  <Lock className="h-4 w-4 text-[#10B981]" />
                  <div>
                    <h2 className="text-sm font-semibold text-[var(--v-text)]">
                      {t('certModalTitle')}
                    </h2>
                    <p className="text-[11px] text-[var(--v-muted)]">
                      {t('certRootCountPrefix')} {certificates?.totalRootCount ?? 0}
                    </p>
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() =>
                      weaselIpc.send({
                        domain: 'settings',
                        payload: { action: 'importCertificate' },
                      })
                    }
                    className="weasel-accent-gradient inline-flex items-center gap-1.5 rounded-xl px-3 py-1.5 text-xs font-semibold shadow-sm transition-opacity hover:opacity-90"
                  >
                    <Upload className="h-3.5 w-3.5" />
                    <span>Sertifika Ekle (.crt / .cer / .pem)</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => setCertModalOpen(false)}
                    className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
                  >
                    <X className="h-4 w-4" />
                  </button>
                </div>
              </div>

              {certificates?.activeSite && (
                <div className="border-b border-white/10 bg-white/[0.03] px-5 py-3">
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-[var(--v-muted)]">{t('certLastVisitedSite')}</span>
                    <span className="inline-flex items-center gap-1.5 font-mono text-[11px]">
                      <span
                        className={`h-2 w-2 rounded-full ${
                          certificates.activeSite.secure ? 'bg-[#10B981]' : 'bg-[#FF5E5B]'
                        }`}
                      />
                      {certificates.activeSite.host} ({certificates.activeSite.protocol})
                    </span>
                  </div>
                </div>
              )}

              <div className="border-b border-white/10 px-5 py-3">
                <div className="flex h-9 items-center gap-2.5 rounded-xl border border-white/10 bg-[var(--v-input-bg)] px-3">
                  <Search className="h-3.5 w-3.5 text-[var(--v-muted)]" />
                  <input
                    type="text"
                    value={certSearch}
                    onChange={(e) => setCertSearch(e.target.value)}
                    placeholder={t('certSearchPlaceholder')}
                    className="w-full bg-transparent text-xs text-[var(--v-text)] placeholder-[var(--v-muted)]/70 outline-none"
                  />
                </div>
              </div>

              <div className="flex-1 space-y-2 overflow-y-auto p-5">
                {filteredCerts.length === 0 ? (
                  <div className="py-10 text-center text-xs text-[var(--v-muted)]">
                    {certificates
                      ? t('certNoMatch')
                      : t('certLoading')}
                  </div>
                ) : (
                  filteredCerts.map((cert, idx) => (
                    <div
                      key={`${cert.id ?? cert.fingerprint256}-${idx}`}
                      className={`rounded-xl border p-3 ${
                        cert.custom
                          ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)]'
                          : 'border-white/10 bg-white/[0.04]'
                      }`}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <span className="truncate text-xs font-semibold text-[var(--v-text)]">
                          {cert.subject}
                        </span>
                        <div className="flex shrink-0 items-center gap-1.5">
                          <span
                            className={`rounded-md px-2 py-0.5 font-mono text-[10px] ${
                              cert.custom
                                ? 'bg-[var(--v-accent-solid)]/25 text-[var(--v-accent-to)]'
                                : 'bg-[#10B981]/15 text-[#34D399]'
                            }`}
                          >
                            {cert.custom ? 'Özel CA (MEB / Kurumsal)' : t('certTrustedRoot')}
                          </span>
                          {cert.custom && cert.id && (
                            <button
                              type="button"
                              title="Sil"
                              onClick={() =>
                                weaselIpc.send({
                                  domain: 'settings',
                                  payload: { action: 'removeCertificate', id: cert.id! },
                                })
                              }
                              className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-rose-500/20 hover:text-rose-300"
                            >
                              <Trash2 className="h-3.5 w-3.5" />
                            </button>
                          )}
                        </div>
                      </div>
                      <div className="mt-1 truncate text-[11px] text-[var(--v-muted)]">
                        {cert.validFrom} — {cert.validTo}
                      </div>
                      <div className="mt-1 truncate font-mono text-[10px] text-[var(--v-muted)]/75">
                        SHA-256: {cert.fingerprint256}
                      </div>
                    </div>
                  ))
                )}
              </div>
            </motion.div>
          </div>
        )}
      </AnimatePresence>
    </motion.div>
  );
};
