import React, { Suspense, lazy, useMemo, useState } from 'react';
import { motion } from 'framer-motion';
import {
  CheckCircle2,
  Clock,
  Cpu,
  Database,
  Download,
  ExternalLink,
  FolderPlus,
  Globe,
  Layers,
  Loader2,
  Puzzle,
  Search,
  ShieldCheck,
  Store,
  Trash2,
  X,
} from 'lucide-react';
import type {
  BrowserTab,
  CertificateSummary,
  HistoryEntry,
  InstalledExtension,
  TopSiteItem,
  WeaselSettings,
} from '../types/browser';
import {
  weaselIpc,
  type NotificationPermissionEntry,
  type UpdateProgressInfo,
  type UpdateStatusInfo,
} from '../ipc/weaselBridge';
import { useTranslation } from '../i18n/LanguageContext';
import { NewTabView } from './NewTabView';
import { detectBuiltinFileKind } from './WeaselFileViewer';

const WeaselPdfViewer = lazy(() =>
  import('./WeaselPdfViewer').then((m) => ({ default: m.WeaselPdfViewer }))
);
const WeaselDocxViewer = lazy(() =>
  import('./WeaselDocxViewer').then((m) => ({ default: m.WeaselDocxViewer }))
);
const WeaselFileViewer = lazy(() =>
  import('./WeaselFileViewer').then((m) => ({ default: m.WeaselFileViewer }))
);
const SettingsView = lazy(() =>
  import('./SettingsView').then((m) => ({ default: m.SettingsView }))
);

function isPdfUrl(url: string): boolean {
  const clean = (url || '').trim().split('?')[0].split('#')[0].toLowerCase();
  return clean.endsWith('.pdf');
}

function isDocxUrl(url: string): boolean {
  const clean = (url || '').trim().split('?')[0].split('#')[0].toLowerCase();
  return clean.endsWith('.docx');
}

interface WebViewportProps {
  activeTab: BrowserTab;
  topSites: TopSiteItem[];
  history: HistoryEntry[];
  installedExtensions: InstalledExtension[];
  extensionError: string | null;
  crxInstalling: boolean;
  crxStatus: { type: 'success' | 'error'; message: string } | null;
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
  onNavigate: (url: string) => void;
  onSetDefaultBrowser: () => void;
  onImportCookies: () => void;
  onRequestNotificationPermissions: () => void;
  onSetNotificationPermission: (origin: string, permission: 'granted' | 'denied') => void;
  onRemoveNotificationPermission: (origin: string) => void;
  onTestNotification: () => void;
  onInstallCrx: (rawInput: string) => void;
  onOpenChromeWebStore: () => void;
  onUpdateSettings: (patch: Partial<WeaselSettings>) => void;
  onRequestCertificates: () => void;
  onClearBrowsingData: () => void;
  onOpenUserDataFolder: () => void;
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
  onTogglePinSite: (id: string) => void;
  onRemoveSite: (id: string) => void;
  onRemoveHistoryEntry: (id: string) => void;
  onClearHistory: () => void;
  onLoadUnpackedExtension: () => void;
  onRemoveExtension: (extensionId: string) => void;
  onOpenExtensionPopup: (extensionId: string) => void;
}

function formatHistoryTime(ts: number, locale: string): string {
  try {
    return new Date(ts).toLocaleString(locale, {
      day: '2-digit',
      month: 'short',
      hour: '2-digit',
      minute: '2-digit',
    });
  } catch {
    return '';
  }
}

export const WebViewport: React.FC<WebViewportProps> = ({
  activeTab,
  topSites,
  history,
  installedExtensions,
  extensionError,
  crxInstalling,
  crxStatus,
  settings,
  isDefaultBrowser,
  certificates,
  notificationPermissions,
  browsingDataClearedAt,
  cookieImportResult,
  onNavigate,
  onSetDefaultBrowser,
  onImportCookies,
  onRequestNotificationPermissions,
  onSetNotificationPermission,
  onRemoveNotificationPermission,
  onTestNotification,
  onInstallCrx,
  onOpenChromeWebStore,
  onUpdateSettings,
  onRequestCertificates,
  onClearBrowsingData,
  onOpenUserDataFolder,
  onOpenDeveloperGithub,
  onOpenDeveloperInstagram,
  updateStatus,
  updateProgress,
  isCheckingUpdates,
  backupMessage,
  onExportBackup,
  onImportBackup,
  onOpenDevicePicker,
  onCheckUpdates,
  onInstallUpdate,
  onTogglePinSite,
  onRemoveSite,
  onRemoveHistoryEntry,
  onClearHistory,
  onLoadUnpackedExtension,
  onRemoveExtension,
  onOpenExtensionPopup,
}) => {
  const { t, lang } = useTranslation();
  const [historyFilter, setHistoryFilter] = useState('');
  const [crxInput, setCrxInput] = useState('');

  const filteredHistory = useMemo(() => {
    const q = historyFilter.trim().toLowerCase();
    if (!q) return history;
    return history.filter(
      (item) =>
        item.queryOrUrl.toLowerCase().includes(q) || item.title.toLowerCase().includes(q)
    );
  }, [history, historyFilter]);

  const internalRoute = activeTab.url.replace(/^weasel:\/\//, 'weasel://');

  if (internalRoute === 'weasel://newtab') {
    return (
      <NewTabView
        topSites={topSites}
        history={history}
        showQuickAccess={settings.showQuickAccess}
        backgroundImage={settings.newTabBackground}
        onNavigate={onNavigate}
        onTogglePinSite={onTogglePinSite}
        onRemoveSite={onRemoveSite}
        onRemoveHistoryEntry={onRemoveHistoryEntry}
        onClearHistory={onClearHistory}
      />
    );
  }

  if (internalRoute === 'weasel://history') {
    return (
      <div className="h-full w-full overflow-y-auto weasel-radial-bg p-8 sm:p-12 text-[var(--v-text)]">
        <div className="mx-auto max-w-3xl space-y-6">
          <div className="flex flex-wrap items-end justify-between gap-4 border-b border-white/10 pb-5">
            <div>
              <span className="font-mono text-xs text-[var(--v-accent-to)]">weasel://history</span>
              <h1 className="mt-1.5 font-serif text-3xl font-medium text-[var(--v-text)]">
                {t('searchHistoryTitle')}
              </h1>
            </div>
            {history.length > 0 && (
              <button
                type="button"
                onClick={onClearHistory}
                className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] px-3.5 py-2 text-xs font-medium text-[var(--v-accent-to)] transition-colors hover:bg-[var(--v-accent-from)] hover:text-[var(--v-accent-contrast)]"
              >
                <Trash2 className="h-3.5 w-3.5" />
                {t('clearAllHistory')}
              </button>
            )}
          </div>

          <div className="flex h-11 items-center gap-3 rounded-xl border border-white/10 bg-[var(--v-input-bg)] px-4 focus-within:border-[var(--v-accent-solid)]">
            <Search className="h-4 w-4 shrink-0 text-[var(--v-muted)]" />
            <input
              type="text"
              value={historyFilter}
              onChange={(e) => setHistoryFilter(e.target.value)}
              placeholder={t('searchInHistory')}
              className="w-full bg-transparent text-xs text-[var(--v-text)] placeholder-[var(--v-muted)]/70 outline-none"
            />
            {historyFilter && (
              <button
                type="button"
                onClick={() => setHistoryFilter('')}
                className="text-[var(--v-muted)] hover:text-[var(--v-text)]"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            )}
          </div>

          {filteredHistory.length === 0 ? (
            <div className="rounded-2xl border border-white/10 bg-white/[0.04] py-14 text-center">
              <Clock className="mx-auto h-7 w-7 text-[var(--v-muted)]/50" />
              <p className="mt-3 text-sm text-[var(--v-muted)]">
                {history.length === 0 ? t('noHistoryYet') : t('noMatchingHistory')}
              </p>
            </div>
          ) : (
            <div className="space-y-2">
              {filteredHistory.map((item) => (
                <div
                  key={item.id}
                  className="group flex items-center justify-between gap-3 rounded-xl border border-white/10 bg-white/[0.05] px-4 py-3 transition-all hover:border-[var(--v-accent-border)] hover:bg-white/[0.09]"
                >
                  <button
                    type="button"
                    onClick={() => onNavigate(item.queryOrUrl)}
                    className="flex min-w-0 flex-1 items-center gap-3 text-left"
                  >
                    <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-white/[0.06]">
                      {item.type === 'search' ? (
                        <Search className="h-4 w-4 text-[var(--v-accent-to)]" />
                      ) : (
                        <Globe className="h-4 w-4 text-[var(--v-muted)]" />
                      )}
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-[13.5px] font-medium text-[var(--v-text)]">
                        {item.type === 'search' ? item.queryOrUrl : item.title}
                      </div>
                      <div className="truncate font-mono text-[11px] text-[var(--v-muted)]">
                        {item.type === 'search' ? t('webSearch') : item.queryOrUrl}
                      </div>
                    </div>
                  </button>

                  <div className="flex shrink-0 items-center gap-2.5">
                    <span className="font-mono text-[11px] text-[var(--v-muted)]/80">
                      {formatHistoryTime(item.timestamp, lang)}
                    </span>
                    <button
                      type="button"
                      onClick={() => onRemoveHistoryEntry(item.id)}
                      title={t('remove')}
                      className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--v-muted)] transition-colors hover:bg-[var(--v-accent-soft)] hover:text-[var(--v-accent-to)]"
                    >
                      <X className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    );
  }

  if (internalRoute === 'weasel://architecture') {
    return (
      <motion.div
        key="arch-page"
        initial={{ opacity: 0, y: 6 }}
        animate={{ opacity: 1, y: 0 }}
        className="h-full overflow-y-auto weasel-radial-bg p-8 sm:p-14 text-[var(--v-text)]"
      >
        <div className="mx-auto max-w-3xl space-y-8">
          <div className="border-b border-white/10 pb-6">
            <span className="font-mono text-[11px] tracking-[0.16em] text-[var(--v-accent-to)]">
              weasel://architecture
            </span>
            <h1 className="mt-2 font-serif text-3xl font-medium text-[var(--v-text)]">
              Sistem Mimarisi
            </h1>
            <p className="mt-2 max-w-xl text-sm text-[var(--v-muted)] leading-relaxed">
              Weasel çekirdek performansı, Chromium eklenti uyumluluğu ve akıcı React arayüz katmanı.
            </p>
          </div>

          <div className="grid gap-3.5 sm:grid-cols-2">
            {[
              {
                icon: <Cpu className="h-4 w-4 text-[var(--v-accent-to)]" />,
                title: 'Çekirdek Motor',
                desc: 'Çerçevesiz pencere yönetimi, çoklu işlem sekme izolasyonu ve tipli IPC yönlendirmesi.',
              },
              {
                icon: <Layers className="h-4 w-4 text-[var(--v-accent-to)]" />,
                title: 'Chromium Runtime',
                desc: 'Tam Chromium motoru, Chrome Web Mağazası MV3 eklenti desteği ve yerleşik DevTools.',
              },
              {
                icon: <Database className="h-4 w-4 text-[var(--v-accent-to)]" />,
                title: 'Yerel SQLite Deposu',
                desc: 'Yerel yer imleri, geçmiş ve çalışma alanı oturum kalıcılığı.',
              },
              {
                icon: <ShieldCheck className="h-4 w-4 text-[#10B981]" />,
                title: 'Akıllı Sekme Uyutma',
                desc: 'Atıl arka plan sekmelerinin bellek kullanımını sessizce düşürür.',
              },
            ].map((card) => (
              <div
                key={card.title}
                className="rounded-2xl border border-white/10 bg-white/[0.05] backdrop-blur-md p-5"
              >
                <div className="mb-3 flex h-8 w-8 items-center justify-center rounded-xl bg-white/[0.06]">
                  {card.icon}
                </div>
                <h3 className="font-serif text-lg font-medium text-[var(--v-text)]">{card.title}</h3>
                <p className="mt-1.5 text-xs leading-relaxed text-[var(--v-muted)]">{card.desc}</p>
              </div>
            ))}
          </div>
        </div>
      </motion.div>
    );
  }

  if (internalRoute === 'weasel://extensions') {
    return (
      <motion.div
        key="ext-page"
        initial={{ opacity: 0, y: 6 }}
        animate={{ opacity: 1, y: 0 }}
        className="weasel-radial-bg h-full overflow-y-auto p-8 sm:p-14 text-[var(--v-text)]"
      >
        <div className="mx-auto max-w-3xl space-y-6">
          <div className="flex flex-wrap items-end justify-between gap-4 border-b border-white/10 pb-6">
            <div>
              <span className="font-mono text-[11px] tracking-[0.16em] text-[var(--v-accent-to)]">
                weasel://extensions
              </span>
              <h1 className="mt-2 font-serif text-3xl font-medium text-[var(--v-text)]">
                {t('extensionStoreTitle')}
              </h1>
              <p className="mt-1 text-xs text-[var(--v-muted)]">
                {t('extensionStoreSubtitle')}
              </p>
            </div>
            <span className="inline-flex items-center gap-1.5 rounded-full border border-[#10B981]/35 bg-[#10B981]/15 px-3 py-1 text-xs text-[#34D399]">
              <CheckCircle2 className="h-3.5 w-3.5 text-[#10B981]" />
              {installedExtensions.length} {t('installedCount')}
            </span>
          </div>

          {/* CRX URL / ID Installer Bar + Quick Action Buttons */}
          <div className="space-y-3 rounded-2xl border border-white/10 bg-white/[0.04] p-4">
            <form
              onSubmit={(e) => {
                e.preventDefault();
                if (!crxInput.trim() || crxInstalling) return;
                onInstallCrx(crxInput.trim());
                setCrxInput('');
              }}
              className="flex flex-wrap items-center gap-2.5"
            >
              <div className="flex h-11 min-w-[240px] flex-1 items-center gap-2.5 rounded-xl border border-white/10 bg-[var(--v-input-bg)] px-3.5 focus-within:border-[var(--v-accent-solid)]">
                <Download className="h-4 w-4 shrink-0 text-[var(--v-muted)]" />
                <input
                  type="text"
                  value={crxInput}
                  onChange={(e) => setCrxInput(e.target.value)}
                  placeholder={t('pasteCrxPlaceholder')}
                  className="w-full bg-transparent text-xs text-[var(--v-text)] placeholder-[var(--v-muted)]/75 outline-none"
                />
              </div>
              <button
                type="submit"
                disabled={crxInstalling || !crxInput.trim()}
                className="weasel-accent-gradient inline-flex h-11 shrink-0 items-center gap-2 rounded-xl px-4 text-xs font-semibold shadow-lg transition-opacity hover:opacity-90 disabled:opacity-50"
              >
                {crxInstalling ? (
                  <>
                    <Loader2 className="h-4 w-4 animate-spin" />
                    {t('installing')}
                  </>
                ) : (
                  <>
                    <Download className="h-4 w-4" />
                    {t('installToWeasel')}
                  </>
                )}
              </button>
            </form>

            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={onOpenChromeWebStore}
                className="inline-flex items-center gap-2 rounded-xl border border-white/15 bg-white/[0.06] px-3.5 py-2 text-xs font-medium text-[var(--v-text)] transition-colors hover:border-[var(--v-accent-solid)] hover:bg-white/[0.1]"
              >
                <Store className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
                {t('openChromeWebStore')}
              </button>

              <button
                type="button"
                onClick={onLoadUnpackedExtension}
                className="inline-flex items-center gap-2 rounded-xl border border-white/15 bg-white/[0.06] px-3.5 py-2 text-xs font-medium text-[var(--v-text)] transition-colors hover:border-[var(--v-accent-solid)] hover:bg-white/[0.1]"
              >
                <FolderPlus className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
                {t('loadUnpacked')}
              </button>
            </div>
          </div>

          {crxStatus && (
            <div
              className={`rounded-xl border px-4 py-3 text-xs ${
                crxStatus.type === 'success'
                  ? 'border-[#10B981]/45 bg-[#10B981]/15 text-[#34D399]'
                  : 'border-[#FF5E5B]/45 bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
              }`}
            >
              {crxStatus.message}
            </div>
          )}

          {extensionError && (
            <div className="rounded-xl border border-[#FF5E5B]/45 bg-[var(--v-accent-soft)] px-4 py-3 text-xs text-[var(--v-accent-to)]">
              {extensionError}
            </div>
          )}

          {installedExtensions.length === 0 ? (
            <div className="rounded-2xl border border-white/10 bg-white/[0.04] py-14 text-center">
              <Puzzle className="mx-auto h-8 w-8 text-[var(--v-muted)]/50" />
              <p className="mt-3 text-sm font-medium text-[var(--v-text)]">
                {t('noExtensionsYet')}
              </p>
              <p className="mt-1 text-xs text-[var(--v-muted)]">
                {t('extensionStoreSubtitle')}
              </p>
            </div>
          ) : (
            <div className="grid gap-3">
              {installedExtensions.map((ext) => (
                <div
                  key={ext.id}
                  className="flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-white/10 bg-white/[0.05] p-4"
                >
                  <div
                    onClick={() => {
                      if (ext.popupUrl) onOpenExtensionPopup(ext.id);
                    }}
                    className={`flex min-w-0 flex-1 items-center gap-3.5 ${
                      ext.popupUrl ? 'cursor-pointer' : ''
                    }`}
                  >
                    <div className="flex h-10 w-10 shrink-0 items-center justify-center overflow-hidden rounded-xl bg-white/[0.07]">
                      {ext.iconDataUrl ? (
                        <img
                          src={ext.iconDataUrl}
                          alt={ext.name}
                          className="h-7 w-7 object-contain"
                        />
                      ) : (
                        <Puzzle className="h-5 w-5 text-[var(--v-accent-to)]" />
                      )}
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2">
                        <span className="truncate text-sm font-semibold text-[var(--v-text)] hover:text-[var(--v-accent-to)] transition-colors">
                          {ext.name}
                        </span>
                        <span className="shrink-0 rounded-md bg-white/[0.07] px-1.5 py-0.5 font-mono text-[10.5px] text-[var(--v-muted)]">
                          v{ext.version}
                        </span>
                      </div>
                      {ext.description && (
                        <p className="mt-0.5 truncate text-xs text-[var(--v-muted)]">
                          {ext.description}
                        </p>
                      )}
                    </div>
                  </div>

                  <div className="flex shrink-0 items-center gap-2">
                    {ext.popupUrl && (
                      <button
                        type="button"
                        onClick={() => onOpenExtensionPopup(ext.id)}
                        className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.06] px-3 py-1.5 text-xs font-medium text-[var(--v-text)] transition-colors hover:border-[var(--v-accent-solid)] hover:bg-white/[0.1]"
                      >
                        <ExternalLink className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
                        {t('openPopup')}
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() => onRemoveExtension(ext.id)}
                      className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] px-3 py-1.5 text-xs font-medium text-[var(--v-accent-to)] transition-colors hover:bg-[var(--v-accent-from)] hover:text-[var(--v-accent-contrast)]"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      {t('remove')}
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </motion.div>
    );
  }

  if (isPdfUrl(activeTab.url)) {
    return (
      <Suspense fallback={null}>
        <WeaselPdfViewer
          sourceUrl={activeTab.url}
          onOpenOtherPdf={(nextUrl) => onNavigate(nextUrl)}
        />
      </Suspense>
    );
  }

  if (isDocxUrl(activeTab.url)) {
    return (
      <Suspense fallback={null}>
        <WeaselDocxViewer
          sourceUrl={activeTab.url}
          onOpenOtherDoc={(nextUrl) => onNavigate(nextUrl)}
        />
      </Suspense>
    );
  }

  const builtinFileKind = detectBuiltinFileKind(activeTab.url);
  if (builtinFileKind) {
    return (
      <Suspense fallback={null}>
        <WeaselFileViewer
          sourceUrl={activeTab.url}
          kind={builtinFileKind}
          onOpenOtherFile={(nextUrl) => onNavigate(nextUrl)}
        />
      </Suspense>
    );
  }

  if (internalRoute === 'weasel://settings') {
    return (
      <Suspense fallback={null}>
        <SettingsView
          settings={settings}
          isDefaultBrowser={isDefaultBrowser}
          certificates={certificates}
          notificationPermissions={notificationPermissions}
          browsingDataClearedAt={browsingDataClearedAt}
          cookieImportResult={cookieImportResult}
          onUpdateSettings={onUpdateSettings}
          onSetDefaultBrowser={onSetDefaultBrowser}
          onImportCookies={onImportCookies}
          onRequestNotificationPermissions={onRequestNotificationPermissions}
          onSetNotificationPermission={onSetNotificationPermission}
          onRemoveNotificationPermission={onRemoveNotificationPermission}
          onTestNotification={onTestNotification}
          onRequestCertificates={onRequestCertificates}
          onClearBrowsingData={onClearBrowsingData}
          onOpenUserDataFolder={onOpenUserDataFolder}
          onOpenAbout={() => onNavigate('weasel://about')}
          onOpenDeveloperGithub={onOpenDeveloperGithub}
          onOpenDeveloperInstagram={onOpenDeveloperInstagram}
          updateStatus={updateStatus}
          updateProgress={updateProgress}
          isCheckingUpdates={isCheckingUpdates}
          backupMessage={backupMessage}
          onExportBackup={onExportBackup}
          onImportBackup={onImportBackup}
          onOpenDevicePicker={onOpenDevicePicker}
          onCheckUpdates={onCheckUpdates}
          onInstallUpdate={onInstallUpdate}
        />
      </Suspense>
    );
  }

  if (internalRoute === 'weasel://about') {
    return (
      <motion.div
        key="about-page"
        initial={{ opacity: 0, y: 6 }}
        animate={{ opacity: 1, y: 0 }}
        className="h-full overflow-y-auto weasel-radial-bg p-8 sm:p-14 text-[var(--v-text)]"
      >
        <div className="mx-auto max-w-3xl space-y-6">
          <div className="border-b border-white/10 pb-6">
            <span className="font-mono text-[11px] tracking-[0.16em] text-[var(--v-accent-to)]">
              weasel://about
            </span>
            <h1 className="mt-2 font-serif text-3xl font-medium text-[var(--v-text)]">
              Weasel v{updateStatus?.currentVersion || '2.0.0'}
            </h1>
            <p className="mt-2 text-xs text-[var(--v-muted)]">
              {t('aboutSubtitle')}
            </p>
          </div>

          <div className="space-y-3">
            {[
              {
                name: 'Chromium',
                license: 'BSD-3-Clause License',
                notice:
                  'Copyright 2015 The Chromium Authors. All rights reserved. Redistribution and use in source and binary forms, with or without modification, are permitted under the BSD 3-Clause License.',
              },
              {
                name: 'Chromium Embedded Framework (CEF)',
                license: 'BSD-3-Clause License',
                notice:
                  'Copyright (c) 2008-2026 Marshall A. Greenblatt. Portions Copyright (c) 2006-2009 Google Inc. All rights reserved.',
              },
              {
                name: 'adblock-rust',
                license: 'MPL-2.0 License',
                notice:
                  'Copyright (c) Brave Software, Inc. Used for sub-millisecond Rust-level network request filtering.',
              },
              {
                name: 'SQLite (rusqlite bundled)',
                license: 'Public Domain',
                notice:
                  'SQLite is in the public domain and powers local persistent bookmarks, history, sessions, and permissions.',
              },
            ].map((item) => (
              <div
                key={item.name}
                className="rounded-2xl border border-white/10 bg-white/[0.05] backdrop-blur-md p-5"
              >
                <div className="flex items-center justify-between">
                  <h3 className="font-serif text-lg font-medium text-[var(--v-text)]">{item.name}</h3>
                  <span className="rounded-full border border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] px-2.5 py-0.5 font-mono text-[10.5px] text-[var(--v-accent-to)]">
                    {item.license}
                  </span>
                </div>
                <p className="mt-2 text-xs leading-relaxed text-[var(--v-muted)]">{item.notice}</p>
              </div>
            ))}
          </div>

          <div className="border-t border-white/10 pt-5 text-center">
            <p className="font-mono text-[11px] italic text-[var(--v-muted)]/75">
              {lang === 'tr'
                ? 'Buzdan çözüldü, tamamen sıcakkanlı — üstelik hiçbir dağıtım ismini değiştirmek zorunda kalmadı.'
                : 'Thawed out and running warm — and no distro had to rename it.'}
            </p>
          </div>
        </div>
      </motion.div>
    );
  }

  // External URL Viewport Container (Native WebView / Electron WebContentsView Mount Area)
  if (weaselIpc.isNativeHost) {
    return (
      <div
        key={activeTab.id}
        className="h-full w-full bg-[#0B0C10]"
      />
    );
  }

  return (
    <motion.div
      key={activeTab.id + activeTab.url}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      transition={{ duration: 0.25 }}
      className="relative flex h-full w-full flex-col bg-[#0B0C10]"
    >
      <div className="flex items-center justify-between border-b border-white/10 bg-[var(--v-surface)] px-4 py-1.5 text-[11px] text-[var(--v-muted)]">
        <span className="truncate font-mono">{activeTab.url}</span>
        <a
          href={activeTab.url}
          target="_blank"
          rel="noreferrer"
          className="inline-flex shrink-0 items-center gap-1 text-[var(--v-muted)] hover:text-[var(--v-text)]"
        >
          {t('openInNewTab')} <ExternalLink className="h-3 w-3" />
        </a>
      </div>

      <div className="relative flex-1 bg-[var(--v-surface)]">
        <iframe
          title={activeTab.title}
          src={activeTab.url}
          className="h-full w-full border-0 bg-white"
          sandbox="allow-scripts allow-same-origin allow-forms allow-popups"
        />
      </div>
    </motion.div>
  );
};
